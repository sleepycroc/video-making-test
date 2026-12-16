//! Curvature-aware fairing of the closed centreline: a penalised smoothing spline
//!   min  sum |p_i - q_i|^2  +  sum lambda_i |p_{i-1} - 2 p_i + p_{i+1}|^2
//! with lambda huge on straights (removes OSM node kinks and re-centring noise, cut-off
//! wavelength ~350 m) and small in corners (shape kept to a few centimetres). Solved
//! directly by banded Cholesky on the loop unrolled with a long overlap at both ends.

use crate::centerline::{box_filter, curvature, smoothstep};

const LAMBDA_STRAIGHT: f64 = 1e7;
const LAMBDA_CORNER: f64 = 10.0;
/// Curvature is measured over +-25 samples (~50 m) so the noise itself does not look like a corner.
const KAPPA_HALF: usize = 25;
const KAPPA_STRAIGHT: f64 = 1.0 / 400.0;
const KAPPA_CORNER: f64 = 1.0 / 150.0;
/// Corners stay soft this many samples before and after their curvature rises.
const PROTECT: usize = 15;
/// Stiffness ramps up over ~2 x RAMP samples into the straights, never into the corners.
const RAMP: usize = 50;
const OVERLAP: usize = 1500;

/// Lower-triangular Cholesky factor of a symmetric pentadiagonal matrix.
struct Banded {
    l0: Vec<f64>,
    l1: Vec<f64>,
    l2: Vec<f64>,
}

impl Banded {
    /// Factors the matrix with main diagonal `a0` and off-diagonals `a1` (i,i+1), `a2` (i,i+2).
    fn factor(a0: &[f64], a1: &[f64], a2: &[f64]) -> Banded {
        let m = a0.len();
        let (mut l0, mut l1, mut l2) = (vec![0.0; m], vec![0.0; m], vec![0.0; m]);
        for i in 0..m {
            let c2 = if i >= 2 { a2[i - 2] / l0[i - 2] } else { 0.0 };
            if i >= 2 {
                l2[i - 2] = c2;
            }
            let c1 = if i >= 1 { (a1[i - 1] - if i >= 2 { c2 * l1[i - 2] } else { 0.0 }) / l0[i - 1] } else { 0.0 };
            if i >= 1 {
                l1[i - 1] = c1;
            }
            l0[i] = (a0[i] - c1 * c1 - c2 * c2).sqrt();
        }
        Banded { l0, l1, l2 }
    }

    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let m = b.len();
        let mut y = vec![0.0; m];
        for i in 0..m {
            let mut v = b[i];
            if i >= 1 {
                v -= self.l1[i - 1] * y[i - 1];
            }
            if i >= 2 {
                v -= self.l2[i - 2] * y[i - 2];
            }
            y[i] = v / self.l0[i];
        }
        let mut x = vec![0.0; m];
        for i in (0..m).rev() {
            let mut v = y[i];
            if i + 1 < m {
                v -= self.l1[i] * x[i + 1];
            }
            if i + 2 < m {
                v -= self.l2[i] * x[i + 2];
            }
            x[i] = v / self.l0[i];
        }
        x
    }
}

/// ln(lambda) per sample: stiff where the ~50 m curvature is below KAPPA_STRAIGHT, with a
/// gradual ramp so the residual misfit of a stiff straight is not dumped at the corner entry.
fn log_lambda(q: &[[f64; 2]]) -> Vec<f64> {
    let n = q.len();
    let (ls, lc) = (LAMBDA_STRAIGHT.ln(), LAMBDA_CORNER.ln());
    let raw: Vec<f64> = curvature(q, KAPPA_HALF, 1.0)
        .iter()
        .map(|k| {
            let t = smoothstep((k.abs() - KAPPA_STRAIGHT) / (KAPPA_CORNER - KAPPA_STRAIGHT));
            ls * (1.0 - t) + lc * t
        })
        .collect();
    let protected: Vec<f64> =
        (0..n).map(|i| (0..=2 * PROTECT).map(|d| raw[(i + n + d - PROTECT) % n]).fold(f64::MAX, f64::min)).collect();
    let ramped = box_filter(&box_filter(&protected, RAMP), RAMP);
    ramped.iter().zip(&protected).map(|(r, p)| r.min(*p)).collect()
}

/// Faired copy of a closed, ~1 m spaced polyline (same sample count).
pub fn fair(q: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = q.len();
    let log_lam = log_lambda(q);
    let m = n + 2 * OVERLAP;
    let src = |j: usize| (j + n - OVERLAP % n) % n;
    let (mut a0, mut a1, mut a2) = (vec![1.0; m], vec![0.0; m], vec![0.0; m]);
    for j in 1..m - 1 {
        let l = log_lam[src(j)].exp();
        a0[j - 1] += l;
        a0[j] += 4.0 * l;
        a0[j + 1] += l;
        a1[j - 1] -= 2.0 * l;
        a1[j] -= 2.0 * l;
        a2[j - 1] += l;
    }
    let chol = Banded::factor(&a0, &a1, &a2);
    let [xs, ys] = [0, 1].map(|c| {
        let b: Vec<f64> = (0..m).map(|j| q[src(j)][c]).collect();
        chol.solve(&b)
    });
    (0..n).map(|i| [xs[i + OVERLAP], ys[i + OVERLAP]]).collect()
}
