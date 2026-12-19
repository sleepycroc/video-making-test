use glam::{DMat3, DMat4, DVec3, Mat4, Vec3};

pub const NEAR: f32 = 0.03;

#[derive(Clone, Copy)]
pub struct Camera {
    pub pos: DVec3,
    /// Columns: forward, left, up (world space).
    pub basis: DMat3,
    pub hfov_deg: f32,
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        self.basis.x_axis.as_vec3()
    }

    /// World -> view rotation in a right-handed view space (-z forward, +y up).
    pub fn view_rot(&self) -> Mat4 {
        let f = self.basis.x_axis.as_vec3();
        let u = self.basis.z_axis.as_vec3();
        Mat4::look_to_rh(Vec3::ZERO, f, u)
    }

    pub fn proj(&self, aspect: f32, jitter: (f32, f32), w: f32, h: f32) -> Mat4 {
        let hf = self.hfov_deg.to_radians();
        let fovy = 2.0 * ((hf * 0.5).tan() / aspect).atan();
        let mut p = Mat4::perspective_infinite_reverse_rh(fovy, aspect, NEAR);
        p.z_axis.x += 2.0 * jitter.0 / w;
        p.z_axis.y += 2.0 * jitter.1 / h;
        p
    }

    pub fn fovy(&self, aspect: f32) -> f32 {
        let hf = self.hfov_deg.to_radians();
        2.0 * ((hf * 0.5).tan() / aspect).atan()
    }
}

/// Bike-frame -> world transform (f64): origin at the rear contact patch.
pub fn bike_matrix(pos: [f64; 3], heading: f64, pitch_total: f64, lean: f64) -> DMat4 {
    DMat4::from_translation(DVec3::from(pos))
        * DMat4::from_rotation_z(heading)
        * DMat4::from_rotation_y(-pitch_total)
        * DMat4::from_rotation_x(lean)
}

/// Camera-relative object matrix (translation relative to the camera, as f32).
pub fn relative(m: DMat4, cam: DVec3) -> Mat4 {
    let mut r = m;
    r.w_axis -= cam.extend(0.0);
    r.w_axis.w = 1.0;
    r.as_mat4()
}

pub struct Cascade {
    pub view_proj: Mat4,
    pub far: f32,
}

/// Stable (texel-snapped) orthographic cascades around the camera frustum slices.
pub fn cascades(cam: &Camera, aspect: f32, sun: Vec3, splits: [f32; 4], res: f32) -> Vec<Cascade> {
    let fovy = cam.fovy(aspect);
    let th = (fovy * 0.5).tan();
    let tw = th * aspect;
    let f = cam.forward();
    let u = cam.basis.z_axis.as_vec3();
    let l = cam.basis.y_axis.as_vec3();
    let light_view = Mat4::look_to_rh(Vec3::ZERO, -sun, if sun.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z });
    let mut out = Vec::new();
    let mut near = NEAR;
    for &far in &splits {
        let mut corners = Vec::new();
        for &d in &[near, far] {
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    corners.push(f * d - l * (sx * tw * d) + u * (sy * th * d));
                }
            }
        }
        let center = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
        let radius = corners.iter().map(|c| c.distance(center)).fold(0.0f32, f32::max).max(0.5);
        let radius = (radius * 16.0).ceil() / 16.0;
        let texel = 2.0 * radius / res;
        let abs_center = cam.pos + center.as_dvec3();
        let lv = light_view.as_dmat4();
        let lc = lv.transform_point3(abs_center);
        let snapped = glam::DVec3::new((lc.x / texel as f64).floor() * texel as f64, (lc.y / texel as f64).floor() * texel as f64, lc.z);
        let back = lv.inverse().transform_point3(snapped);
        let center_rel = (back - cam.pos).as_vec3();
        let depth_ext = radius + 600.0;
        let view = Mat4::look_to_rh(center_rel + sun * depth_ext, -sun, if sun.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z });
        let proj = Mat4::orthographic_rh(-radius, radius, -radius, radius, 0.0, depth_ext + radius + 50.0);
        out.push(Cascade { view_proj: proj * view, far });
        near = far;
    }
    out
}
