//! Corner table from the named raceway ways; Biondetti (ref 13) is split at its
//! left-right curvature flip, so Bucine becomes corner 15.

use crate::centerline::project;
use crate::circuit::Circuit;
use crate::error::{GeoError, Result};
use crate::geo::Frame;
use crate::track::Geom;
use common::CornerInfo;

const BIONDETTI_REF: u32 = 13;

fn direction(g: &Geom, s0: f64, s1: f64) -> i32 {
    let (a, b) = (g.index_at(s0), g.index_at(s1));
    let n = g.n();
    let total: f64 = (0..=(b + n - a) % n).map(|k| g.kappa[(a + k) % n]).sum();
    if total > 0.0 {
        -1
    } else {
        1
    }
}

/// |curvature|-weighted centre of the corner span (stable where the curvature has a plateau).
pub fn apex(g: &Geom, c: &CornerInfo) -> [f64; 2] {
    let (a, n) = (g.index_at(c.s_start), g.n());
    let (mut weight, mut moment) = (0.0, 0.0);
    for k in 0..=((c.s_end - c.s_start) / g.ds()) as usize {
        let w = g.kappa[(a + k) % n].abs();
        weight += w;
        moment += w * k as f64;
    }
    g.pts[(a + (moment / weight).round() as usize) % n]
}

pub fn build(g: &Geom, frame: &Frame, circuit: &Circuit) -> Result<Vec<CornerInfo>> {
    let mut out = Vec::new();
    for w in &circuit.ways {
        let (Some(r), Some(name)) = (w.reference, w.name.as_ref()) else { continue };
        let s0 = project(&g.pts, frame.local(w.first));
        let mut s1 = project(&g.pts, frame.local(w.last));
        if s1 < s0 {
            s1 += g.len;
        }
        if r != BIONDETTI_REF {
            let number = if r > BIONDETTI_REF { r + 1 } else { r };
            out.push(CornerInfo { number, name: name.clone(), s_start: s0, s_end: s1, direction: direction(g, s0, s1) });
            continue;
        }
        let mid = (s0 + s1) / 2.0;
        let flip = (g.index_at(s0)..g.index_at(s1))
            .filter(|&i| g.kappa[i].signum() != g.kappa[i + 1].signum())
            .map(|i| g.s(i))
            .min_by(|a, b| (a - mid).abs().total_cmp(&(b - mid).abs()))
            .ok_or_else(|| GeoError::Data("Biondetti has no curvature sign change".into()))?;
        for (k, (a, b)) in [(s0, flip), (flip, s1)].into_iter().enumerate() {
            out.push(CornerInfo {
                number: r + k as u32,
                name: format!("{name} {}", k + 1),
                s_start: a,
                s_end: b,
                direction: direction(g, a, b),
            });
        }
    }
    out.sort_by_key(|c| c.number);
    Ok(out)
}
