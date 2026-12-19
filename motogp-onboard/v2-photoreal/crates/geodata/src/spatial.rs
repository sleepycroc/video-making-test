//! Bucketed nearest-vertex lookup on a polyline.

const BUCKET: f64 = 20.0;

pub struct PointIndex {
    x0: f64,
    y0: f64,
    nx: usize,
    ny: usize,
    buckets: Vec<Vec<u32>>,
    pts: Vec<[f64; 2]>,
}

impl PointIndex {
    pub fn new(pts: &[[f64; 2]]) -> PointIndex {
        let r = crate::geo::Rect::around(pts).expand(BUCKET);
        let nx = (r.width() / BUCKET).ceil() as usize;
        let ny = (r.height() / BUCKET).ceil() as usize;
        let mut buckets = vec![Vec::new(); nx * ny];
        for (i, p) in pts.iter().enumerate() {
            let (bx, by) = (((p[0] - r.x0) / BUCKET) as usize, ((p[1] - r.y0) / BUCKET) as usize);
            buckets[by * nx + bx].push(i as u32);
        }
        PointIndex { x0: r.x0, y0: r.y0, nx, ny, buckets, pts: pts.to_vec() }
    }

    /// Nearest vertex within `radius` metres: (index, distance).
    pub fn nearest(&self, p: [f64; 2], radius: f64) -> Option<(usize, f64)> {
        let span = (radius / BUCKET).ceil() as isize;
        let (cx, cy) = (((p[0] - self.x0) / BUCKET).floor() as isize, ((p[1] - self.y0) / BUCKET).floor() as isize);
        let mut best: Option<(usize, f64)> = None;
        for by in (cy - span).max(0)..=(cy + span).min(self.ny as isize - 1) {
            for bx in (cx - span).max(0)..=(cx + span).min(self.nx as isize - 1) {
                for &i in &self.buckets[by as usize * self.nx + bx as usize] {
                    let d = crate::centerline::dist(p, self.pts[i as usize]);
                    if d <= radius && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((i as usize, d));
                    }
                }
            }
        }
        best
    }
}
