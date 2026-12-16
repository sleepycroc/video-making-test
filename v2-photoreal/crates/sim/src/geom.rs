//! Track geometry, line nodes and the racing-line curve built from node offsets.

use common::{CornerInfo, TrackAsset};

const EDGE_MARGIN: f64 = 0.5;
const KERB_MAX: f64 = 0.9;
/// Mugello's steepest sections are ~10 %.
const MAX_GRADE: f64 = 0.10;
/// Spacing of the optimisation / line-control nodes (m).
pub const NODE_SPACING: f64 = 2.0;

pub struct Track {
    pub length: f64,
    pub s: Vec<f64>,
    pub c: Vec<[f64; 3]>,
    /// Unit normal pointing to the right of the race direction.
    pub nrm: Vec<[f64; 2]>,
    /// Allowed offset range (m, + = right).
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    pub corners: Vec<CornerInfo>,
}

fn in_span(s: f64, a: f64, b: f64) -> bool {
    if a <= b {
        s >= a && s <= b
    } else {
        s >= a || s <= b
    }
}

impl Track {
    pub fn new(a: &TrackAsset) -> Track {
        let n = a.points.len();
        let c: Vec<[f64; 3]> = a.points.iter().map(|p| p.pos).collect();
        let k = 3;
        let nrm = (0..n)
            .map(|i| {
                let (p, q) = (c[(i + n - k) % n], c[(i + k) % n]);
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let l = dx.hypot(dy);
                [dy / l, -dx / l]
            })
            .collect();
        let kerb = |s: f64, side: i32| {
            a.kerbs
                .iter()
                .filter(|k| k.side == side && in_span(s, k.s_start, k.s_end))
                .map(|k| k.width.min(KERB_MAX))
                .fold(None, |m: Option<f64>, w| Some(m.map_or(w, |m| m.max(w))))
        };
        let mut lo = Vec::with_capacity(n);
        let mut hi = Vec::with_capacity(n);
        for p in &a.points {
            let l = kerb(p.s, -1).map_or(p.half_left - EDGE_MARGIN, |w| p.half_left + w);
            let r = kerb(p.s, 1).map_or(p.half_right - EDGE_MARGIN, |w| p.half_right + w);
            lo.push(-l.max(0.0));
            hi.push(r.max(0.0));
        }
        Track {
            length: a.length,
            s: a.points.iter().map(|p| p.s).collect(),
            c,
            nrm,
            lo,
            hi,
            corners: a.corners.clone(),
        }
    }

    pub fn n(&self) -> usize {
        self.c.len()
    }
}

/// Control nodes at uniform centreline-index spacing; node j sits at index u[j].
pub struct Nodes {
    pub u: Vec<f64>,
    pub c: Vec<[f64; 2]>,
    pub nrm: Vec<[f64; 2]>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
}

impl Nodes {
    pub fn new(t: &Track) -> Nodes {
        let n = t.n();
        let m = ((t.length / NODE_SPACING).round() as usize).max(16);
        let mut nodes = Nodes { u: vec![], c: vec![], nrm: vec![], lo: vec![], hi: vec![] };
        for j in 0..m {
            let u = j as f64 * n as f64 / m as f64;
            let (i, f) = (u.floor() as usize % n, u.fract());
            let i2 = (i + 1) % n;
            let lerp = |a: f64, b: f64| a + (b - a) * f;
            let (a, b) = (t.nrm[i], t.nrm[i2]);
            let (nx, ny) = (lerp(a[0], b[0]), lerp(a[1], b[1]));
            let l = nx.hypot(ny);
            nodes.u.push(u);
            nodes.c.push([lerp(t.c[i][0], t.c[i2][0]), lerp(t.c[i][1], t.c[i2][1])]);
            nodes.nrm.push([nx / l, ny / l]);
            nodes.lo.push(t.lo[i].max(t.lo[i2]));
            nodes.hi.push(t.hi[i].min(t.hi[i2]));
        }
        nodes
    }

    pub fn m(&self) -> usize {
        self.u.len()
    }

    /// Node index nearest to centreline index `i`.
    pub fn node_of(&self, i: f64, n: usize) -> usize {
        ((i * self.m() as f64 / n as f64).round() as usize) % self.m()
    }

    /// `base + delta` kept inside the bounds without slope kinks: a hard clamp
    /// would put a curvature spike where the line meets an edge or a kerb ends,
    /// so the last step is a smoothing pass (overshoot stays within centimetres,
    /// well inside the 0.5 m edge margin).
    pub fn fit(&self, base: &[f64], delta: &[f64]) -> Vec<f64> {
        let mut d = delta.to_vec();
        for _ in 0..8 {
            for j in 0..d.len() {
                d[j] = d[j].clamp((self.lo[j] - base[j]).min(0.0), (self.hi[j] - base[j]).max(0.0));
            }
            d = smooth(&d, 8.0);
        }
        (0..d.len()).map(|j| base[j] + d[j]).collect()
    }
}

