//! Gravel / run-off asphalt / green paint polygons from orthophoto classes in the track corridor.

use crate::centerline::right_of;
use crate::geo::Rect;
use crate::pixel::{classify, Px};
use crate::poly::{signed_area, simplify_ring};
use crate::raster::Raster;
use crate::spatial::PointIndex;
use crate::track::Geom;
use common::SurfacePatch;
use rayon::prelude::*;
use std::collections::HashMap;

const CELL: f64 = 1.0;
const CORRIDOR: f64 = 40.0;
const EDGE_BAND: f64 = 6.0;
const MIN_AREA: f64 = 30.0;
const PIT_CLEARANCE: f64 = 10.0;
const KINDS: [(Px, &str); 3] = [(Px::Gravel, "gravel"), (Px::Asphalt, "runoff_asphalt"), (Px::PaintGreen, "paint_green")];

struct Mask {
    nx: usize,
    ny: usize,
    x0: f64,
    y0: f64,
    /// Surface class per cell (index into KINDS), row 0 south.
    class: Vec<Option<usize>>,
    /// Cell lies in the band right next to the asphalt edge.
    edge: Vec<bool>,
}

fn majority(ortho: &Raster, p: [f64; 2]) -> Option<Px> {
    let mut votes: HashMap<Px, u8> = HashMap::new();
    for dy in [-0.35, 0.0, 0.35] {
        for dx in [-0.35, 0.0, 0.35] {
            *votes.entry(classify(ortho.at([p[0] + dx, p[1] + dy])?)).or_default() += 1;
        }
    }
    votes.into_iter().max_by_key(|v| v.1).map(|v| v.0)
}

fn rasterize(g: &Geom, ortho: &Raster, pit: &PointIndex) -> Mask {
    let area = Rect::around(&g.pts).expand(CORRIDOR + 10.0);
    let (nx, ny) = ((area.width() / CELL) as usize, (area.height() / CELL) as usize);
    let track = PointIndex::new(&g.pts);
    let cells: Vec<(Option<usize>, bool)> = (0..nx * ny)
        .into_par_iter()
        .map(|k| {
            let p = [area.x0 + ((k % nx) as f64 + 0.5) * CELL, area.y0 + ((k / nx) as f64 + 0.5) * CELL];
            let Some((i, _)) = track.nearest(p, CORRIDOR + 10.0) else { return (None, false) };
            let r = right_of(g.tan[i]);
            let lateral = (p[0] - g.pts[i][0]) * r[0] + (p[1] - g.pts[i][1]) * r[1];
            let beyond = lateral.abs() - g.half(i, if lateral >= 0.0 { 1 } else { -1 });
            if beyond < 0.3 || beyond > CORRIDOR || pit.nearest(p, PIT_CLEARANCE).is_some() {
                return (None, false);
            }
            let class = majority(ortho, p).and_then(|px| KINDS.iter().position(|k| k.0 == px));
            (class, beyond <= EDGE_BAND)
        })
        .collect();
    Mask { nx, ny, x0: area.x0, y0: area.y0, class: cells.iter().map(|c| c.0).collect(), edge: cells.iter().map(|c| c.1).collect() }
}

/// 5x5 majority smoothing of one class.
fn smooth(m: &Mask, kind: usize) -> Vec<bool> {
    (0..m.nx * m.ny)
        .into_par_iter()
        .map(|k| {
            let (i, j) = ((k % m.nx) as isize, (k / m.nx) as isize);
            let mut n = 0;
            for dj in -2..=2 {
                for di in -2..=2 {
                    let (a, b) = (i + di, j + dj);
                    if a >= 0 && b >= 0 && (a as usize) < m.nx && (b as usize) < m.ny {
                        n += usize::from(m.class[b as usize * m.nx + a as usize] == Some(kind));
                    }
                }
            }
            n >= 13
        })
        .collect()
}

fn components(m: &Mask, on: &[bool]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; on.len()];
    let mut out = Vec::new();
    for start in 0..on.len() {
        if !on[start] || seen[start] {
            continue;
        }
        let (mut stack, mut comp) = (vec![start], Vec::new());
        seen[start] = true;
        while let Some(k) = stack.pop() {
            comp.push(k);
            let (i, j) = (k % m.nx, k / m.nx);
            let nbrs = [(i > 0).then(|| k - 1), (i + 1 < m.nx).then(|| k + 1), (j > 0).then(|| k - m.nx), (j + 1 < m.ny).then(|| k + m.nx)];
            for n in nbrs.into_iter().flatten() {
                if on[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        out.push(comp);
    }
    out
}

/// Outer boundary of a 4-connected cell set, counter-clockwise, in cell-corner coordinates.
fn outline(m: &Mask, comp: &[usize]) -> Vec<[f64; 2]> {
    let inside: std::collections::HashSet<usize> = comp.iter().copied().collect();
    let has = |i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < m.nx && inside.contains(&(j as usize * m.nx + i as usize));
    let mut next: HashMap<(isize, isize), Vec<(isize, isize)>> = HashMap::new();
    for &k in comp {
        let (i, j) = ((k % m.nx) as isize, (k / m.nx) as isize);
        let mut edge = |a: (isize, isize), b: (isize, isize)| next.entry(a).or_default().push(b);
        if !has(i, j - 1) { edge((i, j), (i + 1, j)); }
        if !has(i + 1, j) { edge((i + 1, j), (i + 1, j + 1)); }
        if !has(i, j + 1) { edge((i + 1, j + 1), (i, j + 1)); }
        if !has(i - 1, j) { edge((i, j + 1), (i, j)); }
    }
    let mut best: Vec<[f64; 2]> = Vec::new();
    while let Some(&start) = next.iter().find(|(_, v)| !v.is_empty()).map(|(k, _)| k) {
        let mut ring = Vec::new();
        let mut v = start;
        while let Some(w) = next.get_mut(&v).and_then(Vec::pop) {
            ring.push([m.x0 + v.0 as f64 * CELL, m.y0 + v.1 as f64 * CELL]);
            v = w;
        }
        if signed_area(&ring) > signed_area(&best) {
            best = ring;
        }
    }
    best
}

pub fn build(g: &Geom, ortho: &Raster, pit_pts: &[[f64; 2]]) -> Vec<SurfacePatch> {
    let m = rasterize(g, ortho, &PointIndex::new(pit_pts));
    let mut out = Vec::new();
    for (kind, (_, name)) in KINDS.iter().enumerate() {
        let on = smooth(&m, kind);
        for comp in components(&m, &on) {
            let touches_edge = comp.iter().any(|&k| m.edge[k]);
            if !touches_edge || comp.len() as f64 * CELL * CELL < MIN_AREA {
                continue;
            }
            let polygon = simplify_ring(&outline(&m, &comp), 0.7);
            if polygon.len() >= 3 && signed_area(&polygon) >= MIN_AREA {
                out.push(SurfacePatch { polygon, kind: name.to_string() });
            }
        }
    }
    out
}
