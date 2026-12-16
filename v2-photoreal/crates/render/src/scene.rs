use bytemuck::{Pod, Zeroable};
use common::{Barrier, Building, SceneIndex, Terrain, TrackAsset};
use glam::{DVec2, Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Default)]
pub struct CpuMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl CpuMesh {
    fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        self.vertices.push(Vertex { pos: p.into(), normal: n.into(), uv: uv.into() });
        self.vertices.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }
}

pub struct World {
    pub track: TrackAsset,
    pub scene: SceneIndex,
    pub terrain: Terrain,
    pub near_rect: [f64; 4],
}

impl World {
    pub fn load() -> World {
        let dir = common::assets_dir();
        let scene: SceneIndex = serde_json::from_slice(&std::fs::read(dir.join("scene.json")).expect("scene.json")).expect("scene parse");
        let track: TrackAsset =
            serde_json::from_slice(&std::fs::read(dir.join(&scene.track_file)).expect("track.json")).expect("track parse");
        let terrain = Terrain::load(&dir).expect("terrain");
        let near = scene
            .ortho
            .iter()
            .min_by(|a, b| a.metres_per_pixel.partial_cmp(&b.metres_per_pixel).unwrap())
            .expect("ortho");
        let near_rect = [near.x0, near.y0, near.x1, near.y1];
        World { track, scene, terrain, near_rect }
    }

    pub fn terrain_rect(&self) -> [f64; 4] {
        let m = &self.terrain.meta;
        [m.x0, m.y0, m.x0 + (m.nx - 1) as f64 * m.cell, m.y0 + (m.ny - 1) as f64 * m.cell]
    }

    pub fn far_ortho_rect(&self) -> [f64; 4] {
        let o = self
            .scene
            .ortho
            .iter()
            .max_by(|a, b| a.metres_per_pixel.partial_cmp(&b.metres_per_pixel).unwrap())
            .expect("ortho");
        [o.x0, o.y0, o.x1, o.y1]
    }

    pub fn track_index(&self, s: f64) -> usize {
        let n = self.track.points.len();
        let sl = s.rem_euclid(self.track.length);
        let i = self.track.points.partition_point(|p| p.s < sl);
        i.min(n - 1)
    }

    pub fn frame_at(&self, i: usize) -> (DVec2, DVec2) {
        let n = self.track.points.len();
        let a = self.track.points[(i + n - 1) % n].pos;
        let b = self.track.points[(i + 1) % n].pos;
        let t = DVec2::new(b[0] - a[0], b[1] - a[1]).normalize();
        let right = DVec2::new(t.y, -t.x);
        (t, right)
    }
}

fn terrain_normal(t: &Terrain, x: f64, y: f64, e: f64) -> Vec3 {
    let dx = t.height(x + e, y) - t.height(x - e, y);
    let dy = t.height(x, y + e) - t.height(x, y - e);
    Vec3::new((-dx / (2.0 * e)) as f32, (-dy / (2.0 * e)) as f32, 1.0).normalize()
}

/// Per-vertex ceiling for the terrain under the track corridor, so the DEM can never poke
/// through the asphalt ribbon or kerbs.
pub struct Carve {
    rect: [f64; 4],
    step: f64,
    nx: usize,
    ceiling: Vec<f32>,
}

impl Carve {
    pub fn new(w: &World, rect: [f64; 4], step: f64) -> Carve {
        let nx = ((rect[2] - rect[0]) / step).floor() as usize + 1;
        let ny = ((rect[3] - rect[1]) / step).floor() as usize + 1;
        let mut ceiling = vec![f32::INFINITY; nx * ny];
        for (i, p) in w.track.points.iter().enumerate() {
            let (t, right) = w.frame_at(i);
            let z = p.pos[2] as f32 - 0.15;
            let mut off = -(p.half_left + 2.5);
            while off <= p.half_right + 2.5 {
                for along in [-0.6, 0.0, 0.6] {
                    let x = p.pos[0] + right.x * off + t.x * along;
                    let y = p.pos[1] + right.y * off + t.y * along;
                    let gx = ((x - rect[0]) / step).round();
                    let gy = ((y - rect[1]) / step).round();
                    if gx >= 0.0 && gy >= 0.0 && (gx as usize) < nx && (gy as usize) < ny {
                        let c = &mut ceiling[gy as usize * nx + gx as usize];
                        *c = c.min(z);
                    }
                }
                off += step * 0.5;
            }
        }
        Carve { rect, step, nx, ceiling }
    }

    fn limit(&self, x: f64, y: f64, z: f64) -> f64 {
        let gx = ((x - self.rect[0]) / self.step).round() as usize;
        let gy = ((y - self.rect[1]) / self.step).round() as usize;
        z.min(self.ceiling.get(gy * self.nx + gx).copied().unwrap_or(f32::INFINITY) as f64)
    }
}

