use glam::Vec3;

const R_PLANET: f32 = 6_360_000.0;
const R_ATMOS: f32 = 6_420_000.0;
const H_RAYLEIGH: f32 = 8_000.0;
const H_MIE: f32 = 1_200.0;
const BETA_R: Vec3 = Vec3::new(5.8e-6, 13.5e-6, 33.1e-6);
const BETA_M: f32 = 26e-6;
const MIE_G: f32 = 0.78;
pub const SUN_RADIANCE: f32 = 22.0;
pub const SUN_IRRADIANCE: f32 = 9.0;
pub const SKY_W: u32 = 2048;
pub const SKY_H: u32 = 1024;

pub struct Sky {
    /// Equirectangular radiance, rows from zenith (row 0) to nadir, columns azimuth 0..2pi CCW from +x.
    pub levels: Vec<(u32, u32, Vec<f32>)>,
    pub sh: [Vec3; 9],
    pub sun_color: Vec3,
}

fn ray_sphere_far(o: Vec3, d: Vec3, r: f32) -> Option<f32> {
    let b = o.dot(d);
    let c = o.dot(o) - r * r;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    Some(-b + disc.sqrt())
}

fn optical_depth(o: Vec3, d: Vec3) -> Option<(f32, f32)> {
    let len = ray_sphere_far(o, d, R_ATMOS)?;
    let b = o.dot(d);
    let c = o.dot(o) - R_PLANET * R_PLANET;
    if b < 0.0 && b * b - c > 0.0 {
        return None;
    }
    let n = 12;
    let ds = len / n as f32;
    let (mut r, mut m) = (0.0, 0.0);
    for i in 0..n {
        let p = o + d * (ds * (i as f32 + 0.5));
        let h = p.length() - R_PLANET;
        r += (-h / H_RAYLEIGH).exp() * ds;
        m += (-h / H_MIE).exp() * ds;
    }
    Some((r, m))
}

fn transmittance(od: (f32, f32)) -> Vec3 {
    let tau = BETA_R * od.0 + Vec3::splat(BETA_M * 1.1 * od.1);
    Vec3::new((-tau.x).exp(), (-tau.y).exp(), (-tau.z).exp())
}

/// Nishita single scattering, viewer at `alt` metres.
pub fn scatter(dir: Vec3, sun: Vec3, alt: f32) -> Vec3 {
    let o = Vec3::new(0.0, 0.0, R_PLANET + alt);
    let d = Vec3::new(dir.x, dir.y, dir.z.max(-0.05)).normalize();
    let len = ray_sphere_far(o, d, R_ATMOS).unwrap_or(0.0);
    let n = 32;
    let ds = len / n as f32;
    let mu = d.dot(sun);
    let phase_r = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + mu * mu);
    let g2 = MIE_G * MIE_G;
    let phase_m = 3.0 / (8.0 * std::f32::consts::PI) * ((1.0 - g2) * (1.0 + mu * mu))
        / ((2.0 + g2) * (1.0 + g2 - 2.0 * MIE_G * mu).powf(1.5));
    let (mut od_r, mut od_m) = (0.0, 0.0);
    let (mut sum_r, mut sum_m) = (Vec3::ZERO, Vec3::ZERO);
    for i in 0..n {
        let p = o + d * (ds * (i as f32 + 0.5));
        let h = p.length() - R_PLANET;
        if h < 0.0 {
            break;
        }
        let hr = (-h / H_RAYLEIGH).exp() * ds;
        let hm = (-h / H_MIE).exp() * ds;
        od_r += hr;
        od_m += hm;
        if let Some(l) = optical_depth(p, sun) {
            let t = transmittance((od_r + l.0, od_m + l.1));
            sum_r += t * hr;
            sum_m += t * hm;
        }
    }
    (sum_r * BETA_R * phase_r + sum_m * BETA_M * phase_m) * SUN_RADIANCE
}

pub fn sun_transmittance(sun: Vec3, alt: f32) -> Vec3 {
    let o = Vec3::new(0.0, 0.0, R_PLANET + alt);
    optical_depth(o, sun).map(transmittance).unwrap_or(Vec3::ZERO)
}

fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xffffff) as f32 / 16777216.0
}

fn vnoise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(xf), s(yf));
    let a = hash2(xi, yi);
    let b = hash2(xi + 1, yi);
    let c = hash2(xi, yi + 1);
    let d = hash2(xi + 1, yi + 1);
    (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
}

fn fbm(x: f32, y: f32, oct: u32) -> f32 {
    let (mut sum, mut amp, mut f) = (0.0, 0.5, 1.0);
    for i in 0..oct {
        let r = i as f32 * 1.7;
        sum += amp * vnoise(x * f + r, y * f - r);
        amp *= 0.5;
        f *= 2.03;
    }
    sum
}

