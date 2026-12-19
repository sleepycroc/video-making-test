//! Circuit centreline in the final world frame, and per-sample track geometry.

use crate::centerline::{arc_lengths, closed_spline, curvature, dedupe, project, resample, right_of, smooth, tangents};
use crate::circuit::Circuit;
use crate::edges::{self, Widths};
use crate::fairing::fair;
use crate::geo::Frame;
use crate::raster::Raster;

pub const SPACING: f64 = 1.0;
/// Re-centre on the orthophoto asphalt, then fair; the second pass only trims the residual.
const FIT_PASSES: usize = 2;

/// Closed centreline, ~1 m spacing, index 0 at the world origin (the finish line).
pub fn centreline(frame: &Frame, circuit: &Circuit) -> Vec<[f64; 2]> {
    let ctrl = dedupe(&circuit.nodes.iter().map(|&p| frame.local(p)).collect::<Vec<_>>(), 0.5);
    let dense = closed_spline(&ctrl, 0.25);
    let fine = resample(&dense, 0.5, 0.0);
    // sigma = 3 m: removes OSM node kinks, corner apices move < 0.3 m.
    rebase(&smooth(&fine, 6.0))
}

/// Centreline fitted to the asphalt in the orthophoto and faired, with its half widths.
pub fn fit(osm: &[[f64; 2]], ortho: &Raster) -> (Vec<[f64; 2]>, Widths) {
    let mut pts = osm.to_vec();
    for _ in 0..FIT_PASSES {
        let widths = edges::detect(&pts, ortho);
        pts = rebase(&fair(&edges::recenter(&pts, &widths)));
    }
    let widths = edges::detect(&pts, ortho);
    (pts, widths)
}

/// Uniform 1 m resampling starting at the point closest to the origin.
pub fn rebase(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    resample(pts, SPACING, project(pts, [0.0, 0.0]))
}

pub struct Geom {
    pub pts: Vec<[f64; 2]>,
    pub tan: Vec<[f64; 2]>,
    pub half_left: Vec<f64>,
    pub half_right: Vec<f64>,
    pub z: Vec<f64>,
    /// Signed curvature (1/m, + = left), smoothed over ~20 m.
    pub kappa: Vec<f64>,
    pub len: f64,
}

impl Geom {
    pub fn new(pts: Vec<[f64; 2]>, half_left: Vec<f64>, half_right: Vec<f64>, z: Vec<f64>) -> Geom {
        let (_, len) = arc_lengths(&pts);
        let kappa = curvature(&pts, 10, len / pts.len() as f64);
        Geom { tan: tangents(&pts), pts, half_left, half_right, z, kappa, len }
    }

    pub fn n(&self) -> usize {
        self.pts.len()
    }

    pub fn ds(&self) -> f64 {
        self.len / self.pts.len() as f64
    }

    pub fn s(&self, i: usize) -> f64 {
        i as f64 * self.ds()
    }

    pub fn index_at(&self, s: f64) -> usize {
        ((s.rem_euclid(self.len) / self.ds()).round() as usize) % self.n()
    }

    /// Half width on `side` (+1 right, -1 left).
    pub fn half(&self, i: usize, side: i32) -> f64 {
        if side > 0 {
            self.half_right[i]
        } else {
            self.half_left[i]
        }
    }

    /// Point `off` metres from the centreline towards `side`.
    pub fn offset(&self, i: usize, side: i32, off: f64) -> [f64; 2] {
        let r = right_of(self.tan[i]);
        let k = side as f64 * off;
        [self.pts[i][0] + r[0] * k, self.pts[i][1] + r[1] * k]
    }
}