/// Regular grid over `rect` with `step`; cells whose centre lies inside `hole` are skipped.
/// A skirt hangs from the grid border so LOD seams never show sky.
pub fn terrain_grid(t: &Terrain, rect: [f64; 4], step: f64, hole: Option<[f64; 4]>, carve: Option<&Carve>) -> CpuMesh {
    let nx = ((rect[2] - rect[0]) / step).floor() as usize + 1;
    let ny = ((rect[3] - rect[1]) / step).floor() as usize + 1;
    let mut m = CpuMesh::default();
    m.vertices.reserve(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let x = rect[0] + i as f64 * step;
            let y = rect[1] + j as f64 * step;
            let z = carve.map_or(t.height(x, y), |c| c.limit(x, y, t.height(x, y)));
            m.push(
                Vec3::new(x as f32, y as f32, z as f32),
                terrain_normal(t, x, y, step.max(4.0)),
                Vec2::new(x as f32, y as f32),
            );
        }
    }
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if let Some(h) = hole {
                let cx = rect[0] + (i as f64 + 0.5) * step;
                let cy = rect[1] + (j as f64 + 0.5) * step;
                if cx > h[0] + step && cx < h[2] - step && cy > h[1] + step && cy < h[3] - step {
                    continue;
                }
            }
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let c = a + nx as u32 + 1;
            let d = a + nx as u32;
            m.quad(a, b, c, d);
        }
    }
    let border: Vec<u32> = (0..nx)
        .map(|i| i as u32)
        .chain((1..ny).map(|j| (j * nx + nx - 1) as u32))
        .chain((0..nx - 1).rev().map(|i| ((ny - 1) * nx + i) as u32))
        .chain((1..ny - 1).rev().map(|j| (j * nx) as u32))
        .collect();
    let skirt: Vec<u32> = border
        .iter()
        .map(|&v| {
            let mut vv = m.vertices[v as usize];
            vv.pos[2] -= 6.0;
            m.vertices.push(vv);
            m.vertices.len() as u32 - 1
        })
        .collect();
    for k in 0..border.len() {
        let k2 = (k + 1) % border.len();
        m.quad(border[k], skirt[k], skirt[k2], border[k2]);
        m.quad(border[k2], skirt[k2], skirt[k], border[k]);
    }
    m
}

/// Asphalt ribbon with a 2% drainage crown. uv = (s metres, lateral metres, + right).
pub fn track_ribbon(w: &World) -> CpuMesh {
    let pts = &w.track.points;
    let n = pts.len();
    let lanes = [-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0];
    let mut m = CpuMesh::default();
    for i in 0..=n {
        let p = &pts[i % n];
        let (_, right) = w.frame_at(i % n);
        let s = if i == n { w.track.length } else { p.s };
        for &l in &lanes {
            let off = if l < 0.0 { l * p.half_left } else { l * p.half_right };
            let crown = -0.02 * off.abs() * 0.5;
            let x = p.pos[0] + right.x * off;
            let y = p.pos[1] + right.y * off;
            m.push(
                Vec3::new(x as f32, y as f32, (p.pos[2] + 0.03 + crown) as f32),
                Vec3::Z,
                Vec2::new(s as f32, off as f32),
            );
        }
    }
    let k = lanes.len() as u32;
    for i in 0..n as u32 {
        for l in 0..k - 1 {
            let a = i * k + l;
            let b = a + 1;
            let c = a + k + 1;
            let d = a + k;
            m.quad(a, b, c, d);
        }
    }
    recompute_normals(&mut m);
    m
}

/// Raised red/white kerbs. uv = (s metres, 0 at asphalt edge .. 1 at outer edge).
pub fn kerbs(w: &World) -> CpuMesh {
    let mut m = CpuMesh::default();
    let len = w.track.length;
    for k in &w.track.kerbs {
        let mut s = k.s_start;
        let end = if k.s_end < k.s_start { k.s_end + len } else { k.s_end };
        let mut first = true;
        let profile = [(0.0, 0.0), (0.15, 0.025), (0.85, 0.035), (1.0, 0.0)];
        while s <= end {
            let i = w.track_index(s);
            let p = &w.track.points[i];
            let (_, right) = w.frame_at(i);
            let side = k.side as f64;
            let edge = if k.side > 0 { p.half_right } else { p.half_left };
            let ramp = ((s - k.s_start) / 3.0).min((end - s) / 3.0).clamp(0.0, 1.0);
            let base = m.vertices.len() as u32;
            for &(f, hgt) in &profile {
                let off = side * (edge - 0.05 + f * k.width);
                let x = p.pos[0] + right.x * off;
                let y = p.pos[1] + right.y * off;
                let crown = -0.01 * off.abs();
                m.push(
                    Vec3::new(x as f32, y as f32, (p.pos[2] + 0.03 + crown + hgt * ramp) as f32),
                    Vec3::Z,
                    Vec2::new(s as f32, f as f32),
                );
            }
            if !first {
                let pc = profile.len() as u32;
                for l in 0..pc - 1 {
                    let a = base - pc + l;
                    let (b, c, d) = (a + 1, base + l + 1, base + l);
                    if k.side > 0 {
                        m.quad(a, b, c, d);
                    } else {
                        m.quad(a, d, c, b);
                    }
                }
            }
            first = false;
            s += 0.5;
        }
    }
    recompute_normals(&mut m);
    m
}

