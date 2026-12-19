//! Fast 3D vector math, deterministic PRNG, tileable gradient/value noise, and sRGB conversions.

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const X: Self = Self::new(1.0, 0.0, 0.0);
    pub const Z: Self = Self::new(0.0, 0.0, 1.0);

    #[inline]
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    #[inline]
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len > 1e-8 {
            self / len
        } else {
            Self::Z
        }
    }

    #[inline]
    pub fn lerp(self, rhs: Self, t: f32) -> Self {
        self + (rhs - self) * t
    }

    #[inline]
    pub fn mirror_y(self) -> Self {
        Self { x: self.x, y: -self.y, z: self.z }
    }

    /// Orthonormal basis (right, up) perpendicular to `self` (assumed unit length).
    pub fn any_orthonormal_pair(self) -> (Self, Self) {
        let helper = if self.z.abs() < 0.85 { Self::Z } else { Self::X };
        let u = helper.cross(self).normalize();
        let v = self.cross(u).normalize();
        (u, v)
    }

    /// Orthonormal basis keeping `up_hint` as close to `v` as possible.
    pub fn basis_with_up(self, up_hint: Self) -> (Self, Self) {
        let mut u = up_hint.cross(self);
        if u.length_sq() < 1e-8 {
            return self.any_orthonormal_pair();
        }
        u = u.normalize();
        let v = self.cross(u).normalize();
        (u, v)
    }

    /// Rotate around an arbitrary unit `axis` by `angle` radians (Rodrigues).
    pub fn rotate_axis(self, axis: Self, angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        self * c + axis.cross(self) * s + axis * (axis.dot(self) * (1.0 - c))
    }

}

#[inline]
pub const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self { x: self.x + rhs.x, y: self.y + rhs.y, z: self.z + rhs.z }
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
        self.z += rhs.z;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self { x: self.x - rhs.x, y: self.y - rhs.y, z: self.z - rhs.z }
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self { x: self.x * rhs, y: self.y * rhs, z: self.z * rhs }
    }
}

impl Mul<Vec3> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Vec3) -> Self {
        Self { x: self.x * rhs.x, y: self.y * rhs.y, z: self.z * rhs.z }
    }
}

impl Div<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn div(self, rhs: f32) -> Self {
        let inv = 1.0 / rhs;
        self * inv
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self { x: -self.x, y: -self.y, z: -self.z }
    }
}

/// Convert sRGB (0..1) channel to linear RGB (0..1).
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn srgb_hex(hex: u32) -> [f32; 4] {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), 1.0]
}

#[inline]
pub fn srgb_rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    [
        srgb_to_linear(r as f32 / 255.0),
        srgb_to_linear(g as f32 / 255.0),
        srgb_to_linear(b as f32 / 255.0),
        1.0,
    ]
}

/// Deterministic XorShift64* PRNG.
#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        let s = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0xD1B5_4A32_D192_ED03);
        Self { state: if s == 0 { 0xCAFE_BABE_1234_5678 } else { s } }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
    }

    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

/// Fast integer hash for 2D tileable noise.
#[inline]
pub fn hash2(ix: i32, iy: i32, seed: u32) -> u32 {
    let mut h = (ix as u32).wrapping_mul(0x27D4_EB2D)
        ^ (iy as u32).wrapping_mul(0x85EB_CA6B)
        ^ seed.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h
}

