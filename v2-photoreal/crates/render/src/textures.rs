use crate::gpu::{mip_chain_rgba8, Gpu};
use crate::renderer::SceneTextures;
use crate::scene::World;
use common::{TextureSet, Telemetry};

pub const LAYER_SIZE: u32 = 1024;
/// Order fixes the layer indices the WGSL `L_*` constants rely on.
pub const FIXED: [&str; 7] = ["asphalt", "asphalt_rubber", "grass", "gravel", "concrete", "kerb", "paint_green"];

pub struct Layers {
    pub names: Vec<String>,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
}

impl Layers {
    pub fn get(&self, name: &str) -> i32 {
        self.names.iter().position(|n| n == name).map(|i| i as i32).unwrap_or(-1)
    }

    pub fn build(sources: Vec<TextureSet>) -> Layers {
        let mut names: Vec<String> = FIXED.iter().map(|s| s.to_string()).collect();
        for s in &sources {
            if !names.contains(&s.name) {
                names.push(s.name.clone());
            }
        }
        for extra in ["crowd", "air_fence", "tyre_wall"] {
            if !names.iter().any(|n| n == extra) {
                names.push(extra.to_string());
            }
        }
        let px = (LAYER_SIZE * LAYER_SIZE * 4) as usize;
        let mut albedo = vec![0u8; px * names.len()];
        let mut normal = vec![0u8; px * names.len()];
        for (i, name) in names.iter().enumerate() {
            let (a, n) = match sources.iter().find(|s| &s.name == name) {
                Some(s) => (resize(&s.albedo, s.width, s.height), resize(&s.normal_rough, s.width, s.height)),
                None => fallback(name),
            };
            albedo[i * px..(i + 1) * px].copy_from_slice(&a);
            normal[i * px..(i + 1) * px].copy_from_slice(&n);
        }
        Layers { names, albedo, normal }
    }
}

fn resize(data: &[u8], w: u32, h: u32) -> Vec<u8> {
    if w == LAYER_SIZE && h == LAYER_SIZE {
        return data.to_vec();
    }
    let img = image::RgbaImage::from_raw(w, h, data.to_vec()).expect("texture size");
    image::imageops::resize(&img, LAYER_SIZE, LAYER_SIZE, image::imageops::FilterType::Lanczos3).into_raw()
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ s.wrapping_mul(0xcb1ab31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xffffff) as f32 / 16777216.0
}

fn tile_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let h = |a: i32, b: i32| hash(a.rem_euclid(period), b.rem_euclid(period), seed);
    let (u, v) = (s(xf), s(yf));
    let a = h(xi, yi) + (h(xi + 1, yi) - h(xi, yi)) * u;
    let b = h(xi, yi + 1) + (h(xi + 1, yi + 1) - h(xi, yi + 1)) * u;
    a + (b - a) * v
}

fn fbm(x: f32, y: f32, base: i32, oct: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 0.5, 0.0);
    for o in 0..oct {
        let f = (1 << o) as f32;
        sum += amp * tile_noise(x * f, y * f, base << o, seed + o);
        norm += amp;
        amp *= 0.5;
    }
    sum / norm
}

