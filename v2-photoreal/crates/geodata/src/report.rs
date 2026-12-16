//! Run summary printed at the end of a geodata run.

use crate::elevation::Repair;
use crate::error::Result;
use crate::kerbs::Kerbs;
use crate::origin::FinishLine;
use crate::raster::Raster;
use crate::sun::Sun;
use crate::track::Geom;
use crate::trees::TreeStats;
use common::{CornerInfo, SceneIndex};
use std::collections::BTreeMap;

pub struct Summary<'a> {
    pub line: &'a FinishLine,
    pub osm_len: f64,
    pub geom: &'a Geom,
    pub widths_detected: [f64; 2],
    pub repair: &'a Repair,
    pub corners: &'a [CornerInfo],
    pub kerbs: &'a Kerbs,
    pub scene: &'a SceneIndex,
    pub tree_stats: &'a TreeStats,
    pub pads: usize,
    pub sun: &'a Sun,
    pub ortho: [(&'a Raster, u64); 2],
    pub debug_size: (u32, u32),
}

pub fn print(s: &Summary<'_>) -> Result<()> {
    let g = s.geom;
    let zmin = g.z.iter().copied().fold(f64::MAX, f64::min);
    let zmax = g.z.iter().copied().fold(f64::MIN, f64::max);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    println!("=== geodata summary ===");
    println!("origin (finish line)  lat {:.7} lon {:.7}  ({} pit-garage building(s), centroid {:.1} m from the line)", s.line.point.lat, s.line.point.lon, s.line.garages, s.line.offset);
    println!("lap length            {:.1} m (OSM chain {:.1} m, reference 5245 m, {:+.2}%)", g.len, s.osm_len, (g.len / 5245.0 - 1.0) * 100.0);
    println!("track points          {} (spacing {:.3} m)", g.n(), g.ds());
    let n = g.n();
    let max_grade = (0..n).map(|i| ((g.z[(i + 1) % n] - g.z[i]) / g.ds()).abs()).fold(0.0f64, f64::max);
    println!("track elevation       min {zmin:.1} m  max {zmax:.1} m  span {:.1} m, max grade {:.1}%", zmax - zmin, max_grade * 100.0);
    println!(
        "DEM cross-check       terrarium vs EU-DEM max deviation {:.1} m; {} samples replaced by EU-DEM",
        s.repair.max_dev, s.repair.replaced
    );
    println!(
        "half widths           left mean {:.2} m, right mean {:.2} m (edge detected on {:.0}% / {:.0}% of samples)",
        mean(&g.half_left), mean(&g.half_right), s.widths_detected[0] * 100.0, s.widths_detected[1] * 100.0
    );
    println!("corners:");
    println!("   no  name                     s_start    s_end  dir");
    for c in s.corners {
        println!("  {:>3}  {:<22} {:>8.1} {:>8.1}  {}", c.number, c.name, c.s_start, c.s_end, if c.direction > 0 { "right" } else { "left" });
    }
    println!("kerb spans            {} ({} detected in orthophoto, {} curvature fallback)", s.kerbs.spans.len(), s.kerbs.detected, s.kerbs.fallback);
    let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
    s.scene.barriers.iter().for_each(|b| *by_kind.entry(b.kind.as_str()).or_default() += 1);
    println!("barriers              {} {:?}", s.scene.barriers.len(), by_kind);
    let mut surf: BTreeMap<&str, usize> = BTreeMap::new();
    s.scene.surfaces.iter().for_each(|p| *surf.entry(p.kind.as_str()).or_default() += 1);
    println!("surfaces              {} {:?}", s.scene.surfaces.len(), surf);
    println!("buildings             {} ({} paddock pads levelled)", s.scene.buildings.len(), s.pads);
    let mut kinds = [0usize; 3];
    s.scene.trees.iter().for_each(|t| kinds[t.kind as usize] += 1);
    println!(
        "trees                 {} (broadleaf {}, cypress {}, umbrella pine {}; canopy {:.2} km^2 in {} blobs)",
        s.scene.trees.len(), kinds[0], kinds[1], kinds[2], s.tree_stats.canopy_m2 / 1e6, s.tree_stats.blobs
    );
    println!("sun                   elevation {:.2} deg, azimuth {:.2} deg, dir {:?}", s.sun.elevation_deg, s.sun.azimuth_deg, s.sun.dir.map(|v| (v * 1e4).round() / 1e4));
    for (r, bytes) in s.ortho {
        println!("ortho                 {}x{} px at {:.2} m/px, x [{:.1}, {:.1}] y [{:.1}, {:.1}], {:.1} MB", r.w, r.h, r.mpp, r.rect.x0, r.rect.x1, r.rect.y0, r.rect.y1, bytes as f64 / 1e6);
    }
    println!("debug image           {}x{} px -> out/geodata_debug.png", s.debug_size.0, s.debug_size.1);
    for f in ["track.json", "terrain.json", "terrain.f32", "scene.json", "ortho_near.jpg", "ortho_far.jpg"] {
        println!("asset                 {f:<16} {:>10.2} MB", std::fs::metadata(common::assets_dir().join(f))?.len() as f64 / 1e6);
    }
    Ok(())
}
