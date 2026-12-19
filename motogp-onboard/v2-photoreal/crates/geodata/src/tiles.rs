//! Slippy-map tile download (<= 8 concurrent, disk cached) and mosaics in mercator pixel space.

use crate::error::{GeoError, Result};
use crate::fetch::{self, Body, Request};
use crate::geo::{Frame, Rect};
use rayon::prelude::*;
use std::path::PathBuf;

pub const TILE: usize = 256;
const MAX_CONCURRENT: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct TileSpan {
    pub z: u32,
    pub tx0: u32,
    pub ty0: u32,
    pub ntx: u32,
    pub nty: u32,
}

impl TileSpan {
    pub fn covering(frame: &Frame, r: Rect, z: u32) -> TileSpan {
        let g = [[r.x0, r.y0], [r.x1, r.y0], [r.x0, r.y1], [r.x1, r.y1]].map(|c| frame.merc(c[0], c[1], z));
        let lo = |k: usize| (g.iter().map(|p| p[k]).fold(f64::MAX, f64::min) / TILE as f64).floor() as u32;
        let hi = |k: usize| (g.iter().map(|p| p[k]).fold(f64::MIN, f64::max) / TILE as f64).floor() as u32;
        TileSpan { z, tx0: lo(0), ty0: lo(1), ntx: hi(0) - lo(0) + 1, nty: hi(1) - lo(1) + 1 }
    }

    fn tiles(&self) -> Vec<(u32, u32)> {
        (0..self.nty).flat_map(|j| (0..self.ntx).map(move |i| (self.tx0 + i, self.ty0 + j))).collect()
    }
}

/// Tiles stitched into one buffer; pixel (i, j) is global mercator pixel (tx0*256 + i, ty0*256 + j).
pub struct Mosaic<T> {
    pub span: TileSpan,
    pub w: usize,
    pub h: usize,
    pub px: Vec<T>,
}

impl<T: Copy + Default> Mosaic<T> {
    fn assemble(span: TileSpan, tiles: Vec<Vec<T>>) -> Self {
        let (w, h) = (span.ntx as usize * TILE, span.nty as usize * TILE);
        let mut px = vec![T::default(); w * h];
        for (k, tile) in tiles.iter().enumerate() {
            let (ti, tj) = (k % span.ntx as usize, k / span.ntx as usize);
            for r in 0..TILE {
                let dst = (tj * TILE + r) * w + ti * TILE;
                px[dst..dst + TILE].copy_from_slice(&tile[r * TILE..(r + 1) * TILE]);
            }
        }
        Mosaic { span, w, h, px }
    }

    /// Continuous buffer coordinates of a global pixel position (pixel centres at +0.5).
    fn local(&self, g: [f64; 2]) -> [f64; 2] {
        [g[0] - (self.span.tx0 as usize * TILE) as f64 - 0.5, g[1] - (self.span.ty0 as usize * TILE) as f64 - 0.5]
    }

    fn get(&self, i: isize, j: isize) -> T {
        let i = i.clamp(0, self.w as isize - 1) as usize;
        let j = j.clamp(0, self.h as isize - 1) as usize;
        self.px[j * self.w + i]
    }
}

impl Mosaic<[u8; 3]> {
    pub fn bilinear(&self, g: [f64; 2]) -> [u8; 3] {
        let [fx, fy] = self.local(g);
        let (i, j) = (fx.floor() as isize, fy.floor() as isize);
        let (tx, ty) = (fx - i as f64, fy - j as f64);
        let (a, b, c, d) = (self.get(i, j), self.get(i + 1, j), self.get(i, j + 1), self.get(i + 1, j + 1));
        std::array::from_fn(|k| {
            let top = a[k] as f64 * (1.0 - tx) + b[k] as f64 * tx;
            let bot = c[k] as f64 * (1.0 - tx) + d[k] as f64 * tx;
            (top * (1.0 - ty) + bot * ty).round() as u8
        })
    }
}