/// Procedural tileable stand-ins used only for layers the `models` crate does not provide.
fn fallback(name: &str) -> (Vec<u8>, Vec<u8>) {
    let n = LAYER_SIZE as usize;
    let mut height = vec![0.0f32; n * n];
    let mut col = vec![[0.0f32; 3]; n * n];
    let mut rough = vec![0.8f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let i = y * n + x;
            let grain = hash(x as i32, y as i32, 7);
            let (c, hgt, r) = match name {
                "asphalt" | "asphalt_rubber" => {
                    let big = fbm(u * 8.0, v * 8.0, 8, 4, 3);
                    let stones = fbm(u * 128.0, v * 128.0, 128, 2, 11);
                    let speck = if grain > 0.985 { 0.25 } else if grain < 0.02 { -0.12 } else { 0.0 };
                    let rubber = name == "asphalt_rubber";
                    let base = if rubber { 0.055 } else { 0.10 };
                    let l = base * (0.85 + 0.3 * big) * (0.8 + 0.4 * stones) + speck * base;
                    ([l, l, l * 1.02], stones * 0.8 + grain * 0.2, if rubber { 0.62 } else { 0.86 })
                }
                "grass" => {
                    let patch = fbm(u * 6.0, v * 6.0, 6, 4, 5);
                    let blade = fbm(u * 200.0, v * 60.0, 200, 2, 9);
                    let dry = (fbm(u * 3.0, v * 3.0, 3, 3, 21) - 0.45).max(0.0) * 1.6;
                    let g = [0.11 + 0.06 * dry, 0.20 + 0.06 * patch - 0.03 * dry, 0.06];
                    let k = 0.75 + 0.5 * blade;
                    ([g[0] * k, g[1] * k, g[2] * k], blade, 0.95)
                }
                "gravel" => {
                    let cells = fbm(u * 160.0, v * 160.0, 160, 2, 13);
                    let tint = fbm(u * 4.0, v * 4.0, 4, 3, 17);
                    let l = 0.42 + 0.16 * cells + 0.08 * (grain - 0.5);
                    ([l * 1.0, l * 0.88 * (0.97 + 0.06 * tint), l * 0.7], cells, 0.9)
                }
                "concrete" => {
                    let l = 0.55 + 0.08 * fbm(u * 16.0, v * 16.0, 16, 4, 23) + 0.04 * (grain - 0.5);
                    ([l, l * 0.98, l * 0.94], grain * 0.3, 0.88)
                }
                "kerb" => {
                    let red = u < 0.5;
                    let ridge = ((v * 6.0).fract() - 0.5).abs();
                    let wear = fbm(u * 32.0, v * 32.0, 32, 3, 29);
                    let c = if red { [0.55, 0.035, 0.03] } else { [0.78, 0.78, 0.76] };
                    let k = 0.8 + 0.25 * wear;
                    ([c[0] * k, c[1] * k, c[2] * k], 1.0 - ridge * 2.0, 0.6)
                }
                "paint_green" => {
                    let w = fbm(u * 16.0, v * 16.0, 16, 4, 31);
                    ([0.05 * (0.9 + 0.2 * w), 0.22 * (0.9 + 0.2 * w), 0.09], grain * 0.4, 0.7)
                }
                "crowd" => {
                    let cx = (u * 96.0) as i32;
                    let cy = (v * 32.0) as i32;
                    let p = hash(cx, cy, 41);
                    let c = if p < 0.35 {
                        [0.85, 0.7, 0.05]
                    } else if p < 0.5 {
                        [0.6, 0.06, 0.05]
                    } else if p < 0.62 {
                        [0.8, 0.8, 0.8]
                    } else if p < 0.75 {
                        [0.08, 0.1, 0.2]
                    } else {
                        [0.25 + 0.3 * hash(cx, cy, 3), 0.18, 0.12]
                    };
                    let row_shadow = if (v * 32.0).fract() > 0.82 { 0.35 } else { 1.0 };
                    ([c[0] * row_shadow, c[1] * row_shadow, c[2] * row_shadow], p, 0.95)
                }
                "air_fence" => {
                    let panel = (u * 4.0).floor() as i32 % 2 == 0;
                    let seam = ((u * 4.0).fract() < 0.02) as i32 as f32;
                    let c = if panel { [0.02, 0.12, 0.45] } else { [0.8, 0.8, 0.82] };
                    let k = 1.0 - 0.5 * seam;
                    ([c[0] * k, c[1] * k, c[2] * k], 1.0 - seam, 0.55)
                }
                "tyre_wall" => {
                    let ring = ((v * 4.0).fract() - 0.5).abs() * 2.0;
                    let l = 0.03 + 0.02 * ring;
                    ([l, l, l], 1.0 - ring, 0.9)
                }
                _ => ([0.5, 0.5, 0.5], 0.0, 0.8),
            };
            col[i] = c;
            height[i] = hgt;
            rough[i] = r;
        }
    }
    let to_srgb = |c: f32| -> u8 {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0 + 0.5) as u8
    };
    let mut a = vec![255u8; n * n * 4];
    let mut nr = vec![0u8; n * n * 4];
    let strength = 2.0;
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            for c in 0..3 {
                a[i * 4 + c] = to_srgb(col[i][c]);
            }
            let hx = height[y * n + (x + 1) % n] - height[y * n + (x + n - 1) % n];
            let hy = height[((y + 1) % n) * n + x] - height[((y + n - 1) % n) * n + x];
            let nv = glam::Vec3::new(-hx * strength, -hy * strength, 1.0).normalize();
            nr[i * 4] = ((nv.x * 0.5 + 0.5) * 255.0) as u8;
            nr[i * 4 + 1] = ((nv.y * 0.5 + 0.5) * 255.0) as u8;
            nr[i * 4 + 2] = ((nv.z * 0.5 + 0.5) * 255.0) as u8;
            nr[i * 4 + 3] = (rough[i] * 255.0) as u8;
        }
    }
    (a, nr)
}

fn load_rgba(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let img = image::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgba8();
    (img.width(), img.height(), img.into_raw())
}