#[inline]
pub fn hash2_f32(ix: i32, iy: i32, seed: u32) -> f32 {
    (hash2(ix, iy, seed) >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Tileable 2D value noise over `period_x` x `period_y` integer grid cells.
/// `u` and `v` are normalized `[0, 1)` texture coordinates. Returns `[0, 1]`.
#[inline]
pub fn value_noise_tiled(u: f32, v: f32, period_x: i32, period_y: i32, seed: u32) -> f32 {
    let x = u.rem_euclid(1.0) * period_x as f32;
    let y = v.rem_euclid(1.0) * period_y as f32;
    let ix0 = (x.floor() as i32).rem_euclid(period_x);
    let iy0 = (y.floor() as i32).rem_euclid(period_y);
    let ix1 = (ix0 + 1).rem_euclid(period_x);
    let iy1 = (iy0 + 1).rem_euclid(period_y);
    let fx = x - x.floor();
    let fy = y - y.floor();
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let v00 = hash2_f32(ix0, iy0, seed);
    let v10 = hash2_f32(ix1, iy0, seed);
    let v01 = hash2_f32(ix0, iy1, seed);
    let v11 = hash2_f32(ix1, iy1, seed);

    let a = v00 + (v10 - v00) * sx;
    let b = v01 + (v11 - v01) * sx;
    a + (b - a) * sy
}

/// Tileable 2D gradient (Perlin-style) noise in `[-1, 1]` with `period_x` x `period_y`.
#[inline]
pub fn grad_noise_tiled(u: f32, v: f32, period_x: i32, period_y: i32, seed: u32) -> f32 {
    const GRADS: [[f32; 2]; 8] = [
        [1.0, 0.0],
        [-1.0, 0.0],
        [0.0, 1.0],
        [0.0, -1.0],
        [0.70710677, 0.70710677],
        [-0.70710677, 0.70710677],
        [0.70710677, -0.70710677],
        [-0.70710677, -0.70710677],
    ];
    let x = u.rem_euclid(1.0) * period_x as f32;
    let y = v.rem_euclid(1.0) * period_y as f32;
    let ix0 = (x.floor() as i32).rem_euclid(period_x);
    let iy0 = (y.floor() as i32).rem_euclid(period_y);
    let ix1 = (ix0 + 1).rem_euclid(period_x);
    let iy1 = (iy0 + 1).rem_euclid(period_y);
    let fx = x - x.floor();
    let fy = y - y.floor();
    let sx = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let sy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);

    let g = |ix: i32, iy: i32, dx: f32, dy: f32| -> f32 {
        let gi = (hash2(ix, iy, seed) & 7) as usize;
        GRADS[gi][0] * dx + GRADS[gi][1] * dy
    };

    let n00 = g(ix0, iy0, fx, fy);
    let n10 = g(ix1, iy0, fx - 1.0, fy);
    let n01 = g(ix0, iy1, fx, fy - 1.0);
    let n11 = g(ix1, iy1, fx - 1.0, fy - 1.0);

    let a = n00 + (n10 - n00) * sx;
    let b = n01 + (n11 - n01) * sx;
    a + (b - a) * sy
}

/// Tileable FBM in `[0, 1]` starting at `base_period`.
pub fn fbm_tiled(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut p = base_period;
    for i in 0..octaves {
        let n = grad_noise_tiled(u, v, p, p, seed.wrapping_add(i * 131)) * 0.5 + 0.5;
        sum += n * amp;
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    (sum / norm).clamp(0.0, 1.0)
}

/// Tileable 2D Worley / cellular noise: returns `(f1, f2, cell_hash)` where `f1` is distance
/// to nearest feature point (in cell units, ~`0..1`), `f2` to second-nearest.
pub fn worley_tiled(u: f32, v: f32, period_x: i32, period_y: i32, jitter: f32, seed: u32) -> (f32, f32, u32) {
    let x = u.rem_euclid(1.0) * period_x as f32;
    let y = v.rem_euclid(1.0) * period_y as f32;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut f1 = 1e9_f32;
    let mut f2 = 1e9_f32;
    let mut best_id = 0_u32;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let wx = cx.rem_euclid(period_x);
            let wy = cy.rem_euclid(period_y);
            let h = hash2(wx, wy, seed);
            let jx = ((h & 0xFFFF) as f32 / 65535.0 - 0.5) * jitter + 0.5;
            let jy = (((h >> 16) & 0xFFFF) as f32 / 65535.0 - 0.5) * jitter + 0.5;
            let px = cx as f32 + jx;
            let py = cy as f32 + jy;
            let d2 = (px - x) * (px - x) + (py - y) * (py - y);
            if d2 < f1 {
                f2 = f1;
                f1 = d2;
                best_id = h;
            } else if d2 < f2 {
                f2 = d2;
            }
        }
    }
    (f1.sqrt(), f2.sqrt(), best_id)
}

/// Catmull-Rom / cubic Hermite interpolation of `Vec3` points along `t` in `[0, 1]`.
pub fn spline_eval(pts: &[Vec3], t: f32) -> (Vec3, Vec3) {
    let n = pts.len();
    assert!(n >= 2);
    let scaled = (t.clamp(0.0, 1.0) * (n - 1) as f32).min((n - 1) as f32 - 1e-6);
    let i = scaled.floor() as usize;
    let u = scaled - i as f32;

    let p0 = if i == 0 { pts[0] * 2.0 - pts[1] } else { pts[i - 1] };
    let p1 = pts[i];
    let p2 = pts[i + 1];
    let p3 = if i + 2 >= n { pts[n - 1] * 2.0 - pts[n - 2] } else { pts[i + 2] };

    let u2 = u * u;
    let u3 = u2 * u;

    let pos = (p1 * 2.0
        + (p2 - p0) * u
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * u2
        + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * u3)
        * 0.5;

    let tan = ((p2 - p0)
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * (2.0 * u)
        + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * (3.0 * u2))
        * 0.5;

    (pos, tan.normalize())
}
