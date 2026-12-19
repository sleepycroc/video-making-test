//! Top-down debug render of the orthophoto with every derived layer on top.

use crate::error::Result;
use crate::raster::Raster;
use crate::track::Geom;
use common::{Barrier, Building, CornerInfo, KerbSpan, TreeInstance};
use image::{Rgb, RgbImage};

const TARGET_PX: usize = 2000;

pub struct Layers<'a> {
    pub geom: &'a Geom,
    pub corners: &'a [CornerInfo],
    pub kerbs: &'a [KerbSpan],
    pub barriers: &'a [Barrier],
    pub buildings: &'a [Building],
    pub trees: &'a [TreeInstance],
    pub pit: &'a [[f64; 2]],
}

/// 3x5 bitmap digits, one row per u8 (3 low bits, MSB = left column).
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 1, 1], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7],
];

struct Canvas<'a> {
    img: RgbImage,
    base: &'a Raster,
}

impl Canvas<'_> {
    fn dot(&mut self, p: [f64; 2], r: i64, c: [u8; 3]) {
        let [x, y] = self.base.to_pixel(p);
        for dy in -r..=r {
            for dx in -r..=r {
                let (px, py) = (x as i64 + dx, y as i64 + dy);
                if px >= 0 && py >= 0 && (px as u32) < self.img.width() && (py as u32) < self.img.height() {
                    self.img.put_pixel(px as u32, py as u32, Rgb(c));
                }
            }
        }
    }

    fn line(&mut self, a: [f64; 2], b: [f64; 2], r: i64, c: [u8; 3]) {
        let n = ((crate::centerline::dist(a, b) / self.base.mpp) * 2.0).ceil().max(1.0) as usize;
        for k in 0..=n {
            self.dot(crate::centerline::lerp2(a, b, k as f64 / n as f64), r, c);
        }
    }

    fn polyline(&mut self, pts: &[[f64; 2]], closed: bool, r: i64, c: [u8; 3]) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], r, c);
        }
        if closed && pts.len() > 2 {
            self.line(pts[pts.len() - 1], pts[0], r, c);
        }
    }

    fn number(&mut self, p: [f64; 2], n: u32, c: [u8; 3]) {
        let text = n.to_string();
        let scale = 4.0 * self.base.mpp;
        let w = text.len() as f64 * 4.0 * scale;
        for dy in -1..=6 {
            for dx in -1..=(text.len() as i64 * 4) {
                self.dot([p[0] - w / 2.0 + dx as f64 * scale, p[1] + 2.5 * scale - dy as f64 * scale], 2, [0, 0, 0]);
            }
        }
        for (k, ch) in text.bytes().enumerate() {
            for (row, bits) in DIGITS[(ch - b'0') as usize].iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        let x = p[0] - w / 2.0 + (k as f64 * 4.0 + col as f64) * scale;
                        self.dot([x, p[1] + 2.0 * scale - row as f64 * scale], 1, c);
                    }
                }
            }
        }
    }
}

pub fn render(ortho: &Raster, l: &Layers<'_>, path: &std::path::Path) -> Result<(u32, u32)> {
    let base = ortho.downsample(ortho.w.max(ortho.h).div_ceil(TARGET_PX));
    let mut cv = Canvas { img: base.to_image(), base: &base };
    let g = l.geom;
    for t in l.trees {
        cv.dot([t.pos[0], t.pos[1]], 0, [255, 140, 0]);
    }
    for b in l.buildings {
        cv.polyline(&b.footprint, true, 0, [255, 230, 0]);
    }
    cv.polyline(l.pit, false, 0, [200, 200, 200]);
    for b in l.barriers {
        let pts: Vec<[f64; 2]> = b.points.iter().map(|p| [p[0], p[1]]).collect();
        cv.polyline(&pts, false, 1, [40, 90, 255]);
    }
    for side in [-1, 1] {
        let edge: Vec<[f64; 2]> = (0..g.n()).map(|i| g.offset(i, side, g.half(i, side))).collect();
        cv.polyline(&edge, true, 0, [255, 255, 255]);
    }
    for k in l.kerbs {
        let (a, b) = (g.index_at(k.s_start), g.index_at(k.s_end));
        let pts: Vec<[f64; 2]> =
            (0..=(b + g.n() - a) % g.n()).map(|d| (a + d) % g.n()).map(|i| g.offset(i, k.side, g.half(i, k.side) + k.width / 2.0)).collect();
        cv.polyline(&pts, false, 1, [255, 0, 0]);
    }
    cv.polyline(&g.pts, true, 0, [0, 255, 0]);
    cv.line(g.offset(0, -1, g.half_left[0] + 3.0), g.offset(0, 1, g.half_right[0] + 3.0), 1, [255, 0, 255]);
    for c in l.corners {
        let i = g.index_at((c.s_start + c.s_end) / 2.0);
        cv.number(g.offset(i, -c.direction, g.half(i, -c.direction) + 40.0), c.number, [255, 255, 255]);
    }
    cv.img.save(path)?;
    Ok((cv.img.width(), cv.img.height()))
}