fn surface_mask(world: &World) -> (u32, u32, Vec<u8>) {
    let r = world.near_rect;
    let mpp = (((r[2] - r[0]).max(r[3] - r[1])) / 8192.0).max(0.4);
    let w = ((r[2] - r[0]) / mpp) as usize;
    let h = ((r[3] - r[1]) / mpp) as usize;
    let mut m = vec![0u8; w * h * 4];
    for patch in &world.scene.surfaces {
        let ch = match patch.kind.as_str() {
            "gravel" => 0,
            "paint_green" => 1,
            "runoff_asphalt" => 2,
            _ => continue,
        };
        let pts: Vec<(f64, f64)> = patch.polygon.iter().map(|p| ((p[0] - r[0]) / mpp, (r[3] - p[1]) / mpp)).collect();
        if pts.len() < 3 {
            continue;
        }
        let (ymin, ymax) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        for y in (ymin.max(0.0) as usize)..(ymax.min(h as f64 - 1.0) as usize + 1) {
            let yf = y as f64 + 0.5;
            let mut xs = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= yf && b.1 > yf) || (b.1 <= yf && a.1 > yf) {
                    xs.push(a.0 + (yf - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in xs.chunks_exact(2) {
                for x in (pair[0].max(0.0) as usize)..(pair[1].min(w as f64) as usize) {
                    m[(y * w + x) * 4 + ch] = 255;
                }
            }
        }
    }
    let mut out = m.clone();
    for _ in 0..2 {
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                for c in 0..3 {
                    let i = |xx: usize, yy: usize| m[(yy * w + xx) * 4 + c] as u32;
                    let s = i(x, y) * 4 + i(x - 1, y) + i(x + 1, y) + i(x, y - 1) + i(x, y + 1);
                    out[(y * w + x) * 4 + c] = (s / 8) as u8;
                }
            }
        }
        m.copy_from_slice(&out);
    }
    (w as u32, h as u32, out)
}

fn line_texture(world: &World, telemetry: Option<&Telemetry>) -> Vec<f32> {
    let pts = &world.track.points;
    let mut data = vec![0.0f32; pts.len() * 4];
    for (i, p) in pts.iter().enumerate() {
        data[i * 4 + 1] = p.half_left as f32;
        data[i * 4 + 2] = p.half_right as f32;
    }
    if let Some(t) = telemetry {
        let len = world.track.length;
        let mut count = vec![0u32; pts.len()];
        for st in &t.player.states {
            if st.s < 0.0 || st.s >= len {
                continue;
            }
            let i = world.track_index(st.s);
            data[i * 4] += st.offset as f32;
            data[i * 4 + 3] = data[i * 4 + 3].max(st.brake as f32);
            count[i] += 1;
        }
        let mut last = 0.0;
        for i in 0..pts.len() {
            if count[i] > 0 {
                data[i * 4] /= count[i] as f32;
                last = data[i * 4];
            } else {
                data[i * 4] = last;
            }
        }
    }
    data
}

pub fn scene_textures(gpu: &Gpu, world: &World, layers: &Layers, telemetry: Option<&Telemetry>) -> SceneTextures {
    let t0 = std::time::Instant::now();
    let dir = common::assets_dir();
    let mut orthos = world.scene.ortho.clone();
    orthos.sort_by(|a, b| a.metres_per_pixel.partial_cmp(&b.metres_per_pixel).unwrap());
    let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
    let upload = |label: &str, (w, h, d): (u32, u32, Vec<u8>), srgb_data: bool, fmt: wgpu::TextureFormat| {
        gpu.texture_mips(label, fmt, 1, &mip_chain_rgba8(w, h, 1, d, srgb_data), 4)
    };
    let ortho_near = upload("ortho_near", load_rgba(&dir.join(&orthos[0].file)), true, srgb);
    let ortho_far = upload("ortho_far", load_rgba(&dir.join(&orthos.last().unwrap().file)), true, srgb);
    let n = layers.names.len() as u32;
    let mat_albedo = gpu.texture_mips("mat_albedo", srgb, n, &mip_chain_rgba8(LAYER_SIZE, LAYER_SIZE, n, layers.albedo.clone(), true), 4);
    let mat_normal = gpu.texture_mips(
        "mat_normal",
        wgpu::TextureFormat::Rgba8Unorm,
        n,
        &mip_chain_rgba8(LAYER_SIZE, LAYER_SIZE, n, layers.normal.clone(), false),
        4,
    );
    let surf_mask = upload("surf_mask", surface_mask(world), false, wgpu::TextureFormat::Rgba8Unorm);
    let line = line_texture(world, telemetry);
    let line_tex = gpu.texture_mips(
        "line",
        wgpu::TextureFormat::Rgba32Float,
        1,
        &[(world.track.points.len() as u32, 1, bytemuck::cast_slice(&line).to_vec())],
        16,
    );
    let dash_tex = gpu.texture_mips("dash", srgb, 1, &[(512, 256, vec![0u8; 512 * 256 * 4])], 4);
    eprintln!("scene textures uploaded in {:.1}s ({} material layers)", t0.elapsed().as_secs_f32(), n);
    SceneTextures { ortho_near, ortho_far, mat_albedo, mat_normal, surf_mask, line_tex, dash_tex }
}
