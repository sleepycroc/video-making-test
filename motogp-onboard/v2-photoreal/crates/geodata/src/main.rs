//! geodata: real-world Mugello data (OSM, terrarium DEM, ESRI imagery) -> render/sim assets.

mod acceptance;
mod barriers;
mod buildings;
mod centerline;
mod circuit;
mod corners;
mod debug;
mod edges;
mod elevation;
mod error;
mod fairing;
mod fetch;
mod geo;
mod kerbs;
mod mask;
mod origin;
mod osm;
mod pixel;
mod poly;
mod raster;
mod report;
mod spatial;
mod sun;
mod surfaces;
mod terrain;
mod tiles;
mod track;
mod trees;

use centerline::{box_filter, resample_open};
use common::{SceneIndex, TrackAsset, TrackPoint};
use error::Result;
use geo::{Frame, Rect};
use mask::Mask;
use raster::Raster;
use spatial::PointIndex;
use tiles::TileSpan;
use track::Geom;

const NEAR_ZOOM: u32 = 19;
const NEAR_MPP: f64 = 0.35;
const NEAR_MARGIN: f64 = 250.0;
const FAR_ZOOM: u32 = 16;
const MID_MPP: f64 = 2.0;
const TERRAIN_HALF: f64 = 4000.0;
/// Asphalt sits this far above the conditioned terrain.
const SURFACE_CLEARANCE: f64 = 0.02;
const PADDOCK_RANGE: f64 = 150.0;
/// Italian GP 2025, race start 14:00 CEST.
const RACE_DATE: (i32, u32, u32) = (2025, 6, 22);
const RACE_HOUR_UTC: f64 = 12.0;

fn phase(name: &str) {
    println!("WORKING: geodata - {name}");
}

fn main() {
    if let Err(e) = run() {
        eprintln!("geodata failed: {e}");
        std::process::exit(1);
    }
}

fn write_json<T: serde::Serialize>(name: &str, v: &T) -> Result<()> {
    std::fs::write(common::assets_dir().join(name), serde_json::to_vec(v)?)?;
    Ok(())
}