pub fn recompute_normals(m: &mut CpuMesh) {
    let mut acc = vec![Vec3::ZERO; m.vertices.len()];
    for t in m.indices.chunks_exact(3) {
        let p = |i: u32| Vec3::from(m.vertices[i as usize].pos);
        let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
        for &i in t {
            acc[i as usize] += n;
        }
    }
    for (v, n) in m.vertices.iter_mut().zip(acc) {
        v.normal = n.normalize_or(Vec3::Z).into();
    }
}

fn triangulate(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    let area: f32 = (0..poly.len()).map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()])).sum();
    if area < 0.0 {
        idx.reverse();
    }
    let mut tris = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = idx.len();
        let mut clipped = false;
        for i in 0..n {
            let (a, b, c) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (pa, pb, pc) = (poly[a], poly[b], poly[c]);
            if (pb - pa).perp_dot(pc - pb) <= 0.0 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == a || j == b || j == c {
                    return false;
                }
                let p = poly[j];
                (pb - pa).perp_dot(p - pa) > 0.0 && (pc - pb).perp_dot(p - pb) > 0.0 && (pa - pc).perp_dot(p - pc) > 0.0
            });
            if inside {
                continue;
            }
            tris.push([a, b, c]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

fn wall_strip(m: &mut CpuMesh, a: Vec3, b: Vec3, h0: f32, h1: f32, u0: f32) -> f32 {
    let d = (b - a).truncate();
    let len = d.length();
    let n = Vec3::new(d.y, -d.x, 0.0).normalize_or(Vec3::X);
    let i0 = m.push(a + Vec3::Z * h0, n, Vec2::new(u0, h0));
    let i1 = m.push(b + Vec3::Z * h0, n, Vec2::new(u0 + len, h0));
    let i2 = m.push(b + Vec3::Z * h1, n, Vec2::new(u0 + len, h1));
    let i3 = m.push(a + Vec3::Z * h1, n, Vec2::new(u0, h1));
    m.quad(i0, i1, i2, i3);
    u0 + len
}

pub struct BuildingMeshes {
    pub walls: CpuMesh,
    pub roofs: CpuMesh,
    pub stands: CpuMesh,
    pub stand_structure: CpuMesh,
}

pub fn buildings(w: &World) -> BuildingMeshes {
    let mut out = BuildingMeshes { walls: CpuMesh::default(), roofs: CpuMesh::default(), stands: CpuMesh::default(), stand_structure: CpuMesh::default() };
    for b in &w.scene.buildings {
        if b.footprint.len() < 3 {
            continue;
        }
        if b.kind == "grandstand" {
            grandstand(w, b, &mut out);
            continue;
        }
        let poly: Vec<Vec2> = b.footprint.iter().map(|p| Vec2::new(p[0] as f32, p[1] as f32)).collect();
        let base = b.base_z as f32 - 0.5;
        let top = b.base_z as f32 + b.height as f32;
        let mut u = 0.0;
        for i in 0..poly.len() {
            let a = poly[i].extend(base);
            let c = poly[(i + 1) % poly.len()].extend(base);
            u = wall_strip(&mut out.walls, a, c, 0.0, top - base, u);
        }
        let start = out.roofs.vertices.len() as u32;
        for p in &poly {
            out.roofs.push(p.extend(top), Vec3::Z, *p);
        }
        for t in triangulate(&poly) {
            out.roofs.indices.extend_from_slice(&[start + t[0] as u32, start + t[1] as u32, start + t[2] as u32]);
        }
    }
    out
}

/// Grandstand: seating deck raked up away from the track, with a cantilever roof.
fn grandstand(w: &World, b: &Building, out: &mut BuildingMeshes) {
    let poly: Vec<DVec2> = b.footprint.iter().map(|p| DVec2::new(p[0], p[1])).collect();
    let c = poly.iter().copied().sum::<DVec2>() / poly.len() as f64;
    let nearest = w
        .track
        .points
        .iter()
        .min_by(|a, b2| {
            let da = DVec2::new(a.pos[0], a.pos[1]).distance_squared(c);
            let db = DVec2::new(b2.pos[0], b2.pos[1]).distance_squared(c);
            da.partial_cmp(&db).unwrap()
        })
        .unwrap();
    let toward = (DVec2::new(nearest.pos[0], nearest.pos[1]) - c).normalize();
    let proj: Vec<f64> = poly.iter().map(|p| (*p - c).dot(-toward)).collect();
    let (dmin, dmax) = proj.iter().fold((f64::MAX, f64::MIN), |(a, b2), &v| (a.min(v), b2.max(v)));
    let depth = (dmax - dmin).max(1.0);
    let base = b.base_z as f32;
    let front_h = 1.5f32;
    let back_h = (b.height as f32 - 3.0).max(4.0);
    let rake = |p: DVec2| -> f32 {
        let t = (((p - c).dot(-toward) - dmin) / depth) as f32;
        front_h + (back_h - front_h) * t
    };
    let p2: Vec<Vec2> = poly.iter().map(|p| Vec2::new(p.x as f32, p.y as f32)).collect();
    let start = out.stands.vertices.len() as u32;
    for p in &poly {
        let h = rake(*p);
        let along = (*p - c).perp_dot(toward) as f32;
        out.stands.push(Vec3::new(p.x as f32, p.y as f32, base + h), Vec3::Z, Vec2::new(along, h));
    }
    for t in triangulate(&p2) {
        out.stands.indices.extend_from_slice(&[start + t[0] as u32, start + t[1] as u32, start + t[2] as u32]);
    }
    let mut u = 0.0;
    for i in 0..poly.len() {
        let (a, c2) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ha, hc) = (rake(a), rake(c2));
        let d = (c2 - a).as_vec2();
        let len = d.length();
        let n = Vec3::new(d.y, -d.x, 0.0).normalize_or(Vec3::X);
        let m = &mut out.stand_structure;
        let i0 = m.push(Vec3::new(a.x as f32, a.y as f32, base - 0.5), n, Vec2::new(u, 0.0));
        let i1 = m.push(Vec3::new(c2.x as f32, c2.y as f32, base - 0.5), n, Vec2::new(u + len, 0.0));
        let i2 = m.push(Vec3::new(c2.x as f32, c2.y as f32, base + hc), n, Vec2::new(u + len, hc));
        let i3 = m.push(Vec3::new(a.x as f32, a.y as f32, base + ha), n, Vec2::new(u, ha));
        m.quad(i0, i1, i2, i3);
        u += len;
    }
    let roof_z = base + back_h + 4.5;
    let start = out.roofs.vertices.len() as u32;
    for p in &poly {
        let shifted = *p + toward * 2.0;
        let t = (((*p - c).dot(-toward) - dmin) / depth) as f32;
        out.roofs.push(Vec3::new(shifted.x as f32, shifted.y as f32, roof_z - 1.2 * (1.0 - t)), Vec3::Z, Vec2::new(0.0, 0.0));
    }
    for t in triangulate(&p2) {
        out.roofs.indices.extend_from_slice(&[start + t[0] as u32, start + t[1] as u32, start + t[2] as u32]);
    }
    recompute_normals(&mut out.stands);
}

