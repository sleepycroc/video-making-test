//! DEM height field (terrarium z15, bicubic) conditioned to the circuit.

use crate::centerline::{smoothstep, tangents};
use crate::error::Result;
use crate::geo::{Frame, Rect};
use crate::poly;
use crate::spatial::PointIndex;
use crate::tiles::{self, Mosaic, TileSpan};
use common::{Terrain, TerrainMeta};
use rayon::prelude::*;

const DEM_ZOOM: u32 = 15;
pub const CELL: f64 = 4.0;

pub struct Dem {
    frame: Frame,
    mosaic: Mosaic<f32>,
}

impl Dem {
    pub fn load(frame: Frame, area: Rect) -> Result<Dem> {
        Ok(Dem { frame, mosaic: tiles::load_dem(TileSpan::covering(&frame, area.expand(50.0), DEM_ZOOM))? })
    }

    pub fn height(&self, p: [f64; 2]) -> f64 {
        self.mosaic.bicubic(self.frame.merc(p[0], p[1], DEM_ZOOM))
    }

    /// Natural terrain on a node grid: sample (i, j) sits at (x0 + i*cell, y0 + j*cell), row 0 south.
    pub fn grid(&self, area: Rect) -> Terrain {
        let nx = (area.width() / CELL).round() as usize + 1;
        let ny = (area.height() / CELL).round() as usize + 1;
        let meta = TerrainMeta { x0: area.x0, y0: area.y0, cell: CELL, nx, ny };
        let mut heights = vec![0f32; nx * ny];
        heights.par_chunks_mut(nx).enumerate().for_each(|(j, row)| {
            for (i, h) in row.iter_mut().enumerate() {
                *h = self.height([area.x0 + i as f64 * CELL, area.y0 + j as f64 * CELL]) as f32;
            }
        });
        Terrain { meta, heights }
    }
}

/// A ribbon (track or pit lane) flattened to its surface height.
pub struct Ribbon<'a> {
    pub pts: &'a [[f64; 2]],
    /// Surface height minus the clearance the mesh should keep under the asphalt.
    pub z: &'a [f64],
    pub half_left: &'a [f64],
    pub half_right: &'a [f64],
    /// Flat shoulder beyond the half width, then smoothstep blend width (m).
    pub shoulder: f64,
    pub blend: f64,
}

/// Blends every cell of `area` towards a target with weight from `weight_target` (None = untouched).
fn blend_cells(t: &mut Terrain, area: Rect, weight_target: impl Fn([f64; 2]) -> Option<(f64, f64)> + Sync) {
    let m = t.meta.clone();
    let i0 = ((area.x0 - m.x0) / m.cell).floor().max(0.0) as usize;
    let i1 = (((area.x1 - m.x0) / m.cell).ceil() as usize).min(m.nx - 1);
    let j0 = ((area.y0 - m.y0) / m.cell).floor().max(0.0) as usize;
    let j1 = (((area.y1 - m.y0) / m.cell).ceil() as usize).min(m.ny - 1);
    t.heights.par_chunks_mut(m.nx).enumerate().filter(|(j, _)| (j0..=j1).contains(j)).for_each(|(j, row)| {
        for (i, h) in row.iter_mut().enumerate().take(i1 + 1).skip(i0) {
            if let Some((w, target)) = weight_target([m.x0 + i as f64 * m.cell, m.y0 + j as f64 * m.cell]) {
                *h += ((target - *h as f64) * w) as f32;
            }
        }
    });
}

pub fn flatten_ribbon(t: &mut Terrain, r: &Ribbon<'_>) {
    let index = PointIndex::new(r.pts);
    let tan = tangents(r.pts);
    let max_half = r.half_left.iter().chain(r.half_right).fold(0.0f64, |a, &b| a.max(b));
    let reach = max_half + r.shoulder + r.blend;
    blend_cells(t, Rect::around(r.pts).expand(reach), |p| {
        let (i, d) = index.nearest(p, reach)?;
        let c = r.pts[i];
        let lateral = (p[0] - c[0]) * tan[i][1] - (p[1] - c[1]) * tan[i][0];
        let half = if lateral >= 0.0 { r.half_right[i] } else { r.half_left[i] };
        Some((1.0 - smoothstep((d - half - r.shoulder) / r.blend), r.z[i]))
    });
}

/// Levels a building footprint (plus `shoulder`) to `target`, blending over `blend` metres.
pub fn flatten_pad(t: &mut Terrain, ring: &[[f64; 2]], target: f64, shoulder: f64, blend: f64) {
    blend_cells(t, Rect::around(ring).expand(shoulder + blend), |p| {
        let d = poly::ring_dist(ring, p);
        (d < shoulder + blend).then(|| (1.0 - smoothstep((d - shoulder) / blend), target))
    });
}

/// Mean height of the terrain over a footprint (vertices and interior nodes).
pub fn mean_under(t: &Terrain, ring: &[[f64; 2]]) -> f64 {
    let hs = heights_under(t, ring);
    hs.iter().sum::<f64>() / hs.len() as f64
}

pub fn min_under(t: &Terrain, ring: &[[f64; 2]]) -> f64 {
    heights_under(t, ring).into_iter().fold(f64::MAX, f64::min)
}

fn heights_under(t: &Terrain, ring: &[[f64; 2]]) -> Vec<f64> {
    let r = Rect::around(ring);
    let mut hs: Vec<f64> = ring.iter().map(|p| t.height(p[0], p[1])).collect();
    let step = t.meta.cell / 2.0;
    let mut y = r.y0;
    while y <= r.y1 {
        let mut x = r.x0;
        while x <= r.x1 {
            if poly::contains(ring, [x, y]) {
                hs.push(t.height(x, y));
            }
            x += step;
        }
        y += step;
    }
    hs
}
