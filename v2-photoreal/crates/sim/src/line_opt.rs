//! Racing line: minimise  sum |D2 P|^2 / h^3  +  lambda * sum |D3 P|^2 / h^5
//! (discrete  integral(kappa^2) + lambda * integral(kappa'^2)) over the node
//! offsets inside the track bounds. The curvature term gives the
//! minimum-curvature line; the curvature-rate term stops it weaving through
//! centreline noise. Solved by multilevel projected SOR: coarse grids resolve
//! the long, slow-converging modes, fine grids the detail.

use crate::geom::Nodes;

const OMEGA: f64 = 1.5;
/// Curvature-rate weight lambda (m^2).
const LAMBDA: f64 = 9.0;

struct Level {
    c: Vec<[f64; 2]>,
    nrm: Vec<[f64; 2]>,
    lo: Vec<f64>,
    hi: Vec<f64>,
    /// Weight of the third-difference term relative to the second: lambda / h^2.
    w3: f64,
}

fn solve(l: &Level, x: &mut [f64], max_sweeps: usize) {
    let k = x.len();
    let at = |j: isize| j.rem_euclid(k as isize) as usize;
    let pos = |j: usize, x: &[f64]| [l.c[j][0] + x[j] * l.nrm[j][0], l.c[j][1] + x[j] * l.nrm[j][1]];
    let p: Vec<[f64; 2]> = (0..k).map(|j| pos(j, x)).collect();
    let d2 = |j: isize| {
        let (a, b, c) = (p[at(j - 1)], p[at(j)], p[at(j + 1)]);
        [a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]]
    };
    let mut r2: Vec<[f64; 2]> = (0..k as isize).map(d2).collect();
    let d3 = |r2: &[[f64; 2]], j: usize| {
        let n = r2[(j + 1) % k];
        [n[0] - r2[j][0], n[1] - r2[j][1]]
    };
    let mut r3: Vec<[f64; 2]> = (0..k).map(|j| d3(&r2, j)).collect();
    let hess = 6.0 + l.w3 * 20.0;
    let c2 = [(-1isize, 1.0), (0, -2.0), (1, 1.0)];
    let c3 = [(-2isize, 1.0), (-1, -3.0), (0, 3.0), (1, -1.0)];
    for _ in 0..max_sweeps {
        let mut max_step: f64 = 0.0;
        for i in 0..k {
            let nv = l.nrm[i];
            let dot = |r: [f64; 2]| nv[0] * r[0] + nv[1] * r[1];
            let g2: f64 = c2.iter().map(|&(o, w)| w * dot(r2[at(i as isize + o)])).sum();
            let g3: f64 = c3.iter().map(|&(o, w)| w * dot(r3[at(i as isize + o)])).sum();
            let step = -OMEGA * (g2 + l.w3 * g3) / hess;
            let new = (x[i] + step).clamp(l.lo[i], l.hi[i]);
            let d = new - x[i];
            if d == 0.0 {
                continue;
            }
            x[i] = new;
            for &(o, w) in &c2 {
                let j = at(i as isize + o);
                r2[j][0] += w * d * nv[0];
                r2[j][1] += w * d * nv[1];
            }
            for &(o, w) in &c3 {
                let j = at(i as isize + o);
                r3[j][0] += w * d * nv[0];
                r3[j][1] += w * d * nv[1];
            }
            max_step = max_step.max(d.abs());
        }
        if max_step < 1e-7 {
            break;
        }
    }
}

pub fn optimise(nodes: &Nodes, spacing: f64) -> Vec<f64> {
    let m = nodes.m();
    let mut x: Vec<f64> = Vec::new();
    for shift in (0..=4).rev() {
        let k = m >> shift;
        let idx: Vec<usize> = (0..k).map(|t| t * m / k).collect();
        let h = spacing * m as f64 / k as f64;
        let lvl = Level {
            c: idx.iter().map(|&j| nodes.c[j]).collect(),
            nrm: idx.iter().map(|&j| nodes.nrm[j]).collect(),
            lo: idx.iter().map(|&j| nodes.lo[j]).collect(),
            hi: idx.iter().map(|&j| nodes.hi[j]).collect(),
            w3: LAMBDA / (h * h),
        };
        let mut xl: Vec<f64> = if x.is_empty() {
            vec![0.0; k]
        } else {
            let kp = x.len();
            (0..k)
                .map(|t| {
                    let u = t as f64 * kp as f64 / k as f64;
                    let (a, f) = (u.floor() as usize % kp, u.fract());
                    x[a] * (1.0 - f) + x[(a + 1) % kp] * f
                })
                .collect()
        };
        for (j, v) in xl.iter_mut().enumerate() {
            *v = v.clamp(lvl.lo[j], lvl.hi[j]);
        }
        solve(&lvl, &mut xl, if shift == 4 { 60_000 } else { 10_000 });
        x = xl;
    }
    x
}