pub fn barriers(w: &World, kind: &str) -> CpuMesh {
    let mut m = CpuMesh::default();
    let list: Vec<&Barrier> = w.scene.barriers.iter().filter(|b| b.kind == kind).collect();
    for b in list {
        let pts: Vec<Vec3> = b.points.iter().map(|p| Vec3::new(p[0] as f32, p[1] as f32, w.terrain.height(p[0], p[1]) as f32)).collect();
        let h = b.height as f32;
        let thick = match kind {
            "air_fence" => 0.9,
            "tyre_wall" => 0.75,
            "concrete_wall" | "pit_wall" => 0.35,
            _ => 0.08,
        };
        let mut u = 0.0;
        for i in 0..pts.len().saturating_sub(1) {
            let (a, c) = (pts[i], pts[i + 1]);
            let d = (c - a).truncate();
            if d.length() < 0.05 {
                continue;
            }
            let n = Vec2::new(d.y, -d.x).normalize() * (thick * 0.5);
            let off = n.extend(0.0);
            let u1 = wall_strip(&mut m, a - off, c - off, -0.3, h, u);
            wall_strip(&mut m, c + off, a + off, -0.3, h, u);
            let top = m.vertices.len() as u32;
            m.push(a - off + Vec3::Z * h, Vec3::Z, Vec2::new(u, h));
            m.push(c - off + Vec3::Z * h, Vec3::Z, Vec2::new(u1, h));
            m.push(c + off + Vec3::Z * h, Vec3::Z, Vec2::new(u1, h + thick));
            m.push(a + off + Vec3::Z * h, Vec3::Z, Vec2::new(u, h + thick));
            m.quad(top, top + 1, top + 2, top + 3);
            u = u1;
        }
    }
    m
}