/// Periodic Gaussian smoothing with a sigma in samples.
pub fn smooth(v: &[f64], sigma: f64) -> Vec<f64> {
    let n = v.len() as isize;
    let r = (3.0 * sigma).ceil() as isize;
    let w: Vec<f64> = (-r..=r).map(|k| (-0.5 * (k as f64 / sigma).powi(2)).exp()).collect();
    let ws: f64 = w.iter().sum();
    (0..n)
        .map(|i| (-r..=r).map(|k| v[(i + k).rem_euclid(n) as usize] * w[(k + r) as usize]).sum::<f64>() / ws)
        .collect()
}

/// A line around the lap, one point per centreline index.
#[derive(Clone)]
pub struct Line {
    pub p: Vec<[f64; 3]>,
    pub off: Vec<f64>,
    /// Distance from point i to i+1 (wraps).
    pub ds: Vec<f64>,
    pub length: f64,
    pub heading: Vec<f64>,
    /// Signed horizontal curvature, + = turning left (1/m).
    pub kappa: Vec<f64>,
    /// Road surface slope along the line (rad, + = uphill), as rendered.
    pub surface_pitch: Vec<f64>,
    /// Slope and vertical curvature (1/m, + = compression) seen by the
    /// chassis: elevation averaged over the bike's wheelbase-to-suspension
    /// scale, which also rejects DEM noise.
    pub grade: Vec<f64>,
    pub kv: Vec<f64>,
}

impl Line {
    pub fn from_nodes(t: &Track, nodes: &Nodes, off: &[f64]) -> Line {
        let (n, m) = (t.n(), nodes.m());
        let q: Vec<[f64; 2]> = (0..m)
            .map(|j| [nodes.c[j][0] + off[j] * nodes.nrm[j][0], nodes.c[j][1] + off[j] * nodes.nrm[j][1]])
            .collect();
        let mut p = Vec::with_capacity(n);
        let mut lat = Vec::with_capacity(n);
        for i in 0..n {
            let u = i as f64 * m as f64 / n as f64;
            let (j, f) = (u.floor() as usize, u.fract());
            let g = |k: isize| q[(j as isize + k).rem_euclid(m as isize) as usize];
            let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
            let cr = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
            };
            let x = cr(p0[0], p1[0], p2[0], p3[0]);
            let y = cr(p0[1], p1[1], p2[1], p3[1]);
            p.push([x, y, t.c[i][2]]);
            lat.push((x - t.c[i][0]) * t.nrm[i][0] + (y - t.c[i][1]) * t.nrm[i][1]);
        }
        Line::from_points(p, lat)
    }

    fn from_points(p: Vec<[f64; 3]>, off: Vec<f64>) -> Line {
        let n = p.len();
        let ds: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % n]);
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
            })
            .collect();
        let length = ds.iter().sum();
        let at = |i: isize| p[i.rem_euclid(n as isize) as usize];
        let heading: Vec<f64> = (0..n as isize)
            .map(|i| {
                let (a, b) = (at(i - 1), at(i + 1));
                (b[1] - a[1]).atan2(b[0] - a[0])
            })
            .collect();
        let dsr = |i: isize| ds[i.rem_euclid(n as isize) as usize];
        let raw_k: Vec<f64> = (0..n as isize)
            .map(|i| {
                let hi = heading[(i + 2).rem_euclid(n as isize) as usize];
                let lo = heading[(i - 2).rem_euclid(n as isize) as usize];
                let mut d = hi - lo;
                d = (d + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI) - std::f64::consts::PI;
                d / (dsr(i - 2) + dsr(i - 1) + dsr(i) + dsr(i + 1))
            })
            .collect();
        let kappa = smooth(&raw_k, 2.0);
        let z: Vec<f64> = p.iter().map(|q| q[2]).collect();
        let deriv = |v: &[f64]| -> Vec<f64> {
            (0..n as isize)
                .map(|i| {
                    let (a, b) = (v[(i - 1).rem_euclid(n as isize) as usize], v[(i + 1).rem_euclid(n as isize) as usize]);
                    (b - a) / (dsr(i - 1) + dsr(i))
                })
                .collect()
        };
        let surface_pitch = deriv(&smooth(&z, 10.0)).iter().map(|s| s.atan()).collect();
        let grade = deriv(&smooth(&z, 40.0)).iter().map(|s| s.clamp(-MAX_GRADE, MAX_GRADE).atan()).collect();
        let kv = smooth(&deriv(&deriv(&smooth(&z, 80.0))), 20.0);
        Line { p, off, ds, length, heading, kappa, surface_pitch, grade, kv }
    }
}
