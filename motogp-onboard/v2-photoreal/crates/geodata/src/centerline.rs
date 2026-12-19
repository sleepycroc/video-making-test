//! Closed-curve geometry along the lap: spline, resampling, filters, curvature.

/// Centripetal Catmull-Rom through a closed control polygon, sampled every <= `step` metres.
pub fn closed_spline(ctrl: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let n = ctrl.len();
    let mut out = Vec::new();
    for i in 0..n {
        let p = [ctrl[(i + n - 1) % n], ctrl[i], ctrl[(i + 1) % n], ctrl[(i + 2) % n]];
        let t0 = 0.0;
        let t1 = t0 + dist(p[0], p[1]).sqrt();
        let t2 = t1 + dist(p[1], p[2]).sqrt();
        let t3 = t2 + dist(p[2], p[3]).sqrt();
        let m = (dist(p[1], p[2]) / step).ceil().max(1.0) as usize;
        for k in 0..m {
            let t = t1 + (t2 - t1) * k as f64 / m as f64;
            let a1 = lerp2(p[0], p[1], (t - t0) / (t1 - t0));
            let a2 = lerp2(p[1], p[2], (t - t1) / (t2 - t1));
            let a3 = lerp2(p[2], p[3], (t - t2) / (t3 - t2));
            let b1 = lerp2(a1, a2, (t - t0) / (t2 - t0));
            let b2 = lerp2(a2, a3, (t - t1) / (t3 - t1));
            out.push(lerp2(b1, b2, (t - t1) / (t2 - t1)));
        }
    }
    out
}

/// Drops control points closer than `min` to their predecessor (shared junction nodes).
pub fn dedupe(pts: &[[f64; 2]], min: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last().is_none_or(|&q| dist(p, q) >= min) {
            out.push(p);
        }
    }
    while out.len() > 2 && dist(out[0], out[out.len() - 1]) < min {
        out.pop();
    }
    out
}

pub fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub fn lerp2(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Cumulative arc length at each vertex and the closed length.
pub fn arc_lengths(pts: &[[f64; 2]]) -> (Vec<f64>, f64) {
    let mut s = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    for i in 0..pts.len() {
        s.push(acc);
        acc += dist(pts[i], pts[(i + 1) % pts.len()]);
    }
    (s, acc)
}

/// Point at arc length `s` (wrapped) on a closed polyline with precomputed arc lengths.
pub fn point_at(pts: &[[f64; 2]], arc: &[f64], len: f64, s: f64) -> [f64; 2] {
    let s = s.rem_euclid(len);
    let i = arc.partition_point(|&a| a <= s) - 1;
    let seg = dist(pts[i], pts[(i + 1) % pts.len()]);
    lerp2(pts[i], pts[(i + 1) % pts.len()], if seg > 0.0 { (s - arc[i]) / seg } else { 0.0 })
}

/// Uniform resampling of a closed polyline, first sample at arc length `s0`.
pub fn resample(pts: &[[f64; 2]], spacing: f64, s0: f64) -> Vec<[f64; 2]> {
    let (arc, len) = arc_lengths(pts);
    let n = (len / spacing).round() as usize;
    (0..n).map(|k| point_at(pts, &arc, len, s0 + k as f64 * len / n as f64)).collect()
}

/// Uniform resampling of an open polyline (both end points kept).
pub fn resample_open(pts: &[[f64; 2]], spacing: f64) -> Vec<[f64; 2]> {
    let mut arc = vec![0.0];
    for w in pts.windows(2) {
        arc.push(arc[arc.len() - 1] + dist(w[0], w[1]));
    }
    let len = arc[arc.len() - 1];
    let n = (len / spacing).round().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let s = len * k as f64 / n as f64;
            let i = (arc.partition_point(|&a| a <= s).max(1) - 1).min(pts.len() - 2);
            let seg = arc[i + 1] - arc[i];
            lerp2(pts[i], pts[i + 1], if seg > 0.0 { ((s - arc[i]) / seg).min(1.0) } else { 0.0 })
        })
        .collect()
}

/// Gaussian smoothing of a closed polyline; sigma in samples.
pub fn smooth(pts: &[[f64; 2]], sigma: f64) -> Vec<[f64; 2]> {
    let r = (3.0 * sigma).ceil() as isize;
    let w: Vec<f64> = (-r..=r).map(|k| (-((k * k) as f64) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f64 = w.iter().sum();
    let n = pts.len() as isize;
    (0..n)
        .map(|i| {
            let mut acc = [0.0, 0.0];
            for (k, wk) in (-r..=r).zip(&w) {
                let p = pts[(i + k).rem_euclid(n) as usize];
                acc[0] += p[0] * wk;
                acc[1] += p[1] * wk;
            }
            [acc[0] / total, acc[1] / total]
        })
        .collect()
}

/// Unit tangents by central difference.
pub fn tangents(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[(i + n - 1) % n], pts[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            [dx / l, dy / l]
        })
        .collect()
}

/// Right-hand unit normal of a unit tangent (race direction).
pub fn right_of(t: [f64; 2]) -> [f64; 2] {
    [t[1], -t[0]]
}

/// Signed curvature (1/m, positive = turning left) from the heading change over +-`half` samples.
pub fn curvature(pts: &[[f64; 2]], half: usize, spacing: f64) -> Vec<f64> {
    let tan = tangents(pts);
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (tan[(i + n - half) % n], tan[(i + half) % n]);
            (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]) / (2.0 * half as f64 * spacing)
        })
        .collect()
}

pub fn smoothstep(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Closed Gaussian filter (sigma in samples) ignoring NaN; NaN where no finite value is in reach.
pub fn gaussian(v: &[f64], sigma: f64) -> Vec<f64> {
    let r = (3.0 * sigma).ceil() as isize;
    let w: Vec<f64> = (-r..=r).map(|k| (-((k * k) as f64) / (2.0 * sigma * sigma)).exp()).collect();
    let n = v.len() as isize;
    (0..n)
        .map(|i| {
            let (mut acc, mut total) = (0.0, 0.0);
            for (k, wk) in (-r..=r).zip(&w) {
                let x = v[(i + k).rem_euclid(n) as usize];
                if !x.is_nan() {
                    acc += x * wk;
                    total += wk;
                }
            }
            if total > 0.0 { acc / total } else { f64::NAN }
        })
        .collect()
}

/// Closed moving average over +-`half` samples.
pub fn box_filter(v: &[f64], half: usize) -> Vec<f64> {
    let n = v.len() as isize;
    let h = half as isize;
    (0..n).map(|i| (-h..=h).map(|k| v[(i + k).rem_euclid(n) as usize]).sum::<f64>() / (2 * h + 1) as f64).collect()
}

/// Closed running median over +-`half` samples, ignoring NaN; NaN where the whole window is NaN.
pub fn median_filter(v: &[f64], half: usize) -> Vec<f64> {
    let n = v.len() as isize;
    let h = half as isize;
    (0..n)
        .map(|i| {
            let mut win: Vec<f64> =
                (-h..=h).map(|k| v[(i + k).rem_euclid(n) as usize]).filter(|x| !x.is_nan()).collect();
            if win.is_empty() {
                return f64::NAN;
            }
            win.sort_by(f64::total_cmp);
            win[win.len() / 2]
        })
        .collect()
}

/// Arc length of the closest point on a closed polyline.
pub fn project(pts: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let (arc, _) = arc_lengths(pts);
    let mut best = (f64::MAX, 0.0);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = dist(p, lerp2(a, b, t));
        if d < best.0 {
            best = (d, arc[i] + t * l2.sqrt());
        }
    }
    best.1
}
