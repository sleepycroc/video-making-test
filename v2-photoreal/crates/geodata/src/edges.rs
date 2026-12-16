//! Asphalt half widths from the orthophoto, and recentring of the centreline on them.

use crate::centerline::{gaussian, median_filter, right_of, tangents};
use crate::pixel::{classify, Px};
use crate::raster::Raster;
use rayon::prelude::*;

const SCAN_FROM: f64 = 3.0;
const SCAN_TO: f64 = 12.0;
const STEP: f64 = 0.25;
/// Consecutive non-asphalt samples that end the asphalt (0.75 m, wider than painted lines).
const RUN: usize = 3;
const DEFAULT_HALF: f64 = 7.0;
const HALF_RANGE: (f64, f64) = (4.5, 9.5);
/// Half widths vary along s on this scale (m) at most.
const WIDTH_SIGMA: f64 = 40.0;
/// The centre correction is a low-frequency signal: per-sample edges pick up pit-lane and
/// run-off asphalt and would otherwise make the line wobble on the straights.
const SHIFT_SIGMA: f64 = 60.0;
const MAX_SHIFT: f64 = 4.0;

pub struct Widths {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    /// Fraction of samples with a detected edge (left, right).
    pub detected: [f64; 2],
    /// Unfiltered edge distance per sample, NaN where none was found.
    raw_left: Vec<f64>,
    raw_right: Vec<f64>,
}

fn edge_distance(ortho: &Raster, c: [f64; 2], dir: [f64; 2]) -> Option<f64> {
    let (mut run, mut first_bad) = (0, 0.0);
    let mut t = SCAN_FROM;
    while t <= SCAN_TO {
        let px = ortho.at([c[0] + dir[0] * t, c[1] + dir[1] * t]).map(classify)?;
        if px == Px::Asphalt {
            run = 0;
        } else {
            if run == 0 {
                first_bad = t;
            }
            run += 1;
            if run >= RUN {
                return Some(first_bad);
            }
        }
        t += STEP;
    }
    None
}

fn raw_edges(pts: &[[f64; 2]], ortho: &Raster, side: f64) -> Vec<f64> {
    let tan = tangents(pts);
    (0..pts.len())
        .into_par_iter()
        .map(|i| {
            let r = right_of(tan[i]);
            edge_distance(ortho, pts[i], [r[0] * side, r[1] * side]).unwrap_or(f64::NAN)
        })
        .collect()
}

fn smooth_half(raw: &[f64]) -> Vec<f64> {
    let filled: Vec<f64> = median_filter(raw, 15)
        .into_iter()
        .map(|x| if x.is_nan() { DEFAULT_HALF } else { x.clamp(HALF_RANGE.0, HALF_RANGE.1) })
        .collect();
    gaussian(&filled, WIDTH_SIGMA)
}

pub fn detect(pts: &[[f64; 2]], ortho: &Raster) -> Widths {
    let (raw_left, raw_right) = (raw_edges(pts, ortho, -1.0), raw_edges(pts, ortho, 1.0));
    let found = |v: &[f64]| v.iter().filter(|x| !x.is_nan()).count() as f64 / v.len() as f64;
    Widths {
        left: smooth_half(&raw_left),
        right: smooth_half(&raw_right),
        detected: [found(&raw_left), found(&raw_right)],
        raw_left,
        raw_right,
    }
}

/// Moves the centreline towards the middle of the detected asphalt (low-pass, sigma 60 m).
pub fn recenter(pts: &[[f64; 2]], w: &Widths) -> Vec<[f64; 2]> {
    let trusted = |x: f64| !x.is_nan() && x < HALF_RANGE.1;
    let raw: Vec<f64> = w
        .raw_left
        .iter()
        .zip(&w.raw_right)
        .map(|(&l, &r)| if trusted(l) && trusted(r) { (r - l) / 2.0 } else { f64::NAN })
        .collect();
    let shift = gaussian(&raw, SHIFT_SIGMA);
    let tan = tangents(pts);
    pts.iter()
        .zip(tan.iter().zip(&shift))
        .map(|(p, (t, k))| {
            let k = if k.is_nan() { 0.0 } else { k.clamp(-MAX_SHIFT, MAX_SHIFT) };
            let r = right_of(*t);
            [p[0] + r[0] * k, p[1] + r[1] * k]
        })
        .collect()
}
