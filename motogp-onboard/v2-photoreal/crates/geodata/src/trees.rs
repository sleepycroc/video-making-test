//! Tree instances from canopy classification of the 2 m orthophoto (dark, textured green),
//! optionally reinforced by OSM woodland, up to 2.5 km from the circuit.

use crate::mask::{centre, Mask};
use crate::pixel::{classify, lum, Px};
use crate::raster::Raster;
use common::{Terrain, TreeInstance};
use rayon::prelude::*;

const MAX_DIST: f64 = 2500.0;
const MAX_TREES: usize = 80_000;
/// One tree per ~30 m^2 of canopy near the track.
const BASE_SPACING: f64 = 5.5;
const TEXTURE_MIN: f64 = 6.0;
const ISOLATED_MAX_M2: f64 = 120.0;

pub struct TreeInputs<'a> {
    pub mid: &'a Raster,
    pub centreline: &'a [[f64; 2]],
    /// Pixels where trees may not stand (corridor, run-off, buildings, pit lane).
    pub excluded: &'a Mask,
    pub woods: &'a Mask,
    pub terrain: &'a Terrain,
}

pub struct TreeStats {
    pub canopy_m2: f64,
    pub blobs: usize,
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Chamfer distance (metres) from every pixel to the nearest centreline sample.
fn distance_to_track(r: &Raster, line: &[[f64; 2]]) -> Vec<f32> {
    let mut d = vec![f32::MAX; r.w * r.h];
    for p in line {
        let [c, row] = r.to_pixel(*p);
        if c >= 0.0 && row >= 0.0 && (c as usize) < r.w && (row as usize) < r.h {
            d[row as usize * r.w + c as usize] = 0.0;
        }
    }
    let (a, b) = (r.mpp as f32, (r.mpp * std::f64::consts::SQRT_2) as f32);
    let fwd = [(-1isize, 0isize, a), (0, -1, a), (-1, -1, b), (1, -1, b)];
    for pass in 0..2 {
        for k in 0..r.w * r.h {
            let k = if pass == 0 { k } else { r.w * r.h - 1 - k };
            let (i, j) = ((k % r.w) as isize, (k / r.w) as isize);
            for &(di, dj, cost) in &fwd {
                let (ni, nj) = if pass == 0 { (i + di, j + dj) } else { (i - di, j - dj) };
                if ni >= 0 && nj >= 0 && (ni as usize) < r.w && (nj as usize) < r.h {
                    let v = d[nj as usize * r.w + ni as usize] + cost;
                    if v < d[k] {
                        d[k] = v;
                    }
                }
            }
        }
    }
    d
}

fn canopy(inp: &TreeInputs, dist: &[f32]) -> Vec<bool> {
    let r = inp.mid;
    let raw: Vec<bool> = (0..r.w * r.h)
        .into_par_iter()
        .map(|k| {
            let (i, j) = (k % r.w, k / r.w);
            if dist[k] as f64 > MAX_DIST || inp.excluded.on[k] || i == 0 || j == 0 || i + 1 == r.w || j + 1 == r.h {
                return false;
            }
            let c = r.px[k];
            let ls: Vec<f64> = (0..9).map(|n| lum(r.px[(j + n / 3 - 1) * r.w + i + n % 3 - 1])).collect();
            let mean = ls.iter().sum::<f64>() / 9.0;
            let texture = (ls.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / 9.0).sqrt();
            let dark = classify(c) == Px::Dark && texture >= TEXTURE_MIN;
            let wooded = inp.woods.on[k] && lum(c) < 95.0 && c[1] >= c[0] && c[1] > c[2];
            dark || wooded
        })
        .collect();
    (0..r.w * r.h)
        .into_par_iter()
        .map(|k| {
            let (i, j) = ((k % r.w) as isize, (k / r.w) as isize);
            let n = (-1..=1)
                .flat_map(|dj| (-1..=1).map(move |di| (i + di, j + dj)))
                .filter(|&(a, b)| a >= 0 && b >= 0 && (a as usize) < r.w && (b as usize) < r.h)
                .filter(|&(a, b)| raw[b as usize * r.w + a as usize])
                .count();
            raw[k] && n >= 4
        })
        .collect()
}

struct Blob {
    area: f64,
    centroid: [f64; 2],
    fill: f64,
    aspect: f64,
    mean_lum: f64,
}

fn label(r: &Raster, on: &[bool]) -> (Vec<u32>, Vec<Blob>) {
    let mut lab = vec![u32::MAX; on.len()];
    let mut blobs = Vec::new();
    for start in 0..on.len() {
        if !on[start] || lab[start] != u32::MAX {
            continue;
        }
        let id = blobs.len() as u32;
        let (mut stack, mut cells) = (vec![start], Vec::new());
        lab[start] = id;
        while let Some(k) = stack.pop() {
            cells.push(k);
            let (i, j) = ((k % r.w) as isize, (k / r.w) as isize);
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                let (a, b) = (i + di, j + dj);
                if a >= 0 && b >= 0 && (a as usize) < r.w && (b as usize) < r.h {
                    let n = b as usize * r.w + a as usize;
                    if on[n] && lab[n] == u32::MAX {
                        lab[n] = id;
                        stack.push(n);
                    }
                }
            }
        }
        let (cols, rows): (Vec<usize>, Vec<usize>) = cells.iter().map(|k| (k % r.w, k / r.w)).unzip();
        let bw = (cols.iter().max().unwrap_or(&0) - cols.iter().min().unwrap_or(&0) + 1) as f64;
        let bh = (rows.iter().max().unwrap_or(&0) - rows.iter().min().unwrap_or(&0) + 1) as f64;
        let n = cells.len() as f64;
        let c = cells.iter().fold([0.0, 0.0], |a, &k| {
            let p = centre(r, k % r.w, k / r.w);
            [a[0] + p[0] / n, a[1] + p[1] / n]
        });
        blobs.push(Blob {
            area: n * r.mpp * r.mpp,
            centroid: c,
            fill: n / (bw * bh),
            aspect: bw.max(bh) / bw.min(bh),
            mean_lum: cells.iter().map(|&k| lum(r.px[k])).sum::<f64>() / n,
        });
    }
    (lab, blobs)
}

