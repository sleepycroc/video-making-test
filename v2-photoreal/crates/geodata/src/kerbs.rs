//! Red/white kerbs detected just outside the asphalt edge, with curvature fallbacks.

use crate::pixel::{classify, Px};
use crate::raster::Raster;
use crate::track::Geom;
use common::{CornerInfo, KerbSpan};

const BAND: (f64, f64) = (-0.4, 1.8);
const BAND_STEP: f64 = 0.2;
const MAX_GAP: usize = 3;
const MIN_RUN: usize = 5;
const FALLBACK_WIDTH: f64 = 1.2;

pub struct Kerbs {
    pub spans: Vec<KerbSpan>,
    pub detected: usize,
    pub fallback: usize,
}

struct Sample {
    red: bool,
    white: bool,
    /// Outermost red/white offset beyond the edge (m).
    reach: f64,
}

fn sample(g: &Geom, ortho: &Raster, i: usize, side: i32) -> Sample {
    let edge = g.half(i, side);
    let (mut red, mut white, mut reach) = (0, 0, 0.0);
    let mut t = BAND.0;
    while t <= BAND.1 {
        match ortho.at(g.offset(i, side, edge + t)).map(classify) {
            Some(Px::Red) => {
                red += 1;
                reach = t;
            }
            Some(Px::White) => {
                white += 1;
                reach = t;
            }
            _ => {}
        }
        t += BAND_STEP;
    }
    Sample { red: red >= 2, white: white >= 2, reach }
}

fn any_within(flags: &[bool], i: usize, half: usize) -> bool {
    let n = flags.len();
    (0..=2 * half).any(|k| flags[(i + n + k - half) % n])
}

/// Runs of true (wrapping), gaps up to MAX_GAP bridged: (start index, length).
fn runs(flags: &[bool]) -> Vec<(usize, usize)> {
    let n = flags.len();
    let mut bridged = flags.to_vec();
    for i in 0..n {
        if flags[i] && !flags[(i + 1) % n] {
            if let Some(k) = (2..=MAX_GAP + 1).find(|k| flags[(i + k) % n]) {
                (1..k).for_each(|d| bridged[(i + d) % n] = true);
            }
        }
    }
    let Some(start) = (0..n).find(|&i| !bridged[i]) else { return vec![(0, n)] };
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let k = (start + i) % n;
        if bridged[k] {
            let len = (i..n).take_while(|&j| bridged[(start + j) % n]).count();
            out.push((k, len));
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

/// Pushes a span, splitting it where it wraps past the finish line.
fn push_span(out: &mut Vec<KerbSpan>, g: &Geom, s0: f64, s1: f64, side: i32, width: f64) {
    let (a, b) = (s0.rem_euclid(g.len), s0.rem_euclid(g.len) + (s1 - s0));
    if b > g.len {
        out.push(KerbSpan { s_start: a, s_end: g.len, side, width });
        out.push(KerbSpan { s_start: 0.0, s_end: b - g.len, side, width });
    } else {
        out.push(KerbSpan { s_start: a, s_end: b, side, width });
    }
}

pub fn detect(g: &Geom, ortho: &Raster, corners: &[CornerInfo]) -> Kerbs {
    let mut spans = Vec::new();
    for side in [-1, 1] {
        let samples: Vec<Sample> = (0..g.n()).map(|i| sample(g, ortho, i, side)).collect();
        let red: Vec<bool> = samples.iter().map(|s| s.red).collect();
        let white: Vec<bool> = samples.iter().map(|s| s.white).collect();
        let kerb: Vec<bool> = (0..g.n()).map(|i| any_within(&red, i, 2) && any_within(&white, i, 3)).collect();
        for (start, len) in runs(&kerb).into_iter().filter(|r| r.1 >= MIN_RUN) {
            let mut reach: Vec<f64> = (start..start + len).map(|k| samples[k % g.n()].reach).collect();
            reach.sort_by(f64::total_cmp);
            let width = reach[reach.len() / 2].clamp(1.0, 1.5);
            push_span(&mut spans, g, g.s(start), g.s(start + len), side, width);
        }
    }
    let detected = spans.len();
    let covered = |side: i32, a: f64, b: f64, spans: &[KerbSpan]| {
        spans.iter().any(|k| k.side == side && k.s_start < b && k.s_end > a)
    };
    let mut fallback = Vec::new();
    for c in corners {
        let span_len = c.s_end - c.s_start;
        let apex = (g.index_at(c.s_start)..=g.index_at(c.s_start) + span_len as usize)
            .max_by(|&a, &b| g.kappa[a % g.n()].abs().total_cmp(&g.kappa[b % g.n()].abs()))
            .map(|i| g.s(i))
            .unwrap_or(c.s_start);
        let reach = (span_len / 4.0).clamp(15.0, 40.0);
        let inside = c.direction;
        if !covered(inside, c.s_start - 10.0, c.s_end + 10.0, &spans) {
            push_span(&mut fallback, g, apex - reach, apex + reach, inside, FALLBACK_WIDTH);
        }
        if !covered(-inside, c.s_start - 10.0, c.s_end + 25.0, &spans) {
            push_span(&mut fallback, g, apex, c.s_end + 20.0, -inside, FALLBACK_WIDTH);
        }
    }
    let n_fallback = fallback.len();
    spans.extend(fallback);
    spans.sort_by(|a, b| a.s_start.total_cmp(&b.s_start));
    Kerbs { spans, detected, fallback: n_fallback }
}
