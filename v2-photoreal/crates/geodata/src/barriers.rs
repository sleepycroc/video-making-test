//! Barriers: OSM walls/fences plus a per-sample scan outward along the track normal in the
//! orthophoto until the surface stops being asphalt/kerb/gravel/green paint.

use crate::centerline::{box_filter, median_filter, right_of};
use crate::geo::Frame;
use crate::osm::Way;
use crate::pixel::{classify, Px};
use crate::raster::Raster;
use crate::spatial::PointIndex;
use crate::track::Geom;
use common::{Barrier, Terrain};

const STEP_S: usize = 2;
const SCAN_STEP: f64 = 0.4;
const SCAN_MAX: f64 = 90.0;
const STOP_RUN: usize = 3;
const CORNER_KAPPA: f64 = 1.0 / 250.0;
const PIT_HALF: f64 = 5.5;

fn kind_height(kind: &str) -> f64 {
    match kind {
        "air_fence" => 1.8,
        "tyre_wall" => 1.0,
        "armco" => 0.9,
        "debris_fence" => 3.5,
        "pit_wall" => 1.2,
        _ => 1.5,
    }
}

struct Context<'a> {
    g: &'a Geom,
    ortho: &'a Raster,
    track: PointIndex,
    pit: PointIndex,
    pit_pts: &'a [[f64; 2]],
}

impl Context<'_> {
    fn circ_gap(&self, a: usize, b: usize) -> usize {
        let d = a.abs_diff(b);
        d.min(self.g.n() - d)
    }

    /// Distance from the centreline to the first non-runoff surface on `side`.
    fn scan(&self, i: usize, side: i32) -> Option<f64> {
        let mut t = self.g.half(i, side) + 0.5;
        let (mut run, mut first_bad) = (0, 0.0);
        while t <= SCAN_MAX {
            let p = self.g.offset(i, side, t);
            if let Some((j, d)) = self.track.nearest(p, t) {
                if self.circ_gap(i, j) > 60 && d < t {
                    // Closer to another part of the circuit: the barrier sits halfway between.
                    return Some((t + self.g.half(i, side) + 1.0) / 2.0);
                }
            }
            match self.ortho.at(p).map(classify)? {
                Px::Asphalt | Px::Red | Px::White | Px::Gravel | Px::PaintGreen => run = 0,
                _ => {
                    if run == 0 {
                        first_bad = t;
                    }
                    run += 1;
                    if run >= STOP_RUN {
                        return Some(first_bad);
                    }
                }
            }
            t += SCAN_STEP;
        }
        None
    }

    /// Lateral offset of the pit lane centre on `side` when it runs alongside.
    fn pit_offset(&self, i: usize, side: i32) -> Option<f64> {
        let c = self.g.pts[i];
        let (j, d) = self.pit.nearest(c, 50.0)?;
        let r = right_of(self.g.tan[i]);
        let q = self.pit_pts[j];
        let lateral = ((q[0] - c[0]) * r[0] + (q[1] - c[1]) * r[1]) * side as f64;
        (lateral > self.g.half(i, side) + PIT_HALF && lateral > 0.8 * d).then_some(lateral)
    }
}

pub fn build(g: &Geom, ortho: &Raster, pit_pts: &[[f64; 2]], terrain: &Terrain) -> Vec<Barrier> {
    let ctx = Context { g, ortho, track: PointIndex::new(&g.pts), pit: PointIndex::new(pit_pts), pit_pts };
    let kappa = box_filter(&g.kappa, 15);
    let mut out = Vec::new();
    for side in [-1, 1] {
        let idx: Vec<usize> = (0..g.n()).step_by(STEP_S).collect();
        let raw: Vec<f64> = idx.iter().map(|&i| ctx.scan(i, side).unwrap_or(f64::NAN)).collect();
        let dist = median_filter(&raw, 3);
        let mut current: Option<(String, Vec<[f64; 3]>, f64)> = None;
        for (k, &i) in idx.iter().enumerate() {
            let half = g.half(i, side);
            let sample = match ctx.pit_offset(i, side) {
                Some(lat) => Some(("pit_wall", (lat - PIT_HALF - 1.0).max(half + 1.5))),
                None if dist[k].is_nan() => None,
                None => {
                    let r = dist[k];
                    let corner = kappa[i].abs() > CORNER_KAPPA;
                    let outside = (kappa[i] > 0.0) == (side > 0);
                    let kind = match (corner, outside) {
                        (true, true) => "air_fence",
                        (true, false) if r - half < 15.0 => "tyre_wall",
                        _ if r - half <= 12.0 => "armco",
                        _ => "debris_fence",
                    };
                    Some((kind, r))
                }
            };
            let continues = matches!((&current, sample), (Some((k0, _, r0)), Some((k1, r1))) if k0 == k1 && (r1 - r0).abs() < 4.0);
            if !continues {
                if let Some((kind, pts, _)) = current.take() {
                    if pts.len() >= 3 {
                        out.push(Barrier { height: kind_height(&kind), kind, points: pts });
                    }
                }
            }
            if let Some((kind, r)) = sample {
                let p = g.offset(i, side, r);
                let entry = current.get_or_insert_with(|| (kind.to_string(), Vec::new(), r));
                entry.1.push([p[0], p[1], terrain.height(p[0], p[1])]);
                entry.2 = r;
            }
        }
        if let Some((kind, pts, _)) = current {
            if pts.len() >= 3 {
                out.push(Barrier { height: kind_height(&kind), kind, points: pts });
            }
        }
    }
    out
}

/// OSM barrier=wall / fence ways (heights from the height tag when present).
pub fn from_osm(frame: &Frame, ways: &[Way], terrain: &Terrain) -> Vec<Barrier> {
    ways.iter()
        .filter_map(|w| {
            let (kind, default_h) = match w.tag("barrier")? {
                "wall" | "retaining_wall" => ("concrete_wall", 1.5),
                "fence" => ("debris_fence", 2.0),
                "guard_rail" => ("armco", 0.9),
                _ => return None,
            };
            let height = w.tag("height").and_then(|h| h.trim_end_matches('m').trim().parse().ok()).unwrap_or(default_h);
            let points = w.geom.iter().map(|&p| {
                let [x, y] = frame.local(p);
                [x, y, terrain.height(x, y)]
            });
            Some(Barrier { kind: kind.to_string(), height, points: points.collect() })
        })
        .collect()
}