fn isolated(b: &Blob, h: u64, terrain: &Terrain) -> TreeInstance {
    let (r1, r2) = (unit(h), unit(splitmix(h)));
    let eq_r = (b.area / std::f64::consts::PI).sqrt();
    let (kind, crown, height) = if b.area <= 24.0 && b.mean_lum < 55.0 {
        (1, 1.0 + 0.6 * r1, 10.0 + 8.0 * r2)
    } else if b.area >= 50.0 && b.fill >= 0.6 && b.aspect <= 1.5 {
        (2, eq_r.clamp(3.5, 7.0), 11.0 + 6.0 * r2)
    } else {
        (0, eq_r.clamp(2.0, 5.0), (9.0 + 2.2 * eq_r + 4.0 * r2).min(22.0))
    };
    let [x, y] = b.centroid;
    TreeInstance { pos: [x, y, terrain.height(x, y)], height, crown_radius: crown, kind, seed: h as u32 }
}

fn forest(inp: &TreeInputs, lab: &[u32], blobs: &[Blob], dist: &[f32], spacing: f64) -> Vec<TreeInstance> {
    let r = inp.mid;
    let (nx, ny) = ((r.rect.width() / spacing) as usize, (r.rect.height() / spacing) as usize);
    (0..nx * ny)
        .into_par_iter()
        .filter_map(|k| {
            let h = splitmix(k as u64 ^ 0xA5A5_0000_0000);
            let x = r.rect.x0 + ((k % nx) as f64 + unit(h)) * spacing;
            let y = r.rect.y0 + ((k / nx) as f64 + unit(splitmix(h))) * spacing;
            let [c, row] = r.to_pixel([x, y]);
            let p = (row as usize).min(r.h - 1) * r.w + (c as usize).min(r.w - 1);
            let blob = blobs.get(*lab.get(p)? as usize)?;
            if blob.area <= ISOLATED_MAX_M2 {
                return None;
            }
            let d = dist[p] as f64;
            let keep = (1.0 / (1.0 + d / 2000.0)).powi(2);
            let h2 = splitmix(h ^ 0x5151);
            if unit(h2) > keep {
                return None;
            }
            let crown = (2.6 + 2.0 * unit(splitmix(h2))).min(0.5 * spacing * (1.0 + d / 2000.0) + 1.0);
            let height = 12.0 + 10.0 * unit(splitmix(h2 ^ 7));
            Some(TreeInstance { pos: [x, y, inp.terrain.height(x, y)], height, crown_radius: crown, kind: 0, seed: h2 as u32 })
        })
        .collect()
}

pub fn build(inp: &TreeInputs) -> (Vec<TreeInstance>, TreeStats) {
    let dist = distance_to_track(inp.mid, inp.centreline);
    let on = canopy(inp, &dist);
    let (lab, blobs) = label(inp.mid, &on);
    let mut trees: Vec<TreeInstance> = blobs
        .iter()
        .enumerate()
        .filter(|(_, b)| b.area <= ISOLATED_MAX_M2)
        .map(|(i, b)| isolated(b, splitmix(i as u64), inp.terrain))
        .collect();
    let budget = MAX_TREES.saturating_sub(trees.len());
    let mut spacing = BASE_SPACING;
    let mut dense = forest(inp, &lab, &blobs, &dist, spacing);
    while dense.len() > budget {
        spacing *= (dense.len() as f64 / budget as f64).sqrt() * 1.02;
        dense = forest(inp, &lab, &blobs, &dist, spacing);
    }
    trees.extend(dense);
    let canopy_m2 = on.iter().filter(|&&b| b).count() as f64 * inp.mid.mpp * inp.mid.mpp;
    (trees, TreeStats { canopy_m2, blobs: blobs.len() })
}
