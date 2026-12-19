//! Procedural 3D mesh builder with submeshes, smooth/flat normals, lofts, tubes, and symmetry.

use crate::math::{spline_eval, v3, Vec3};
use common::{Material, Mesh, SubMesh};
use std::f32::consts::TAU;

pub struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    submeshes: Vec<SubMesh>,
    open_submesh: Option<(u32, Material)>,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
            submeshes: Vec::new(),
            open_submesh: None,
        }
    }

    pub fn with_capacity(verts: usize, indices: usize) -> Self {
        Self {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            indices: Vec::with_capacity(indices),
            submeshes: Vec::with_capacity(16),
            open_submesh: None,
        }
    }

    /// Start or continue a submesh with `material`. If the currently open submesh has
    /// the exact same material name & kind (and neither has a unique texture mismatch),
    /// we keep appending to avoid fragmentation; otherwise close and open a new submesh.
    pub fn begin_material(&mut self, material: Material) {
        if let Some((first, ref cur)) = self.open_submesh {
            if cur.name == material.name && cur.kind == material.kind && cur.base_color == material.base_color {
                return;
            }
            let count = self.indices.len() as u32 - first;
            if count > 0 {
                self.submeshes.push(SubMesh {
                    first_index: first,
                    index_count: count,
                    material: cur.clone(),
                });
            }
        }
        self.open_submesh = Some((self.indices.len() as u32, material));
    }

    /// Force a brand-new submesh even if the material name matches.
    pub fn begin_new_submesh(&mut self, material: Material) {
        self.flush_open();
        self.open_submesh = Some((self.indices.len() as u32, material));
    }

    fn flush_open(&mut self) {
        if let Some((first, mat)) = self.open_submesh.take() {
            let count = self.indices.len() as u32 - first;
            if count > 0 {
                self.submeshes.push(SubMesh {
                    first_index: first,
                    index_count: count,
                    material: mat,
                });
            }
        }
    }

    pub fn finish(mut self) -> Mesh {
        self.flush_open();
        Mesh {
            positions: self.positions,
            normals: self.normals,
            uvs: self.uvs,
            indices: self.indices,
            submeshes: self.submeshes,
        }
    }

    #[inline]
    pub fn push_vertex(&mut self, pos: Vec3, normal: Vec3, uv: [f32; 2]) -> u32 {
        let idx = self.positions.len() as u32;
        let n = normal.normalize();
        self.positions.push(pos.to_array());
        self.normals.push(n.to_array());
        self.uvs.push(uv);
        idx
    }

    #[inline]
    pub fn push_tri(&mut self, i0: u32, i1: u32, i2: u32) {
        if i0 == i1 || i1 == i2 || i2 == i0 {
            return;
        }
        self.indices.push(i0);
        self.indices.push(i1);
        self.indices.push(i2);
    }

    /// Push a counter-clockwise quad `(i0, i1, i2, i3)`.
    #[inline]
    pub fn push_quad_indices(&mut self, i0: u32, i1: u32, i2: u32, i3: u32) {
        self.push_tri(i0, i1, i2);
        self.push_tri(i0, i2, i3);
    }

    /// Flat-shaded quad `(p0, p1, p2, p3)` CCW when viewed from outside.
    pub fn add_flat_quad(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, uvs: [[f32; 2]; 4]) {
        let n = ((p1 - p0).cross(p2 - p0) + (p2 - p0).cross(p3 - p0)).normalize();
        let i0 = self.push_vertex(p0, n, uvs[0]);
        let i1 = self.push_vertex(p1, n, uvs[1]);
        let i2 = self.push_vertex(p2, n, uvs[2]);
        let i3 = self.push_vertex(p3, n, uvs[3]);
        self.push_quad_indices(i0, i1, i2, i3);
    }

    pub fn add_quad_uv(&mut self, pts: [Vec3; 4]) {
        self.add_flat_quad(pts[0], pts[1], pts[2], pts[3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    }

    /// Add a double-sided quad (two opposing quads with slight thickness `half_thick`, or zero).
    pub fn add_sheet_quad(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, uvs: [[f32; 2]; 4]) {
        self.add_flat_quad(p0, p1, p2, p3, uvs);
        self.add_flat_quad(p0, p3, p2, p1, [uvs[0], uvs[3], uvs[2], uvs[1]]);
    }

    /// Build a smooth surface from an `rows x cols` grid of 3D positions.
    /// Winding rule: `(r, c) -> (r+1, c) -> (r+1, c+1) -> (r, c+1)` is CCW, meaning the
    /// outward normal is `(P[r+1, c] - P[r, c]) x (P[r, c+1] - P[r, c])`.
    /// If `flip` is true, winding and normals are inverted.
    /// If `closed_cols` is true, column `cols-1` wraps seamlessly to column `0` for normals and triangles.
    pub fn add_smooth_grid(
        &mut self,
        grid: &[Vec<Vec3>],
        uv_scale: [f32; 2],
        closed_cols: bool,
        flip: bool,
    ) {
        let rows = grid.len();
        if rows < 2 {
            return;
        }
        let cols = grid[0].len();
        if cols < 2 {
            return;
        }

        let mut normals = vec![vec![Vec3::ZERO; cols]; rows];
        let max_c = if closed_cols { cols } else { cols - 1 };

        for r in 0..(rows - 1) {
            for c in 0..max_c {
                let c1 = (c + 1) % cols;
                let p00 = grid[r][c];
                let p10 = grid[r + 1][c];
                let p11 = grid[r + 1][c1];
                let p01 = grid[r][c1];

                let mut fn1 = (p10 - p00).cross(p11 - p00);
                let mut fn2 = (p11 - p00).cross(p01 - p00);
                if flip {
                    fn1 = -fn1;
                    fn2 = -fn2;
                }
                normals[r][c] += fn1 + fn2;
                normals[r + 1][c] += fn1;
                normals[r + 1][c1] += fn1 + fn2;
                normals[r][c1] += fn2;
            }
        }

        let cols_out = if closed_cols { cols + 1 } else { cols };
        let base = self.positions.len() as u32;

        for (r, row) in grid.iter().enumerate() {
            let v = (r as f32 / (rows - 1) as f32) * uv_scale[1];
            for c_out in 0..cols_out {
                let c = c_out % cols;
                let u = (c_out as f32 / (cols_out - 1) as f32) * uv_scale[0];
                let n = normals[r][c].normalize();
                self.push_vertex(row[c], n, [u, v]);
            }
        }

        let stride = cols_out as u32;
        for r in 0..(rows as u32 - 1) {
            for c in 0..(cols_out as u32 - 1) {
                let i00 = base + r * stride + c;
                let i10 = base + (r + 1) * stride + c;
                let i11 = base + (r + 1) * stride + (c + 1);
                let i01 = base + r * stride + (c + 1);
                if !flip {
                    self.push_quad_indices(i00, i10, i11, i01);
                } else {
                    self.push_quad_indices(i00, i01, i11, i10);
                }
            }
        }
    }

    /// Add a thickened shell from an `rows x cols` grid: emits outer surface, inner surface
    /// offset by `-thickness * normal`, and stitched boundary rim quads so there are zero holes!
    pub fn add_thick_grid(
        &mut self,
        grid: &[Vec<Vec3>],
        thickness: f32,
        uv_scale: [f32; 2],
        flip_outer: bool,
    ) {
        let rows = grid.len();
        if rows < 2 {
            return;
        }
        let cols = grid[0].len();
        if cols < 2 {
            return;
        }

        let mut normals = vec![vec![Vec3::ZERO; cols]; rows];
        for r in 0..(rows - 1) {
            for c in 0..(cols - 1) {
                let p00 = grid[r][c];
                let p10 = grid[r + 1][c];
                let p11 = grid[r + 1][c + 1];
                let p01 = grid[r][c + 1];
                let mut n = (p10 - p00).cross(p11 - p00) + (p11 - p00).cross(p01 - p00);
                if flip_outer {
                    n = -n;
                }
                normals[r][c] += n;
                normals[r + 1][c] += n;
                normals[r + 1][c + 1] += n;
                normals[r][c + 1] += n;
            }
        }

        let mut inner = vec![vec![Vec3::ZERO; cols]; rows];
        for r in 0..rows {
            for c in 0..cols {
                let n = normals[r][c].normalize();
                inner[r][c] = grid[r][c] - n * thickness;
            }
        }

        self.add_smooth_grid(grid, uv_scale, false, flip_outer);
        self.add_smooth_grid(&inner, uv_scale, false, !flip_outer);

        // Stitch 4 perimeter edges so the shell is completely watertight
        // Top row (r = 0): outer goes c -> c+1
        for c in 0..(cols - 1) {
            let (o0, o1) = (grid[0][c], grid[0][c + 1]);
            let (i0, i1) = (inner[0][c], inner[0][c + 1]);
            if !flip_outer {
                self.add_quad_uv([o0, o1, i1, i0]);
            } else {
                self.add_quad_uv([o1, o0, i0, i1]);
            }
        }
        // Bottom row (r = rows - 1)
        let rl = rows - 1;
        for c in 0..(cols - 1) {
            let (o0, o1) = (grid[rl][c], grid[rl][c + 1]);
            let (i0, i1) = (inner[rl][c], inner[rl][c + 1]);
            if !flip_outer {
                self.add_quad_uv([o1, o0, i0, i1]);
            } else {
                self.add_quad_uv([o0, o1, i1, i0]);
            }
        }
        // Left col (c = 0)
        for r in 0..(rows - 1) {
            let (o0, o1) = (grid[r][0], grid[r + 1][0]);
            let (i0, i1) = (inner[r][0], inner[r + 1][0]);
            if !flip_outer {
                self.add_quad_uv([o1, o0, i0, i1]);
            } else {
                self.add_quad_uv([o0, o1, i1, i0]);
            }
        }
        // Right col (c = cols - 1)
        let cl = cols - 1;
        for r in 0..(rows - 1) {
            let (o0, o1) = (grid[r][cl], grid[r + 1][cl]);
            let (i0, i1) = (inner[r][cl], inner[r + 1][cl]);
            if !flip_outer {
                self.add_quad_uv([o0, o1, i1, i0]);
            } else {
                self.add_quad_uv([o1, o0, i0, i1]);
            }
        }
    }

    /// Axis-aligned or oriented box given center `c` and local axes `ax, ay, az` (half-extents baked into lengths).
    /// Requires `(ax x ay) . az > 0` for outward CCW faces.
    pub fn add_oriented_box(&mut self, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3) {
        let mut ax = ax;
        if ax.cross(ay).dot(az) < 0.0 {
            ax = -ax;
        }
        let p000 = c - ax - ay - az;
        let p100 = c + ax - ay - az;
        let p110 = c + ax + ay - az;
        let p010 = c - ax + ay - az;
        let p001 = c - ax - ay + az;
        let p101 = c + ax - ay + az;
        let p111 = c + ax + ay + az;
        let p011 = c - ax + ay + az;

        // +X, -X, +Y, -Y, +Z, -Z
        self.add_quad_uv([p100, p110, p111, p101]);
        self.add_quad_uv([p010, p000, p001, p011]);
        self.add_quad_uv([p110, p010, p011, p111]);
        self.add_quad_uv([p000, p100, p101, p001]);
        self.add_quad_uv([p001, p101, p111, p011]);
        self.add_quad_uv([p010, p110, p100, p000]);
    }

    pub fn add_box(&mut self, min: Vec3, max: Vec3) {
        let c = (min + max) * 0.5;
        let h = (max - min) * 0.5;
        self.add_oriented_box(c, v3(h.x, 0.0, 0.0), v3(0.0, h.y, 0.0), v3(0.0, 0.0, h.z));
    }

    /// Chamfered/beveled box with smooth-ish machined edges (`bevel` radius).
    pub fn add_chamfer_box(&mut self, center: Vec3, half: Vec3, bevel: f32) {
        let b = bevel.min(half.x * 0.45).min(half.y * 0.45).min(half.z * 0.45);
        if b <= 1e-5 {
            self.add_box(center - half, center + half);
            return;
        }
        // Build via 4-ring loft along Z with rounded XY rectangle cross-sections
        let z_vals = [-half.z, -half.z + b, half.z - b, half.z];
        let shrink = [b, 0.0, 0.0, b];
        let corner_segs = 3_usize;
        let mut rings = Vec::with_capacity(4);

        for (ri, &zv) in z_vals.iter().enumerate() {
            let sx = (half.x - b - shrink[ri] * 0.65).max(1e-4);
            let sy = (half.y - b - shrink[ri] * 0.65).max(1e-4);
            let cr = (b - shrink[ri] * 0.65).max(1e-4);
            let corners = [
                (sx, sy, 0.0_f32),
                (-sx, sy, std::f32::consts::FRAC_PI_2),
                (-sx, -sy, std::f32::consts::PI),
                (sx, -sy, 1.5 * std::f32::consts::PI),
            ];
            let mut ring = Vec::with_capacity(4 * (corner_segs + 1));
            for &(cx, cy, a0) in &corners {
                for s in 0..=corner_segs {
                    let a = a0 + (s as f32 / corner_segs as f32) * std::f32::consts::FRAC_PI_2;
                    ring.push(center + v3(cx + cr * a.cos(), cy + cr * a.sin(), zv));
                }
            }
            rings.push(ring);
        }

        // Outer wall: r goes bottom (-z) to top (+z), ring goes CCW around +Z:
        // (P[r+1, c] - P[r, c]) = +Z; (P[r, c+1] - P[r, c]) = tangent (+CCW);
        // (+Z) x (+CCW) = inward (-radial), so flip = true gives outward normal!
        self.add_smooth_grid(&rings, [2.0, 1.0], true, true);
        self.cap_ring(&rings[0], center + v3(0.0, 0.0, -half.z), v3(0.0, 0.0, -1.0), true);
        self.cap_ring(&rings[3], center + v3(0.0, 0.0, half.z), v3(0.0, 0.0, 1.0), false);
    }

    /// Cap a closed polygon ring around `center` with flat normal `normal`.
    /// `reverse`: true if the ring vertices are ordered CW when seen from `+normal`.
    pub fn cap_ring(&mut self, ring: &[Vec3], center: Vec3, normal: Vec3, reverse: bool) {
        let n = ring.len();
        if n < 3 {
            return;
        }
        let c_idx = self.push_vertex(center, normal, [0.5, 0.5]);
        let (u_ax, v_ax) = normal.any_orthonormal_pair();
        let max_r = ring
            .iter()
            .map(|p| (*p - center).length())
            .fold(1e-4_f32, f32::max);

        let base = self.positions.len() as u32;
        for &p in ring {
            let d = p - center;
            let u = 0.5 + 0.5 * d.dot(u_ax) / max_r;
            let v = 0.5 + 0.5 * d.dot(v_ax) / max_r;
            self.push_vertex(p, normal, [u, v]);
        }
        for i in 0..n as u32 {
            let i1 = (i + 1) % n as u32;
            if !reverse {
                self.push_tri(c_idx, base + i, base + i1);
            } else {
                self.push_tri(c_idx, base + i1, base + i);
            }
        }
    }

    /// Cylinder or frustum from `p0` (radius `r0`) to `p1` (radius `r1`) with `segs` radial slices.
    pub fn add_frustum(&mut self, p0: Vec3, p1: Vec3, r0: f32, r1: f32, segs: usize, cap_start: bool, cap_end: bool) {
        let axis = p1 - p0;
        let len = axis.length();
        if len < 1e-6 || segs < 3 {
            return;
        }
        let dir = axis / len;
        let (u_ax, v_ax) = dir.any_orthonormal_pair();
        // Slope adjustment for cone normal
        let dr = r0 - r1;
        let base = self.positions.len() as u32;

        let mut ring0 = Vec::with_capacity(segs);
        let mut ring1 = Vec::with_capacity(segs);

        for s in 0..=segs {
            let frac = s as f32 / segs as f32;
            let a = frac * TAU;
            let (sn, cs) = a.sin_cos();
            let radial = u_ax * cs + v_ax * sn;
            let n = (radial * len + dir * dr).normalize();
            let v0 = p0 + radial * r0;
            let v1 = p1 + radial * r1;
            if s < segs {
                ring0.push(v0);
                ring1.push(v1);
            }
            self.push_vertex(v0, n, [frac, 0.0]);
            self.push_vertex(v1, n, [frac, 1.0]);
        }

        // Note: u_ax x v_ax = dir (because any_orthonormal_pair sets v = dir x u => u x v = dir).
        // As `a` increases, `radial` rotates from `u_ax` towards `v_ax` (CCW around `dir`).
        // Looking from outside towards axis: right is +tangent (`s+1`), up is `+dir` (`v1`).
        // So `(v0[s], v0[s+1], v1[s+1], v1[s])` has `(v0[s+1]-v0[s]) x (v1[s]-v0[s])` = `tangent x dir` = `+radial`!
        for s in 0..segs as u32 {
            let i0 = base + s * 2;
            let i1 = base + (s + 1) * 2;
            self.push_quad_indices(i0, i1, i1 + 1, i0 + 1);
        }

        if cap_start && r0 > 1e-5 {
            self.cap_ring(&ring0, p0, -dir, true);
        }
        if cap_end && r1 > 1e-5 {
            self.cap_ring(&ring1, p1, dir, false);
        }
    }

    pub fn add_cylinder(&mut self, p0: Vec3, p1: Vec3, radius: f32, segs: usize, caps: bool) {
        self.add_frustum(p0, p1, radius, radius, segs, caps, caps);
    }

    /// Surface of revolution around `axis_dir` passing through `origin`.
    /// `profile`: slice of `(axial_offset, radius)` ordered from bottom to top.
    /// Outward normal points away from the axis when `profile` goes in `+axis_dir`.
    pub fn add_lathe(&mut self, origin: Vec3, axis_dir: Vec3, profile: &[(f32, f32)], segs: usize) {
        if profile.len() < 2 || segs < 3 {
            return;
        }
        let dir = axis_dir.normalize();
        let (u_ax, v_ax) = dir.any_orthonormal_pair();
        let mut grid = Vec::with_capacity(profile.len());
        for &(ax, rad) in profile {
            let r = rad.max(0.0002);
            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let a = (s as f32 / segs as f32) * TAU;
                let (sn, cs) = a.sin_cos();
                ring.push(origin + dir * ax + (u_ax * cs + v_ax * sn) * r);
            }
            grid.push(ring);
        }
        // As row increases (+dir) and col increases (+CCW around dir):
        // (P[r+1]-P[r]) x (P[c+1]-P[c]) = dir x tangent = -radial, so flip = true gives +radial!
        self.add_smooth_grid(&grid, [2.0, 1.0], true, true);
    }

    /// Sweep a tube along a Catmull-Rom spline through `control_pts` with parallel-transport frames.
    pub fn add_spline_tube(
        &mut self,
        control_pts: &[Vec3],
        steps: usize,
        segs: usize,
        mut radius_fn: impl FnMut(f32) -> f32,
        caps: bool,
    ) {
        if control_pts.len() < 2 || steps < 2 || segs < 3 {
            return;
        }
        let (_, mut prev_t) = spline_eval(control_pts, 0.0);
        let (mut u_ax, mut v_ax) = prev_t.any_orthonormal_pair();

        let mut grid = Vec::with_capacity(steps + 1);
        let mut centers = Vec::with_capacity(steps + 1);
        let mut tangents = Vec::with_capacity(steps + 1);

        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let (pos, tan) = spline_eval(control_pts, t);
            // Parallel transport frame rotation from prev_t to tan
            let rot_axis = prev_t.cross(tan);
            let sin_a = rot_axis.length();
            if sin_a > 1e-6 {
                let cos_a = prev_t.dot(tan).clamp(-1.0, 1.0);
                let angle = sin_a.atan2(cos_a);
                let ax = rot_axis / sin_a;
                u_ax = u_ax.rotate_axis(ax, angle);
                v_ax = tan.cross(u_ax).normalize();
                u_ax = v_ax.cross(tan).normalize();
            }
            prev_t = tan;
            centers.push(pos);
            tangents.push(tan);

            let r = radius_fn(t).max(0.0003);
            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let a = (s as f32 / segs as f32) * TAU;
                let (sn, cs) = a.sin_cos();
                ring.push(pos + (u_ax * cs + v_ax * sn) * r);
            }
            grid.push(ring);
        }

        self.add_smooth_grid(&grid, [1.0, (steps as f32 * 0.25).max(1.0)], true, true);
        if caps {
            self.cap_ring(&grid[0], centers[0], -tangents[0], true);
            self.cap_ring(&grid[steps], centers[steps], tangents[steps], false);
        }
    }

    /// Sweep an elliptical cross-section `(rx, ry)` oriented with `up_hint` along a polyline/spline.
    pub fn add_elliptical_limb(
        &mut self,
        control_pts: &[Vec3],
        radii: &[(f32, f32)],
        up_hint: Vec3,
        steps: usize,
        segs: usize,
        caps: bool,
    ) {
        if control_pts.len() < 2 || radii.len() < 2 {
            return;
        }
        let (_, mut prev_t) = spline_eval(control_pts, 0.0);
        let (mut u_ax, mut v_ax) = prev_t.basis_with_up(up_hint);

        let mut grid = Vec::with_capacity(steps + 1);
        let mut centers = Vec::with_capacity(steps + 1);
        let mut tangents = Vec::with_capacity(steps + 1);

        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let (pos, tan) = spline_eval(control_pts, t);
            let rot_axis = prev_t.cross(tan);
            let sin_a = rot_axis.length();
            if sin_a > 1e-6 {
                let cos_a = prev_t.dot(tan).clamp(-1.0, 1.0);
                let angle = sin_a.atan2(cos_a);
                let ax = rot_axis / sin_a;
                u_ax = u_ax.rotate_axis(ax, angle);
                v_ax = tan.cross(u_ax).normalize();
                u_ax = v_ax.cross(tan).normalize();
            }
            prev_t = tan;
            centers.push(pos);
            tangents.push(tan);

            // Linearly interpolate `(rx, ry)` along `radii`
            let rf = (t * (radii.len() - 1) as f32).min((radii.len() - 1) as f32 - 1e-6);
            let ri = rf.floor() as usize;
            let ru = rf - ri as f32;
            let rx = radii[ri].0 + (radii[ri + 1].0 - radii[ri].0) * ru;
            let ry = radii[ri].1 + (radii[ri + 1].1 - radii[ri].1) * ru;

            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let a = (s as f32 / segs as f32) * TAU;
                let (sn, cs) = a.sin_cos();
                ring.push(pos + u_ax * (cs * rx) + v_ax * (sn * ry));
            }
            grid.push(ring);
        }

        self.add_smooth_grid(&grid, [1.0, 1.0], true, true);
        if caps {
            self.cap_ring(&grid[0], centers[0], -tangents[0], true);
            self.cap_ring(&grid[steps], centers[steps], tangents[steps], false);
        }
    }

    /// UV ellipsoid centered at `center` with principal axis vectors `ax, ay, az`.
    pub fn add_ellipsoid(&mut self, center: Vec3, ax: Vec3, ay: Vec3, az: Vec3, stacks: usize, slices: usize) {
        let mut ax = ax;
        if ax.cross(ay).dot(az) < 0.0 {
            ax = -ax;
        }
        let base = self.positions.len() as u32;
        let lx2 = ax.length_sq().max(1e-8);
        let ly2 = ay.length_sq().max(1e-8);
        let lz2 = az.length_sq().max(1e-8);

        for i in 0..=stacks {
            let v = i as f32 / stacks as f32;
            let phi = (v - 0.5) * std::f32::consts::PI; // -pi/2 .. +pi/2
            let (sin_p, cos_p) = phi.sin_cos();
            for j in 0..=slices {
                let u = j as f32 / slices as f32;
                let theta = u * TAU;
                let (sin_t, cos_t) = theta.sin_cos();
                let ux = cos_p * cos_t;
                let uy = cos_p * sin_t;
                let uz = sin_p;
                let pos = center + ax * ux + ay * uy + az * uz;
                let n = (ax * (ux / lx2) + ay * (uy / ly2) + az * (uz / lz2)).normalize();
                self.push_vertex(pos, n, [u, v]);
            }
        }

        let stride = (slices + 1) as u32;
        for i in 0..stacks as u32 {
            for j in 0..slices as u32 {
                let i00 = base + i * stride + j;
                let i10 = base + (i + 1) * stride + j;
                let i11 = base + (i + 1) * stride + (j + 1);
                let i01 = base + i * stride + (j + 1);
                // theta increases (+CCW around az), phi increases (+az):
                // (i01 - i00) is +tangent, (i10 - i00) is +az => +tangent x +az = +outward!
                self.push_quad_indices(i00, i01, i11, i10);
            }
        }
    }

    /// Append a Y-mirrored copy (`y -> -y`, triangle winding reversed so normals stay outward!)
    /// of all vertices/triangles emitted since `(mark_vert, mark_idx)` in the currently open submesh.
    pub fn mark(&self) -> (usize, usize) {
        (self.positions.len(), self.indices.len())
    }

    pub fn mirror_y_since(&mut self, mark: (usize, usize)) {
        let (v0, i0) = mark;
        let v_end = self.positions.len();
        let i_end = self.indices.len();
        if v_end <= v0 || i_end <= i0 {
            return;
        }
        let base_new = v_end as u32;
        for vi in v0..v_end {
            let p = self.positions[vi];
            let n = self.normals[vi];
            let uv = self.uvs[vi];
            self.positions.push([p[0], -p[1], p[2]]);
            self.normals.push([n[0], -n[1], n[2]]);
            self.uvs.push([1.0 - uv[0], uv[1]]);
        }
        let mut idx = i0;
        while idx + 2 < i_end {
            let a = self.indices[idx] - v0 as u32 + base_new;
            let b = self.indices[idx + 1] - v0 as u32 + base_new;
            let c = self.indices[idx + 2] - v0 as u32 + base_new;
            // Reverse winding for reflection!
            self.indices.push(a);
            self.indices.push(c);
            self.indices.push(b);
            idx += 3;
        }
    }
}
