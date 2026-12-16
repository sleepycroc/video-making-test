//! North-up RGB rasters in the local metric frame (row 0 = north edge y1).

use crate::error::Result;
use crate::geo::{Frame, Rect};
use crate::tiles::Mosaic;
use common::OrthoImage;
use rayon::prelude::*;
use std::path::Path;

pub struct Raster {
    /// Exact covered rectangle: pixel (c, r) spans x0 + c*mpp .. x0 + (c+1)*mpp, y1 - (r+1)*mpp .. y1 - r*mpp.
    pub rect: Rect,
    pub mpp: f64,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

impl Raster {
    pub fn reproject(frame: &Frame, mosaic: &Mosaic<[u8; 3]>, area: Rect, mpp: f64) -> Raster {
        let (w, h) = ((area.width() / mpp).ceil() as usize, (area.height() / mpp).ceil() as usize);
        let rect = Rect { x0: area.x0, x1: area.x0 + w as f64 * mpp, y1: area.y1, y0: area.y1 - h as f64 * mpp };
        let z = mosaic.span.z;
        let mut px = vec![[0u8; 3]; w * h];
        px.par_chunks_mut(w).enumerate().for_each(|(r, row)| {
            let y = rect.y1 - (r as f64 + 0.5) * mpp;
            for (c, p) in row.iter_mut().enumerate() {
                *p = mosaic.bilinear(frame.merc(rect.x0 + (c as f64 + 0.5) * mpp, y, z));
            }
        });
        Raster { rect, mpp, w, h, px }
    }

    /// Fractional (column, row) of a world point.
    pub fn to_pixel(&self, p: [f64; 2]) -> [f64; 2] {
        [(p[0] - self.rect.x0) / self.mpp, (self.rect.y1 - p[1]) / self.mpp]
    }

    /// Nearest pixel at a world point, None outside the raster.
    pub fn at(&self, p: [f64; 2]) -> Option<[u8; 3]> {
        let [c, r] = self.to_pixel(p);
        (c >= 0.0 && r >= 0.0 && (c as usize) < self.w && (r as usize) < self.h)
            .then(|| self.px[r as usize * self.w + c as usize])
    }

    /// Box-filtered integer downscale; the covered rectangle shrinks to whole output pixels.
    pub fn downsample(&self, f: usize) -> Raster {
        let (w, h) = (self.w / f, self.h / f);
        let mut px = vec![[0u8; 3]; w * h];
        px.par_chunks_mut(w).enumerate().for_each(|(r, row)| {
            for (c, out) in row.iter_mut().enumerate() {
                let mut acc = [0u32; 3];
                for j in 0..f {
                    for i in 0..f {
                        let p = self.px[(r * f + j) * self.w + c * f + i];
                        (0..3).for_each(|k| acc[k] += p[k] as u32);
                    }
                }
                *out = acc.map(|a| (a / (f * f) as u32) as u8);
            }
        });
        let mpp = self.mpp * f as f64;
        let rect = Rect { x0: self.rect.x0, x1: self.rect.x0 + w as f64 * mpp, y1: self.rect.y1, y0: self.rect.y1 - h as f64 * mpp };
        Raster { rect, mpp, w, h, px }
    }

    pub fn to_image(&self) -> image::RgbImage {
        image::RgbImage::from_raw(self.w as u32, self.h as u32, self.px.iter().flatten().copied().collect())
            .expect("buffer matches dimensions")
    }

    pub fn save_jpeg(&self, path: &Path, quality: u8) -> Result<u64> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality).encode_image(&self.to_image())?;
        Ok(std::fs::metadata(path)?.len())
    }

    pub fn entry(&self, file: &str) -> OrthoImage {
        OrthoImage {
            file: file.to_string(),
            x0: self.rect.x0,
            y0: self.rect.y0,
            x1: self.rect.x1,
            y1: self.rect.y1,
            metres_per_pixel: self.mpp,
        }
    }
}
