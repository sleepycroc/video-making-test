//! Planar polygon / polyline helpers (world x, y).

use crate::centerline::{dist, lerp2};

/// Shoelace signed area (positive = counter-clockwise).
pub fn signed_area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1]).sum::<f64>() / 2.0
}

pub fn centroid(poly: &[[f64; 2]]) -> [f64; 2] {
    let n = poly.len();
    let a = signed_area(poly);
    if a.abs() < 1e-9 {
        let s = poly.iter().fold([0.0, 0.0], |acc, p| [acc[0] + p[0], acc[1] + p[1]]);
        return [s[0] / n as f64, s[1] / n as f64];
    }
    let mut c = [0.0, 0.0];
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let k = p[0] * q[1] - q[0] * p[1];
        c[0] += (p[0] + q[0]) * k;
        c[1] += (p[1] + q[1]) * k;
    }
    [c[0] / (6.0 * a), c[1] / (6.0 * a)]
}

pub fn contains(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

pub fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, lerp2(a, b, t))
}

/// Distance to an open polyline.
pub fn polyline_dist(line: &[[f64; 2]], p: [f64; 2]) -> f64 {
    line.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f64::MAX, f64::min)
}

/// Distance to a closed ring's boundary (0 inside).
pub fn ring_dist(ring: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if contains(ring, p) {
        return 0.0;
    }
    let n = ring.len();
    (0..n).map(|i| seg_dist(p, ring[i], ring[(i + 1) % n])).fold(f64::MAX, f64::min)
}

/// Douglas-Peucker simplification of a closed ring.
pub fn simplify_ring(ring: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    if ring.len() < 4 {
        return ring.to_vec();
    }
    let far = (1..ring.len()).max_by(|&a, &b| dist(ring[0], ring[a]).total_cmp(&dist(ring[0], ring[b]))).unwrap_or(1);
    let mut a = simplify_open(&ring[..=far], tol);
    let mut tail: Vec<[f64; 2]> = ring[far..].to_vec();
    tail.push(ring[0]);
    let b = simplify_open(&tail, tol);
    a.pop();
    a.extend_from_slice(&b[..b.len() - 1]);
    a
}

fn simplify_open(line: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    let (first, last) = (line[0], line[line.len() - 1]);
    let (idx, dmax) = (1..line.len().saturating_sub(1))
        .map(|i| (i, seg_dist(line[i], first, last)))
        .fold((0, 0.0), |acc, x| if x.1 > acc.1 { x } else { acc });
    if dmax <= tol {
        return vec![first, last];
    }
    let mut left = simplify_open(&line[..=idx], tol);
    let right = simplify_open(&line[idx..], tol);
    left.pop();
    left.extend(right);
    left
}