/// Fair-weather cumulus on a 1.6 km deck: returns (coverage alpha, lit radiance).
fn clouds(dir: Vec3, sun: Vec3, sun_col: Vec3, sky_amb: Vec3) -> (f32, Vec3) {
    if dir.z < 0.015 {
        return (0.0, Vec3::ZERO);
    }
    let t = 1600.0 / dir.z;
    let p = dir * t;
    let (x, y) = (p.x / 2600.0 + 3.1, p.y / 2600.0 - 7.4);
    let base = fbm(x, y, 8);
    let cover = ((base - 0.62) * 5.0).clamp(0.0, 1.0);
    if cover <= 0.0 {
        return (0.0, Vec3::ZERO);
    }
    let shift = 0.035;
    let toward = fbm(x + sun.x * shift, y + sun.y * shift, 8);
    let self_shadow = ((toward - 0.62) * 5.0).clamp(0.0, 1.0);
    let lit = (1.0 - 0.75 * self_shadow).max(0.15);
    let silver = 1.0 + 1.5 * dir.dot(sun).max(0.0).powf(8.0) * (1.0 - cover);
    let col = sun_col * 0.9 * lit * silver / std::f32::consts::PI + sky_amb * 0.9;
    let fade = (dir.z / 0.08).clamp(0.0, 1.0);
    (cover * fade * 0.97, col)
}

pub fn dir_from_uv(u: f32, v: f32) -> Vec3 {
    let phi = u * std::f32::consts::TAU;
    let theta = v * std::f32::consts::PI;
    Vec3::new(theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos())
}

pub fn build(sun: Vec3, alt: f32) -> Sky {
    let (w, h) = (SKY_W, SKY_H);
    let sun_t = sun_transmittance(sun, alt);
    let sun_color = sun_t * SUN_IRRADIANCE;
    let mut base = vec![Vec3::ZERO; (w * h) as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
    let rows_per = (h as usize).div_ceil(threads);
    std::thread::scope(|sc| {
        for (ci, chunk) in base.chunks_mut(rows_per * w as usize).enumerate() {
            sc.spawn(move || {
                for (i, px) in chunk.iter_mut().enumerate() {
                    let idx = ci * rows_per * w as usize + i;
                    let (x, y) = (idx as u32 % w, idx as u32 / w);
                    let d = dir_from_uv((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                    *px = scatter(d, sun, alt);
                }
            });
        }
    });
    let zen = scatter(Vec3::Z, sun, alt);
    let amb = zen * 1.6;
    for y in 0..h {
        for x in 0..w {
            let d = dir_from_uv((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let (a, c) = clouds(d, sun, sun_color, amb);
            if a > 0.0 {
                let i = (y * w + x) as usize;
                let haze = (1.0 - d.z.clamp(0.0, 1.0)).powf(6.0) * 0.7;
                let cc = c * (1.0 - haze) + base[i] * haze;
                base[i] = base[i] * (1.0 - a) + cc * a;
            }
        }
    }
    let sh = project_sh(&base, w, h);
    let mut levels = vec![(w, h, to_rgba32(&base))];
    let (mut cw, mut ch, mut cur) = (w, h, base);
    while cw > 8 {
        let (nw, nh) = (cw / 2, ch / 2);
        let mut next = vec![Vec3::ZERO; (nw * nh) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let mut acc = Vec3::ZERO;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    acc += cur[((y * 2 + dy) * cw + x * 2 + dx) as usize];
                }
                next[(y * nw + x) as usize] = acc * 0.25;
            }
        }
        let blurred = blur_rows(&next, nw, nh);
        levels.push((nw, nh, to_rgba32(&blurred)));
        cw = nw;
        ch = nh;
        cur = blurred;
    }
    Sky { levels, sh, sun_color }
}

fn blur_rows(img: &[Vec3], w: u32, h: u32) -> Vec<Vec3> {
    let mut out = img.to_vec();
    for y in 0..h {
        for x in 0..w {
            let l = img[(y * w + (x + w - 1) % w) as usize];
            let r = img[(y * w + (x + 1) % w) as usize];
            let u = img[((y.saturating_sub(1)) * w + x) as usize];
            let d = img[((y + 1).min(h - 1) * w + x) as usize];
            out[(y * w + x) as usize] = img[(y * w + x) as usize] * 0.4 + (l + r + u + d) * 0.15;
        }
    }
    out
}

fn to_rgba32(img: &[Vec3]) -> Vec<f32> {
    img.iter().flat_map(|c| [c.x, c.y, c.z, 1.0]).collect()
}

/// Order-2 spherical harmonics of cosine-convolved irradiance (ready to evaluate as E(n)).
fn project_sh(img: &[Vec3], w: u32, h: u32) -> [Vec3; 9] {
    let mut c = [Vec3::ZERO; 9];
    for y in 0..h {
        let theta = (y as f32 + 0.5) / h as f32 * std::f32::consts::PI;
        let dw = (std::f32::consts::TAU / w as f32) * (std::f32::consts::PI / h as f32) * theta.sin();
        for x in 0..w {
            let d = dir_from_uv((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let mut l = img[(y * w + x) as usize];
            if d.z < 0.0 {
                l = Vec3::splat(0.0);
            }
            let basis = [
                0.282095,
                0.488603 * d.y,
                0.488603 * d.z,
                0.488603 * d.x,
                1.092548 * d.x * d.y,
                1.092548 * d.y * d.z,
                0.315392 * (3.0 * d.z * d.z - 1.0),
                1.092548 * d.x * d.z,
                0.546274 * (d.x * d.x - d.y * d.y),
            ];
            for i in 0..9 {
                c[i] += l * basis[i] * dw;
            }
        }
    }
    let a = [
        std::f32::consts::PI,
        2.094395,
        2.094395,
        2.094395,
        0.785398,
        0.785398,
        0.785398,
        0.785398,
        0.785398,
    ];
    for i in 0..9 {
        c[i] *= a[i];
    }
    c
}