impl Mosaic<f32> {
    /// Catmull-Rom bicubic interpolation.
    pub fn bicubic(&self, g: [f64; 2]) -> f64 {
        let [fx, fy] = self.local(g);
        let (i, j) = (fx.floor() as isize, fy.floor() as isize);
        let (wx, wy) = (cubic_weights(fx - i as f64), cubic_weights(fy - j as f64));
        let mut sum = 0.0;
        for (b, wyb) in wy.iter().enumerate() {
            for (a, wxa) in wx.iter().enumerate() {
                sum += wxa * wyb * self.get(i + a as isize - 1, j + b as isize - 1) as f64;
            }
        }
        sum
    }
}

fn cubic_weights(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) / 2.0, (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0, (-3.0 * t3 + 4.0 * t2 + t) / 2.0, (t3 - t2) / 2.0]
}

#[derive(Clone, Copy)]
enum Source {
    Esri,
    Terrarium,
}

impl Source {
    fn fetch(self, z: u32, x: u32, y: u32) -> Result<Vec<u8>> {
        let (url, dir, ext, body) = match self {
            Source::Esri => (
                format!("https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}"),
                "esri",
                "jpg",
                Body::Jpeg,
            ),
            Source::Terrarium => (
                format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png"),
                "terrarium",
                "png",
                Body::Png,
            ),
        };
        let path: PathBuf =
            common::workspace_root().join("cache").join(dir).join(z.to_string()).join(format!("{x}_{y}.{ext}"));
        fetch::cached(Request::Get(&url), body, &path)
    }
}

fn throttled<T: Send>(span: TileSpan, f: impl Fn(u32, u32) -> Result<Vec<T>> + Sync) -> Result<Vec<Vec<T>>> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(MAX_CONCURRENT)
        .build()
        .map_err(|e| GeoError::Data(format!("thread pool: {e}")))?;
    pool.install(|| span.tiles().par_iter().map(|&(x, y)| f(x, y)).collect())
}

fn decode_rgb(bytes: &[u8]) -> Result<Vec<[u8; 3]>> {
    let img = image::load_from_memory(bytes)?.to_rgb8();
    if img.width() as usize != TILE || img.height() as usize != TILE {
        return Err(GeoError::Data(format!("tile is {}x{}", img.width(), img.height())));
    }
    Ok(img.pixels().map(|p| p.0).collect())
}

/// ESRI answers missing high zooms with a flat grey "Map data not yet available" tile.
fn is_placeholder(px: &[[u8; 3]]) -> bool {
    let grey = px.iter().filter(|p| p.iter().all(|&c| (196..=212).contains(&c))).count();
    grey * 10 > px.len() * 8
}

fn esri_tile(z: u32, x: u32, y: u32) -> Result<Vec<[u8; 3]>> {
    let px = decode_rgb(&Source::Esri.fetch(z, x, y)?)?;
    if z == 0 || !is_placeholder(&px) {
        return Ok(px);
    }
    let parent = esri_tile(z - 1, x / 2, y / 2)?;
    let (ox, oy) = ((x % 2) as usize * TILE / 2, (y % 2) as usize * TILE / 2);
    Ok((0..TILE * TILE).map(|k| parent[(oy + k / TILE / 2) * TILE + ox + (k % TILE) / 2]).collect())
}

pub fn load_rgb(span: TileSpan) -> Result<Mosaic<[u8; 3]>> {
    Ok(Mosaic::assemble(span, throttled(span, |x, y| esri_tile(span.z, x, y))?))
}

/// Terrarium elevation tiles: height = R*256 + G + B/256 - 32768 (metres).
pub fn load_dem(span: TileSpan) -> Result<Mosaic<f32>> {
    let tiles = throttled(span, |x, y| {
        Ok(decode_rgb(&Source::Terrarium.fetch(span.z, x, y)?)?
            .iter()
            .map(|p| (p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0) - 32768.0)
            .collect())
    })?;
    Ok(Mosaic::assemble(span, tiles))
}