fn run() -> Result<()> {
    std::fs::create_dir_all(common::assets_dir())?;
    std::fs::create_dir_all(common::out_dir())?;
    phase("OSM circuit");
    let base_ways = osm::load_circuit()?;
    let circuit = circuit::build(&base_ways)?;
    let line = origin::locate(&circuit, &base_ways)?;
    let frame = Frame::at(line.point);
    let osm_pts = track::centreline(&frame, &circuit);
    let osm_len = centerline::arc_lengths(&osm_pts).1;
    let near_area = Rect::around(&osm_pts).expand(NEAR_MARGIN);
    let terrain_area = Rect::centered(Rect::around(&osm_pts).center(), TERRAIN_HALF);

    phase("orthophoto near (ESRI z19)");
    let ortho_near = Raster::reproject(&frame, &tiles::load_rgb(TileSpan::covering(&frame, near_area, NEAR_ZOOM))?, near_area, NEAR_MPP);

    phase("track edges, elevation, corners, kerbs");
    let (pts, widths) = track::fit(&osm_pts, &ortho_near);
    let dem = terrain::Dem::load(frame, terrain_area)?;
    let mut z_raw: Vec<f64> = pts.iter().map(|&p| dem.height(p)).collect();
    let repair = elevation::repair(&frame, &pts, &mut z_raw)?;
    let z = box_filter(&box_filter(&z_raw, 25), 12);
    let g = Geom::new(pts, widths.left, widths.right, z);
    let corners = corners::build(&g, &frame, &circuit)?;
    let kerbs = kerbs::detect(&g, &ortho_near, &corners);
    let track_index = PointIndex::new(&g.pts);
    let pit_xy = resample_open(&circuit.pit_lane.iter().map(|&p| frame.local(p)).collect::<Vec<_>>(), 2.0);
    let pit_z: Vec<f64> =
        pit_xy.iter().map(|&p| track_index.nearest(p, 200.0).map_or_else(|| dem.height(p), |(i, _)| g.z[i])).collect();

    phase("terrain");
    let [sw, ne] = [frame.latlon(terrain_area.x0, terrain_area.y0), frame.latlon(terrain_area.x1, terrain_area.y1)];
    let wide = osm::load_wide(sw.lat, sw.lon, ne.lat, ne.lon).unwrap_or_else(|e| {
        println!("warning: wide-area Overpass query failed ({e}); buildings from the circuit extract, no OSM woodland");
        Vec::new()
    });
    let mut buildings = buildings::from_osm(&frame, if wide.is_empty() { &base_ways } else { &wide });
    let mut terrain = dem.grid(terrain_area);
    let mut pads = 0;
    for b in &buildings {
        if poly::polyline_dist(&pit_xy, poly::centroid(&b.footprint)) <= PADDOCK_RANGE {
            let target = terrain::mean_under(&terrain, &b.footprint);
            terrain::flatten_pad(&mut terrain, &b.footprint, target, 3.0, 15.0);
            pads += 1;
        }
    }
    let lowered = |z: &[f64]| z.iter().map(|h| h - SURFACE_CLEARANCE).collect::<Vec<f64>>();
    let pit_half = vec![6.0; pit_xy.len()];
    let pit_low = lowered(&pit_z);
    terrain::flatten_ribbon(&mut terrain, &terrain::Ribbon { pts: &pit_xy, z: &pit_low, half_left: &pit_half, half_right: &pit_half, shoulder: 6.0, blend: 20.0 });
    let track_low = lowered(&g.z);
    terrain::flatten_ribbon(&mut terrain, &terrain::Ribbon { pts: &g.pts, z: &track_low, half_left: &g.half_left, half_right: &g.half_right, shoulder: 12.0, blend: 30.0 });
    for b in &mut buildings {
        b.base_z = terrain::min_under(&terrain, &b.footprint);
    }
    terrain.save(&common::assets_dir())?;

    phase("orthophoto far (ESRI z16)");
    let mid = Raster::reproject(&frame, &tiles::load_rgb(TileSpan::covering(&frame, terrain_area, FAR_ZOOM))?, terrain_area, MID_MPP);
    let ortho_far = mid.downsample(2);

    phase("surfaces, barriers");
    let surfaces = surfaces::build(&g, &ortho_near, &pit_xy);
    let mut barriers = barriers::build(&g, &ortho_near, &pit_xy, &terrain);
    barriers.extend(barriers::from_osm(&frame, &base_ways, &terrain));

    phase("trees");
    let mut excluded = Mask::new(&mid);
    let mut closed = g.pts.clone();
    closed.push(g.pts[0]);
    excluded.stamp_line(&mid, &closed, 22.0);
    excluded.stamp_line(&mid, &pit_xy, 14.0);
    buildings.iter().for_each(|b| excluded.fill_ring(&mid, &b.footprint, 1.0));
    surfaces.iter().for_each(|s| excluded.fill_ring(&mid, &s.polygon, 0.0));
    let mut woods = Mask::new(&mid);
    for w in &wide {
        let ring: Vec<[f64; 2]> = w.geom.iter().map(|&p| frame.local(p)).collect();
        match (w.tag("natural"), w.tag("landuse")) {
            (Some("tree_row"), _) => woods.stamp_line(&mid, &ring, 3.0),
            (Some("wood"), _) | (_, Some("forest")) if w.is_closed() => woods.fill_ring(&mid, &ring, 0.0),
            _ => {}
        }
    }
    let (trees, tree_stats) =
        trees::build(&trees::TreeInputs { mid: &mid, centreline: &g.pts, excluded: &excluded, woods: &woods, terrain: &terrain });

    phase("writing assets");
    // The previous run's track (if any) is the reference for the apex-stability check.
    let previous: Option<TrackAsset> =
        std::fs::read(common::assets_dir().join("track.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let sun = sun::position(line.point.lat, line.point.lon, RACE_DATE, RACE_HOUR_UTC);
    let near_bytes = ortho_near.save_jpeg(&common::assets_dir().join("ortho_near.jpg"), 88)?;
    let far_bytes = ortho_far.save_jpeg(&common::assets_dir().join("ortho_far.jpg"), 90)?;
    let points: Vec<TrackPoint> = (0..g.n())
        .map(|i| TrackPoint { s: g.s(i), pos: [g.pts[i][0], g.pts[i][1], g.z[i]], half_left: g.half_left[i], half_right: g.half_right[i] })
        .collect();
    let asset = TrackAsset {
        origin: frame.origin,
        points,
        length: g.len,
        corners: corners.clone(),
        kerbs: kerbs.spans.clone(),
        pit_lane: pit_xy.iter().zip(&pit_z).map(|(p, z)| [p[0], p[1], *z]).collect(),
    };
    write_json("track.json", &asset)?;
    let scene = SceneIndex {
        origin: frame.origin,
        track_file: "track.json".into(),
        ortho: vec![ortho_near.entry("ortho_near.jpg"), ortho_far.entry("ortho_far.jpg")],
        buildings,
        trees,
        barriers,
        surfaces,
        sun_dir: sun.dir,
    };
    write_json("scene.json", &scene)?;

    phase("debug image");
    let debug_size = debug::render(
        &ortho_near,
        &debug::Layers { geom: &g, corners: &corners, kerbs: &kerbs.spans, barriers: &scene.barriers, buildings: &scene.buildings, trees: &scene.trees, pit: &pit_xy },
        &common::out_dir().join("geodata_debug.png"),
    )?;
    acceptance::print(&g, &corners, previous.as_ref());
    report::print(&report::Summary {
        line: &line,
        osm_len,
        geom: &g,
        widths_detected: widths.detected,
        repair: &repair,
        corners: &corners,
        kerbs: &kerbs,
        scene: &scene,
        tree_stats: &tree_stats,
        pads,
        sun: &sun,
        ortho: [(&ortho_near, near_bytes), (&ortho_far, far_bytes)],
        debug_size,
    })
}
