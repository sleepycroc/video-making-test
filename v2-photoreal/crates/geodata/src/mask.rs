//! Boolean masks on a raster's pixel grid.

use crate::geo::Rect;
use crate::poly;
use crate::raster::Raster;

pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
}

impl Mask {
    pub fn new(r: &Raster) -> Mask {
        Mask { w: r.w, h: r.h, on: vec![false; r.w * r.h] }
    }

    /// Sets every pixel whose centre lies inside `ring` (grown by `grow` metres).
    pub fn fill_ring(&mut self, r: &Raster, ring: &[[f64; 2]], grow: f64) {
        let b = Rect::around(ring).expand(grow + r.mpp);
        let [c0, r0] = r.to_pixel([b.x0, b.y1]).map(|v| v.max(0.0) as usize);
        let [c1, r1] = r.to_pixel([b.x1, b.y0]).map(|v| v.max(0.0) as usize);
        for row in r0..=r1.min(self.h - 1) {
            for col in c0..=c1.min(self.w - 1) {
                let p = centre(r, col, row);
                if (grow <= 0.0 && poly::contains(ring, p)) || (grow > 0.0 && poly::ring_dist(ring, p) <= grow) {
                    self.on[row * self.w + col] = true;
                }
            }
        }
    }

    /// Sets every pixel within `radius` of an open polyline.
    pub fn stamp_line(&mut self, r: &Raster, line: &[[f64; 2]], radius: f64) {
        for seg in line.windows(2) {
            let b = Rect::around(seg).expand(radius + r.mpp);
            let [c0, r0] = r.to_pixel([b.x0, b.y1]).map(|v| v.max(0.0) as usize);
            let [c1, r1] = r.to_pixel([b.x1, b.y0]).map(|v| v.max(0.0) as usize);
            for row in r0..=r1.min(self.h - 1) {
                for col in c0..=c1.min(self.w - 1) {
                    if poly::seg_dist(centre(r, col, row), seg[0], seg[1]) <= radius {
                        self.on[row * self.w + col] = true;
                    }
                }
            }
        }
    }
}

pub fn centre(r: &Raster, col: usize, row: usize) -> [f64; 2] {
    [r.rect.x0 + (col as f64 + 0.5) * r.mpp, r.rect.y1 - (row as f64 + 0.5) * r.mpp]
}
