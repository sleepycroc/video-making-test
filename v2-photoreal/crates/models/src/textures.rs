//! Procedural tileable PBR texture generator (sRGB RGBA8 albedo + linear RGBA8 tangent normal & roughness).

use crate::math::{
    fbm_tiled, grad_noise_tiled, hash2, hash2_f32, smoothstep, value_noise_tiled, worley_tiled, Vec3,
};
use common::TextureSet;
use std::sync::OnceLock;

/// Cached carbon weave texture (256x256) so `cockpit()` and `bike()` stay lightweight and consistent.
static CARBON_TEX: OnceLock<TextureSet> = OnceLock::new();
/// Cached leaf cutout atlas (512x512) so `tree()` runs in < 1 ms after first call.
static LEAVES_TEX: OnceLock<TextureSet> = OnceLock::new();
/// Cached bark texture (512x512) for `tree()`.
static BARK_TEX: OnceLock<TextureSet> = OnceLock::new();

pub fn carbon_texture() -> TextureSet {
    CARBON_TEX.get_or_init(|| gen_carbon(256)).clone()
}

pub fn leaves_texture() -> TextureSet {
    LEAVES_TEX.get_or_init(|| gen_leaves(512)).clone()
}

pub fn bark_texture() -> TextureSet {
    BARK_TEX.get_or_init(|| gen_bark(512)).clone()
}

/// Convert a tileable scalar heightfield `heights` (size `w * h`, values in approximate world/surface metres
/// per `normal_strength` scale) + per-pixel `albedo` (sRGB `[u8; 4]`) and `roughness` (`0..1`) into a `TextureSet`.
fn finalize_from_height(
    name: &str,
    w: u32,
    h: u32,
    albedo: Vec<u8>,
    heights: &[f32],
    roughness: &[f32],
    normal_scale: f32,
) -> TextureSet {
    let wu = w as usize;
    let hu = h as usize;
    let mut normal_rough = vec![0_u8; wu * hu * 4];

    for y in 0..hu {
        let ym = if y == 0 { hu - 1 } else { y - 1 };
        let yp = if y + 1 == hu { 0 } else { y + 1 };
        for x in 0..wu {
            let xm = if x == 0 { wu - 1 } else { x - 1 };
            let xp = if x + 1 == wu { 0 } else { x + 1 };

            let dh_du = (heights[y * wu + xp] - heights[y * wu + xm]) * 0.5 * normal_scale;
            let dh_dv = (heights[yp * wu + x] - heights[ym * wu + x]) * 0.5 * normal_scale;
            let n = Vec3::new(-dh_du, -dh_dv, 1.0).normalize();

            let idx = (y * wu + x) * 4;
            normal_rough[idx] = ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            normal_rough[idx + 1] = ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            normal_rough[idx + 2] = ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            normal_rough[idx + 3] = (roughness[y * wu + x].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    TextureSet {
        name: name.to_string(),
        width: w,
        height: h,
        albedo,
        normal_rough,
    }
}

#[inline]
fn clamp_u8(v: f32) -> u8 {
    v.clamp(0.0, 255.0).round() as u8
}

/// Tileable 1D integer hash table for ultra-fast high-res aggregate noise (used on 2048x2048 asphalt).
fn build_perm(seed: u32) -> [u8; 512] {
    let mut p = [0_u8; 512];
    let mut arr = [0_u8; 256];
    for (i, slot) in arr.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut s = seed.wrapping_mul(0x9E37_79B9).max(1);
    for i in (1..256).rev() {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        let j = (s as usize) % (i + 1);
        arr.swap(i, j);
    }
    for i in 0..256 {
        p[i] = arr[i];
        p[i + 256] = arr[i];
    }
    p
}

#[inline]
fn fast_val_tiled(perm: &[u8; 512], x: f32, y: f32, mask: usize) -> f32 {
    let xf = x.floor();
    let yf = y.floor();
    let ix0 = (xf as isize as usize) & mask;
    let iy0 = (yf as isize as usize) & mask;
    let ix1 = (ix0 + 1) & mask;
    let iy1 = (iy0 + 1) & mask;
    let fx = x - xf;
    let fy = y - yf;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let h00 = perm[(perm[ix0 & 255] as usize) + (iy0 & 255)] as f32;
    let h10 = perm[(perm[ix1 & 255] as usize) + (iy0 & 255)] as f32;
    let h01 = perm[(perm[ix0 & 255] as usize) + (iy1 & 255)] as f32;
    let h11 = perm[(perm[ix1 & 255] as usize) + (iy1 & 255)] as f32;

    let a = h00 + (h10 - h00) * sx;
    let b = h01 + (h11 - h01) * sx;
    (a + (b - a) * sy) * (1.0 / 255.0)
}

/// 1. `"asphalt"` (2048x2048, 1 tile = 4 m) and 2. `"asphalt_rubber"` (2048x2048, darker, smoother racing line).
fn gen_asphalt_pair(size: u32) -> (TextureSet, TextureSet) {
    let n = size as usize;
    let perm_a = build_perm(101);
    let perm_b = build_perm(202);
    let perm_c = build_perm(303);

    let mut alb_base = vec![0_u8; n * n * 4];
    let mut h_base = vec![0.0_f32; n * n];
    let mut r_base = vec![0.0_f32; n * n];

    let mut alb_rub = vec![0_u8; n * n * 4];
    let mut h_rub = vec![0.0_f32; n * n];
    let mut r_rub = vec![0.0_f32; n * n];

    let inv = 1.0 / size as f32;

    for y in 0..n {
        let v = y as f32 * inv;
        for x in 0..n {
            let u = x as f32 * inv;
            let idx = y * n + x;

            // Fine crushed stone aggregate (512 & 256 & 128 cells across 4 m -> ~8-30 mm stones)
            let g512 = fast_val_tiled(&perm_a, u * 512.0, v * 512.0, 511);
            let g256 = fast_val_tiled(&perm_b, u * 256.0, v * 256.0, 255);
            let g128 = fast_val_tiled(&perm_c, u * 128.0, v * 128.0, 127);
            let macro_patch = fast_val_tiled(&perm_a, u * 16.0, v * 16.0, 15);
            let roller_streak = fast_val_tiled(&perm_b, u * 8.0, v * 64.0, 63);

            // Micro pixel grit (individual quartz/basalt crystals ~2 mm)
            let micro = hash2_f32(x as i32, y as i32, 0xA5F4_1701);
            let bright_fleck = if micro > 0.965 { (micro - 0.965) * 18.0 } else { 0.0 };

            // Subtle hairline crack + tar overband seam
            let warp1 = fast_val_tiled(&perm_b, u * 8.0, v * 8.0, 7) - 0.5;
            let warp2 = fast_val_tiled(&perm_c, u * 32.0, v * 32.0, 31) - 0.5;
            let crack_field = (u + warp1 * 0.14 + warp2 * 0.03 - 0.37).rem_euclid(1.0) - 0.5;
            let crack_mask = 1.0 - smoothstep(0.0, 0.0028, crack_field.abs());
            // Longitudinal paver tar joint near v = 0.72
            let seam_dist = ((v + warp1 * 0.015 + warp2 * 0.004 - 0.72).rem_euclid(1.0) - 0.5).abs() - 0.494;
            let tar_seam = smoothstep(-0.004, 0.002, seam_dist);

            let agg = g512 * 0.48 + g256 * 0.32 + g128 * 0.20;
            let stone_peaks = smoothstep(0.42, 0.88, agg);

            // Base asphalt sRGB luminance ~62..96 (realistic sun-baked circuit tarmac, dark grey)
            let mut lum = 66.0 + (agg - 0.5) * 32.0 + (macro_patch - 0.5) * 10.0 + (roller_streak - 0.5) * 5.0;
            lum += bright_fleck * 28.0 + stone_peaks * 8.0;
            // Tar seam is darker and glossy; crack is very dark recessed line
            lum = lum * (1.0 - tar_seam * 0.34) * (1.0 - crack_mask * 0.55);

            let r_ch = lum * 1.01;
            let g_ch = lum * 1.00;
            let b_ch = lum * 1.025; // slight cool basalt tint

            alb_base[idx * 4] = clamp_u8(r_ch);
            alb_base[idx * 4 + 1] = clamp_u8(g_ch);
            alb_base[idx * 4 + 2] = clamp_u8(b_ch);
            alb_base[idx * 4 + 3] = 255;

            let height_val = stone_peaks * 0.65 + micro * 0.18 - crack_mask * 0.95 + tar_seam * 0.08;
            h_base[idx] = height_val;
            let rough_val = (0.84 - stone_peaks * 0.10 - tar_seam * 0.36 + crack_mask * 0.10).clamp(0.35, 0.95);
            r_base[idx] = rough_val;

            // Rubbered racing-line variant: longitudinal tyre rubber streaks filling aggregate valleys
            let rub_streak = fast_val_tiled(&perm_c, u * 96.0, v * 16.0, 15) * 0.6
                + fast_val_tiled(&perm_a, u * 32.0, v * 8.0, 7) * 0.4;
            let marb = if micro > 0.992 { 0.25 } else { 0.0 }; // tiny rubber marble specks
            let rubber_deposit = (0.55 + (rub_streak - 0.5) * 0.45).clamp(0.25, 0.92);

            let lum_r = lum * (1.0 - rubber_deposit * 0.34) - marb * 18.0;
            alb_rub[idx * 4] = clamp_u8(lum_r * 0.99);
            alb_rub[idx * 4 + 1] = clamp_u8(lum_r * 0.99);
            alb_rub[idx * 4 + 2] = clamp_u8(lum_r * 1.01);
            alb_rub[idx * 4 + 3] = 255;

            // Rubber fills micro-valleys -> smoother height and lower roughness (sheen on racing line)
            h_rub[idx] = height_val * (1.0 - rubber_deposit * 0.52) + rub_streak * 0.06;
            r_rub[idx] = (rough_val - rubber_deposit * 0.26).clamp(0.38, 0.85);
        }
    }

    let t_asphalt = finalize_from_height("asphalt", size, size, alb_base, &h_base, &r_base, 2.4);
    let t_rubber = finalize_from_height("asphalt_rubber", size, size, alb_rub, &h_rub, &r_rub, 1.7);
    (t_asphalt, t_rubber)
}

/// 3. `"grass"` (512x512, mown circuit verge grass, 1 tile = 4 m, subtle mower stripes + blades).
fn gen_grass(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let macro_patch = fbm_tiled(u, v, 4, 4, 401);
            let dryness = fbm_tiled(u + 0.31, v + 0.17, 3, 3, 409);
            let blades_a = value_noise_tiled(u, v, 128, 64, 419);
            let blades_b = value_noise_tiled(u, v, 64, 128, 431);
            let fine = hash2_f32(x as i32, y as i32, 443);

            // Subtle 2-pass mower stripe across u (2 stripes per 4 m tile)
            let mower = ((u * std::f32::consts::TAU * 2.0).sin() * 0.5 + 0.5) * 0.12;
            let blade = blades_a * 0.55 + blades_b * 0.45;

            // Mediterranean/Tuscan circuit grass (Mugello/Misano): rich olive-emerald + sun-warmed thatch
            let dry_t = smoothstep(0.52, 0.84, dryness) * 0.48;
            let lush_r = 66.0 + macro_patch * 28.0 + blade * 24.0 + mower * 22.0;
            let lush_g = 108.0 + macro_patch * 38.0 + blade * 34.0 + mower * 28.0;
            let lush_b = 42.0 + macro_patch * 16.0 + blade * 14.0 + mower * 10.0;

            let dry_r = 136.0 + blade * 28.0;
            let dry_g = 128.0 + blade * 24.0;
            let dry_b = 64.0 + blade * 12.0;

            let rc = (lush_r * (1.0 - dry_t) + dry_r * dry_t) + (fine - 0.5) * 12.0;
            let gc = (lush_g * (1.0 - dry_t) + dry_g * dry_t) + (fine - 0.5) * 14.0;
            let bc = (lush_b * (1.0 - dry_t) + dry_b * dry_t) + (fine - 0.5) * 8.0;

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = blade * 0.75 + fine * 0.25 + macro_patch * 0.2;
            r[idx] = (0.82 - blade * 0.10 + dry_t * 0.08).clamp(0.65, 0.95);
        }
    }

    finalize_from_height("grass", size, size, alb, &h, &r, 2.2)
}

/// 4. `"gravel"` (512x512, beige river gravel trap, 1 tile = 3 m, rounded pebbles + rake furrows).
fn gen_gravel(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            // Rounded river pebbles via 2 scales of tileable Worley cellular noise
            let (f1_a, f2_a, id_a) = worley_tiled(u, v, 48, 48, 0.85, 501);
            let (f1_b, f2_b, id_b) = worley_tiled(u, v, 96, 96, 0.85, 509);
            let grain = hash2_f32(x as i32, y as i32, 521);

            let dome_a = ((f2_a - f1_a) * 2.2).clamp(0.0, 1.0).sqrt();
            let dome_b = ((f2_b - f1_b) * 2.0).clamp(0.0, 1.0).sqrt();
            let pebble_h = dome_a * 0.65 + dome_b * 0.35;

            // Gravel-trap safety rake waves (sinusoidal furrows)
            let rake = (v * std::f32::consts::TAU * 8.0 + grad_noise_tiled(u, v, 4, 4, 541) * 0.5).sin() * 0.16;

            // Per-pebble mineral colour variation (warm limestone beige, ochre, pale grey, terracotta speck)
            let p_rnd = ((id_a & 0xFF) as f32 / 255.0) * 0.7 + ((id_b & 0xFF) as f32 / 255.0) * 0.3;
            let p_warm = (((id_a >> 8) & 0xFF) as f32 / 255.0) - 0.5;

            let ao = 0.52 + 0.48 * pebble_h;
            let base_l = 168.0 + (p_rnd - 0.5) * 52.0 + rake * 12.0 + (grain - 0.5) * 10.0;

            let rc = (base_l * 1.07 + p_warm * 16.0) * ao;
            let gc = (base_l * 0.98 + p_warm * 8.0) * ao;
            let bc = (base_l * 0.82 - p_warm * 10.0) * ao;

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = pebble_h * 0.85 + rake + grain * 0.06;
            r[idx] = (0.86 - pebble_h * 0.12).clamp(0.68, 0.95);
        }
    }

    finalize_from_height("gravel", size, size, alb, &h, &r, 3.2)
}

/// 5. `"concrete"` (512x512, pit wall / barrier / paddock concrete with form seams & pores).
fn gen_concrete(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let cloud = fbm_tiled(u, v, 4, 4, 601);
            let fine = value_noise_tiled(u, v, 128, 128, 613);
            let grit = hash2_f32(x as i32, y as i32, 619);
            let (f1, _, _) = worley_tiled(u, v, 40, 40, 0.9, 631);
            let pit_pore = if f1 < 0.09 { (0.09 - f1) / 0.09 } else { 0.0 };

            // Subtle expansion/formwork joint at u=0.5 and v=0.5
            let jx = 1.0 - smoothstep(0.0, 0.006, (u - 0.5).abs());
            let jy = 1.0 - smoothstep(0.0, 0.005, (v - 0.5).abs());
            let joint = jx.max(jy * 0.6);

            // Slight vertical weathering stain
            let stain = fbm_tiled(u * 2.0, v * 0.5, 4, 3, 643);

            let lum = 166.0 + (cloud - 0.5) * 26.0 + (fine - 0.5) * 14.0 + (grit - 0.5) * 8.0
                - pit_pore * 28.0
                - joint * 42.0
                - (1.0 - stain) * 10.0;

            alb[idx * 4] = clamp_u8(lum * 1.01);
            alb[idx * 4 + 1] = clamp_u8(lum * 1.00);
            alb[idx * 4 + 2] = clamp_u8(lum * 0.97);
            alb[idx * 4 + 3] = 255;

            h[idx] = fine * 0.25 + cloud * 0.15 - pit_pore * 0.55 - joint * 0.80 + grit * 0.05;
            r[idx] = (0.83 + pit_pore * 0.08 - cloud * 0.06).clamp(0.70, 0.95);
        }
    }

    finalize_from_height("concrete", size, size, alb, &h, &r, 2.0)
}

/// 6. `"kerb"` (512x512, Italian Misano/Mugello red/white kerb blocks;
/// `u` along the track 1 tile = 2 m with alternating red/white, `v` across, raised ridges in normal map).
fn gen_kerb(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            // 1 tile = 2 m along u: two 1.0 m painted blocks (0..0.5 red, 0.5..1.0 white),
            // each subdivided into 2 concrete slabs (4 slabs per 2 m = 0.5 m rumble ridges!)
            let is_red = u < 0.5;
            let slab_u = (u * 4.0).fract(); // 4 raised rumble teeth per 2 m tile
            let paint_joint = 1.0 - smoothstep(0.0, 0.012, (u - 0.5).abs().min(u.min(1.0 - u)));
            let slab_groove = 1.0 - smoothstep(0.0, 0.035, slab_u.min(1.0 - slab_u));

            // Asymmetric sawtooth/stepped kerb ridge across u + bevel at trackside/outer edges (v near 0 or 1)
            let tooth = smoothstep(0.03, 0.22, slab_u) * (1.0 - 0.38 * smoothstep(0.25, 0.96, slab_u));
            let v_bevel = smoothstep(0.0, 0.06, v) * smoothstep(0.0, 0.06, 1.0 - v);

            // Concrete grain + tyre rubber scuff marks along trackside half (v in 0.1..0.55)
            let grain = value_noise_tiled(u, v, 128, 128, 701);
            let wear = fbm_tiled(u, v, 8, 4, 709);
            let scuff_band = smoothstep(0.05, 0.22, v) * (1.0 - smoothstep(0.45, 0.78, v));
            let tyre_scuff = (wear * scuff_band * 0.55 - 0.12).clamp(0.0, 0.45);

            // Italian green accent lip on outer edge (v > 0.90) subtle detail or pure red/white kerb:
            // Prompt specifies: "Italian red/white kerb blocks; u along the track 1 tile = 2 m with alternating red/white, v across, slightly raised ridges in the normal map"
            let (mut rc, mut gc, mut bc) = if is_red {
                (206.0, 28.0, 30.0)
            } else {
                (236.0, 235.0, 230.0)
            };

            // Paint chipping / concrete showing in deep grooves
            let groove_mix = (slab_groove * 0.65 + paint_joint * 0.35).clamp(0.0, 1.0);
            rc = rc * (1.0 - groove_mix) + 125.0 * groove_mix;
            gc = gc * (1.0 - groove_mix) + 124.0 * groove_mix;
            bc = bc * (1.0 - groove_mix) + 120.0 * groove_mix;

            // Apply grain & dark rubber marks from MotoGP slicks clipping the apex
            let grit = (grain - 0.5) * 16.0;
            rc = (rc + grit) * (1.0 - tyre_scuff * 0.72);
            gc = (gc + grit) * (1.0 - tyre_scuff * 0.72);
            bc = (bc + grit) * (1.0 - tyre_scuff * 0.72);

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = (tooth * 0.85 - slab_groove * 0.45) * v_bevel + grain * 0.08;
            r[idx] = (0.52 + groove_mix * 0.32 + tyre_scuff * 0.22 + (grain - 0.5) * 0.08).clamp(0.38, 0.90);
        }
    }

    finalize_from_height("kerb", size, size, alb, &h, &r, 4.2)
}

/// 7. `"paint_green"` (512x512, FIA/FIM green-painted anti-slip asphalt runoff outside kerbs).
fn gen_paint_green(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            // Underlying tarmac aggregate + anti-slip silica sand grit in acrylic circuit paint
            let agg1 = value_noise_tiled(u, v, 128, 128, 801);
            let agg2 = value_noise_tiled(u, v, 64, 64, 811);
            let wear = fbm_tiled(u, v, 6, 4, 821);
            let micro = hash2_f32(x as i32, y as i32, 829);

            let agg = agg1 * 0.6 + agg2 * 0.4;
            // Subtle worn spots where dark asphalt peeks slightly through peaks
            let asphalt_peek = smoothstep(0.76, 0.95, agg * 0.6 + wear * 0.5) * 0.25;

            // FIM circuit runoff vibrant turf-green paint
            let mut rc = 22.0 + agg * 18.0 + (wear - 0.5) * 10.0 + (micro - 0.5) * 8.0;
            let mut gc = 128.0 + agg * 26.0 + (wear - 0.5) * 16.0 + (micro - 0.5) * 10.0;
            let mut bc = 58.0 + agg * 16.0 + (wear - 0.5) * 10.0 + (micro - 0.5) * 8.0;

            rc = rc * (1.0 - asphalt_peek) + 68.0 * asphalt_peek;
            gc = gc * (1.0 - asphalt_peek) + 70.0 * asphalt_peek;
            bc = bc * (1.0 - asphalt_peek) + 72.0 * asphalt_peek;

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = agg * 0.55 + micro * 0.15;
            r[idx] = (0.56 + asphalt_peek * 0.28 + (agg - 0.5) * 0.10).clamp(0.42, 0.88);
        }
    }

    finalize_from_height("paint_green", size, size, alb, &h, &r, 2.2)
}

/// 8. `"carbon"` (256x256, 2x2 twill carbon-fibre weave with anisotropic tow sheen & resin depth).
fn gen_carbon(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    // 16x16 tows across tile (each tow = 16 px wide; 2x2 twill period = 4 tows = 64 px, exact divisor of 256)
    let tows = 32.0_f32;

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let tx = u * tows;
            let ty = v * tows;
            let ix = tx.floor() as i32;
            let iy = ty.floor() as i32;
            let fx = tx - tx.floor();
            let fy = ty - ty.floor();

            // 2x2 twill rule: (ix + iy) mod 4 < 2 => warp (horizontal tow) on top; else weft (vertical tow) on top
            let phase = (ix + iy).rem_euclid(4);
            let is_warp = phase < 2;

            // Cross-tow crown profile + longitudinal crimp curve where tow dives under
            let (across, along_sub) = if is_warp {
                let sub = (if phase == 0 { fx } else { 1.0 + fx }) * 0.5; // 0..1 across the 2-tow span
                (fy, sub)
            } else {
                // For vertical weft, along-tow coordinate depends on `(ix + iy) mod 4` in `{2, 3}`
                let sub = (if phase == 2 { fy } else { 1.0 + fy }) * 0.5;
                (fx, sub)
            };

            let crown_across = (across * std::f32::consts::PI).sin().powf(0.55);
            let crimp_along = (along_sub * std::f32::consts::PI).sin().powf(0.45);
            let tow_height = crown_across * (0.55 + 0.45 * crimp_along);

            // Micro filament striations along the tow direction
            let filament = if is_warp {
                ((fy * 28.0).sin() * 0.5 + 0.5) * 0.14
            } else {
                ((fx * 28.0).sin() * 0.5 + 0.5) * 0.14
            };

            // Warp vs weft anisotropic reflectance contrast (gives classic diagonal twill stepped blocks!)
            let dir_tint = if is_warp { 1.18 } else { 0.82 };
            let lum = (18.0 + tow_height * 46.0 * dir_tint + filament * 10.0).clamp(10.0, 92.0);

            alb[idx * 4] = clamp_u8(lum * 0.99);
            alb[idx * 4 + 1] = clamp_u8(lum * 1.00);
            alb[idx * 4 + 2] = clamp_u8(lum * 1.04);
            alb[idx * 4 + 3] = 255;

            // Clear-coated resin leaves subtle wave over tows
            h[idx] = tow_height * 0.35 + filament * 0.05;
            r[idx] = (0.20 + (1.0 - tow_height) * 0.14).clamp(0.16, 0.38);
        }
    }

    finalize_from_height("carbon", size, size, alb, &h, &r, 1.8)
}

/// 9. `"leaves"` (512x512, alpha-cutout twig & leaf cluster atlas for broadleaf, cypress, and umbrella pine).
/// UV layout: dense natural spray of overlapping leaves covering `[0..1] x [0..1]` with organic alpha > 0.5 silhouettes
/// and transparent gaps around edges so `MaterialKind::Cutout` cards look lush and airy.
fn gen_leaves(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.38_f32; n * n];

    // Pre-generate ~56 overlapping leaf blades arranged on a branching twig spray inside [0.06..0.94]^2
    struct Leaf {
        cx: f32,
        cy: f32,
        ca: f32,
        sa: f32,
        len: f32,
        wid: f32,
        hue: f32,
        val: f32,
    }

    let mut leaves = Vec::with_capacity(60);
    for i in 0..56_u32 {
        let h1 = hash2_f32(i as i32, 17, 901);
        let h2 = hash2_f32(i as i32, 31, 907);
        let h3 = hash2_f32(i as i32, 47, 911);
        let h4 = hash2_f32(i as i32, 61, 919);

        // Radial spray from bottom-center (0.5, 0.10) fanning outward like a real leafy bough
        let t = 0.12 + 0.78 * ((i as f32 + 0.5) / 56.0).sqrt();
        let spread_angle = (h1 - 0.5) * 2.55; // fan +/- ~73 deg around +v
        let cx = 0.5 + spread_angle.sin() * t * 0.52 + (h2 - 0.5) * 0.10;
        let cy = 0.10 + spread_angle.cos().abs() * t * 0.78 + (h3 - 0.5) * 0.08;
        let leaf_ang = spread_angle + (h4 - 0.5) * 0.85;
        let (sa, ca) = leaf_ang.sin_cos();

        leaves.push(Leaf {
            cx: cx.clamp(0.12, 0.88),
            cy: cy.clamp(0.12, 0.88),
            ca,
            sa,
            len: 0.095 + h2 * 0.065,
            wid: 0.042 + h3 * 0.026,
            hue: h1,
            val: 0.78 + h4 * 0.42,
        });
    }

    for y in 0..n {
        let v = (y as f32 + 0.5) / size as f32;
        for x in 0..n {
            let u = (x as f32 + 0.5) / size as f32;
            let idx = y * n + x;

            let mut alpha = 0_u8;
            let mut best_r = 46.0_f32;
            let mut best_g = 86.0_f32;
            let mut best_b = 34.0_f32;
            let mut best_h = 0.0_f32;
            let mut best_rough = 0.55_f32;

            // Central woody twig stem from (0.5, 0.04) to (0.5, 0.68)
            let stem_w = 0.012 * (1.0 - v * 0.8).max(0.2);
            let stem_x = 0.5 + (v * 9.0).sin() * 0.012;
            if v >= 0.04 && v <= 0.68 && (u - stem_x).abs() < stem_w {
                alpha = 255;
                best_r = 88.0;
                best_g = 68.0;
                best_b = 46.0;
                best_h = 0.35;
                best_rough = 0.78;
            }

            // Evaluate overlapping leaves (painter's order)
            for lf in &leaves {
                let dx = u - lf.cx;
                let dy = v - lf.cy;
                if dx * dx + dy * dy > (lf.len * 1.15) * (lf.len * 1.15) {
                    continue;
                }
                // Local leaf frame: ly along midrib (-1..+1), lx across width (-1..+1)
                let ly = (dx * lf.sa + dy * lf.ca) / lf.len;
                if !(-1.0..=1.0).contains(&ly) {
                    continue;
                }
                let lx = (dx * lf.ca - dy * lf.sa) / lf.wid;

                // Pointed ovate/oak-chestnut serrated leaf envelope
                let taper = (1.0 - ly * ly).max(0.0).sqrt() * (1.0 - 0.22 * ly);
                let serration = 1.0 + 0.09 * (ly * 22.0).sin();
                let max_w = taper * serration;
                let ax = lx.abs();
                if ax <= max_w {
                    alpha = 255;
                    let midrib = (-ax * 16.0).exp();
                    let vein = ((ly * 18.0 - ax * 9.0).cos().abs()).powf(8.0) * 0.35;
                    let dome = (1.0 - (ax / max_w.max(1e-4)).powi(2)).sqrt();

                    best_r = (52.0 + lf.hue * 28.0 + midrib * 22.0 + vein * 14.0) * lf.val;
                    best_g = (96.0 + lf.hue * 32.0 + midrib * 24.0 + vein * 16.0) * lf.val;
                    best_b = (36.0 + lf.hue * 14.0 + midrib * 10.0) * lf.val;
                    best_h = 0.25 + dome * 0.55 - midrib * 0.15 + vein * 0.08;
                    best_rough = (0.44 + (1.0 - dome) * 0.14).clamp(0.35, 0.68);
                }
            }

            alb[idx * 4] = clamp_u8(best_r);
            alb[idx * 4 + 1] = clamp_u8(best_g);
            alb[idx * 4 + 2] = clamp_u8(best_b);
            alb[idx * 4 + 3] = alpha;
            h[idx] = best_h;
            r[idx] = best_rough;
        }
    }

    finalize_from_height("leaves", size, size, alb, &h, &r, 2.5)
}

/// 10. `"bark"` (512x512, fissured Mediterranean oak / pine tree bark, `u` wraps around trunk, `v` along trunk).
fn gen_bark(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            // Vertical bark ridges warped by low-frequency noise
            let warp = grad_noise_tiled(u, v, 6, 4, 1001) * 0.05 + grad_noise_tiled(u, v, 16, 8, 1009) * 0.02;
            let ridge_raw = grad_noise_tiled(u + warp, v, 24, 4, 1013) * 0.5 + 0.5;
            let plate = worley_tiled(u + warp * 0.5, v, 16, 6, 0.85, 1021).0;
            let fine = value_noise_tiled(u, v, 128, 64, 1031);
            let lichen = fbm_tiled(u, v, 8, 3, 1039);

            let ridge = smoothstep(0.24, 0.72, ridge_raw) * (1.0 - smoothstep(0.65, 0.95, plate) * 0.45);
            let fissure = 1.0 - ridge;

            // Warm grey-brown outer bark plates + dark reddish-brown deep fissures + occasional pale lichen
            let lich_mask = smoothstep(0.72, 0.88, lichen) * ridge * 0.35;

            let mut rc = 112.0 * ridge + 52.0 * fissure + (fine - 0.5) * 16.0;
            let mut gc = 94.0 * ridge + 38.0 * fissure + (fine - 0.5) * 14.0;
            let mut bc = 76.0 * ridge + 28.0 * fissure + (fine - 0.5) * 12.0;

            rc = rc * (1.0 - lich_mask) + 148.0 * lich_mask;
            gc = gc * (1.0 - lich_mask) + 154.0 * lich_mask;
            bc = bc * (1.0 - lich_mask) + 132.0 * lich_mask;

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = ridge * 0.85 + fine * 0.15;
            r[idx] = (0.86 + fissure * 0.08).clamp(0.76, 0.96);
        }
    }

    finalize_from_height("bark", size, size, alb, &h, &r, 3.8)
}

/// 11. `"tyre_wall"` (512x512, stacked staggered black/painted safety barrier tyres).
fn gen_tyre_wall(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    // 4 horizontal courses of stacked tyres per tile, 3 columns across u (staggered brick-bond)
    let cols = 3.0_f32;
    let rows = 4.0_f32;

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let row_idx = (v * rows).floor() as i32;
            let fy = (v * rows).fract();
            let u_shift = if row_idx & 1 == 1 { 0.5 / cols } else { 0.0 };
            let fx = ((u + u_shift) * cols).fract();
            let col_idx = (((u + u_shift) * cols).floor() as i32).rem_euclid(cols as i32);

            // Side-on view of stacked horizontal tyres: rounded rubber tread barrel!
            let dy = (fy - 0.5) * 2.0; // -1..1 vertically across one tyre thickness
            let dx = (fx - 0.5) * 2.0; // -1..1 horizontally across one tyre diameter

            let barrel_y = (1.0 - (dy * 1.04).clamp(-1.0, 1.0).powi(2)).sqrt();
            let barrel_x = (1.0 - (dx * 1.03).clamp(-1.0, 1.0).powi(2)).sqrt();
            let tyre_mask = smoothstep(0.0, 0.15, barrel_y * barrel_x);

            // Tread circumferential grooves (horizontal lines across side-on stacked tyre)
            let tread_groove = ((dy * std::f32::consts::PI * 3.0).cos().abs()).powf(0.4);
            let sipes = ((fx * std::f32::consts::TAU * 12.0 + dy * 2.5).sin().abs()).powf(0.5) * 0.15;
            let scuff = fbm_tiled(u, v, 8, 3, 1103);

            // Occasional red or white painted barrier column (classic circuit tyre wall look), mostly black rubber
            let cell_h = hash2(col_idx, 0, 1117) % 5;
            let (base_r, base_g, base_b) = match cell_h {
                0 => (182.0, 34.0, 34.0),   // red painted tyre stack
                1 => (212.0, 212.0, 208.0), // white painted tyre stack
                _ => (42.0, 44.0, 48.0),    // raw black rubber tyre stack
            };

            // Paint wears off slightly on edges/grooves exposing dark rubber
            let paint_mask = if cell_h <= 1 {
                (barrel_x * barrel_y * (0.7 + 0.3 * scuff)).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let rubber_l = (36.0 + tread_groove * 14.0 + sipes * 10.0 + (scuff - 0.5) * 10.0) * (0.35 + 0.65 * barrel_x * barrel_y);
            let rc = (rubber_l * (1.0 - paint_mask) + base_r * (0.5 + 0.5 * barrel_x * barrel_y) * paint_mask) * tyre_mask + 12.0 * (1.0 - tyre_mask);
            let gc = (rubber_l * (1.0 - paint_mask) + base_g * (0.5 + 0.5 * barrel_x * barrel_y) * paint_mask) * tyre_mask + 12.0 * (1.0 - tyre_mask);
            let bc = (rubber_l * (1.0 - paint_mask) + base_b * (0.5 + 0.5 * barrel_x * barrel_y) * paint_mask) * tyre_mask + 13.0 * (1.0 - tyre_mask);

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = (barrel_x * barrel_y * (0.85 + 0.15 * tread_groove - sipes * 0.2)) * tyre_mask;
            r[idx] = (0.85 - paint_mask * 0.22).clamp(0.55, 0.94);
        }
    }

    finalize_from_height("tyre_wall", size, size, alb, &h, &r, 4.5)
}

/// 12. `"air_fence"` (512x512, FIM Alpina/Airfence blue & white padded vinyl modules with heavy stitching & creases).
fn gen_air_fence(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    // 2 padded air-cushion modules per tile horizontally (alternating royal blue & crisp white)
    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let is_blue = u < 0.5;
            let mu = (u * 2.0).fract(); // 0..1 within one cushion bag

            // Inflated pillow bulge
            let px = (1.0 - ((mu - 0.5) * 1.96).clamp(-1.0, 1.0).powi(4)).sqrt();
            let py = (1.0 - ((v - 0.5) * 1.94).clamp(-1.0, 1.0).powi(4)).sqrt();
            let pillow = px * py;

            // Welded seam & double stitching around perimeter of each air module + horizontal baffle strap
            let edge_dist = mu.min(1.0 - mu).min(v.min(1.0 - v));
            let seam = 1.0 - smoothstep(0.015, 0.045, edge_dist);
            let baffle = 1.0 - smoothstep(0.008, 0.025, (v - 0.5).abs());

            // Dashed white/dark heavy thread stitch marks along `edge_dist ~ 0.032` and `v ~ 0.5`
            let stitch_ring = 1.0 - smoothstep(0.0, 0.005, (edge_dist - 0.032).abs());
            let stitch_dash = if ((u * 64.0 + v * 64.0).fract()) < 0.55 { 1.0 } else { 0.0 };
            let stitch = (stitch_ring + (1.0 - smoothstep(0.0, 0.004, (v - 0.515).abs()))) * stitch_dash;

            // Vinyl tarp weave + tension wrinkles near corners
            let weave = ((u * 256.0 * std::f32::consts::TAU).sin() * (v * 256.0 * std::f32::consts::TAU).sin()) * 0.04;
            let wrinkle = grad_noise_tiled(u, v, 16, 8, 1201) * (1.0 - pillow) * 0.25;
            let scuff = fbm_tiled(u, v, 6, 3, 1213);

            let (mut rc, mut gc, mut bc) = if is_blue {
                (18.0, 84.0, 188.0) // FIM Airfence blue
            } else {
                (234.0, 236.0, 240.0) // Crisp vinyl white
            };

            let shade = 0.72 + 0.28 * pillow + wrinkle * 0.3 - seam * 0.22 - baffle * 0.14 - (1.0 - scuff) * 0.08;
            rc *= shade;
            gc *= shade;
            bc *= shade;

            // High-contrast heavy thread stitches
            if stitch > 0.3 {
                let st_col = if is_blue { 225.0 } else { 60.0 };
                let s = (stitch * 0.75).clamp(0.0, 1.0);
                rc = rc * (1.0 - s) + st_col * s;
                gc = gc * (1.0 - s) + st_col * s;
                bc = bc * (1.0 - s) + st_col * s;
            }

            alb[idx * 4] = clamp_u8(rc);
            alb[idx * 4 + 1] = clamp_u8(gc);
            alb[idx * 4 + 2] = clamp_u8(bc);
            alb[idx * 4 + 3] = 255;

            h[idx] = pillow * 0.85 + wrinkle - seam * 0.35 - baffle * 0.22 + weave + stitch * 0.08;
            // Heavy PVC tarp has semi-gloss sheen (~0.36..0.52 roughness)
            r[idx] = (0.38 + seam * 0.18 + (1.0 - scuff) * 0.10).clamp(0.30, 0.68);
        }
    }

    finalize_from_height("air_fence", size, size, alb, &h, &r, 3.6)
}

/// 13. `"crowd"` (512x512, grandstand MotoGP crowd far texture: tiered benches packed with spectators,
/// VR46 fluo yellow / Ducati redflags & caps, skin tones, shirts, aisle steps).
fn gen_crowd(size: u32) -> TextureSet {
    let n = size as usize;
    let mut alb = vec![0_u8; n * n * 4];
    let mut h = vec![0.0_f32; n * n];
    let mut r = vec![0.0_f32; n * n];

    // 16 rows of grandstand tiers, ~36 spectator slots per row + concrete stair aisle at u ~ 0.48..0.52
    let rows = 16.0_f32;
    let cols = 36.0_f32;

    const SHIRT_PALETTE: [[f32; 3]; 10] = [
        [218.0, 22.0, 28.0],   // Ducati red fan shirt
        [226.0, 238.0, 12.0],  // VR46 fluo yellow fan shirt
        [236.0, 238.0, 242.0], // White tee
        [24.0, 68.0, 172.0],   // Yamaha blue
        [255.0, 96.0, 10.0],   // KTM orange
        [32.0, 34.0, 40.0],    // Black MotoGP tee
        [46.0, 128.0, 212.0],  // Light blue
        [196.0, 28.0, 36.0],   // Crimson Ducati flag
        [220.0, 232.0, 16.0],  // Rossi yellow cap/flag
        [72.0, 78.0, 88.0],    // Charcoal
    ];

    for y in 0..n {
        let v = y as f32 / size as f32;
        for x in 0..n {
            let u = x as f32 / size as f32;
            let idx = y * n + x;

            let ry = (v * rows).floor() as i32;
            let fy = (v * rows).fract(); // 0 = bottom of tier, 1 = top of tier

            // Narrow concrete stairway aisle once per tile
            let is_aisle = (u - 0.5).abs() < 0.022;
            if is_aisle {
                let step_shade = 0.78 + 0.22 * smoothstep(0.0, 0.25, fy);
                let c = 152.0 * step_shade;
                alb[idx * 4] = clamp_u8(c);
                alb[idx * 4 + 1] = clamp_u8(c * 0.99);
                alb[idx * 4 + 2] = clamp_u8(c * 0.96);
                alb[idx * 4 + 3] = 255;
                h[idx] = fy * 0.3;
                r[idx] = 0.85;
                continue;
            }

            let row_shift = ((ry & 1) as f32) * 0.5 / cols;
            let cx = (((u + row_shift) * cols).floor() as i32).rem_euclid(cols as i32);
            let fx = ((u + row_shift) * cols).fract();

            let person_h = hash2(cx, ry, 1301);
            let empty_seat = (person_h & 0xFF) < 22; // ~8% empty grandstand seats for realism

            if empty_seat {
                // Blue/grey plastic stadium bucket seat + concrete riser
                let seat = smoothstep(0.15, 0.75, fy);
                alb[idx * 4] = clamp_u8(54.0 + seat * 18.0);
                alb[idx * 4 + 1] = clamp_u8(72.0 + seat * 28.0);
                alb[idx * 4 + 2] = clamp_u8(108.0 + seat * 44.0);
                alb[idx * 4 + 3] = 255;
                h[idx] = seat * 0.35;
                r[idx] = 0.65;
                continue;
            }

            let jitter_x = (((person_h >> 8) & 0xFF) as f32 / 255.0 - 0.5) * 0.24;
            let px = fx - 0.5 - jitter_x; // -0.5..0.5

            // Torso ellipse in lower 62% of tier (`fy in 0.05..0.64`), head/cap in upper (`fy in 0.60..0.92`)
            let in_shoulders = (px / 0.44).powi(2) + ((fy - 0.30) / 0.36).powi(2) <= 1.0;
            let in_head = (px / 0.21).powi(2) + ((fy - 0.74) / 0.20).powi(2) <= 1.0;

            let shirt = SHIRT_PALETTE[((person_h >> 16) as usize) % SHIRT_PALETTE.len()];
            let has_cap = ((person_h >> 20) & 3) != 0;
            let cap_col = SHIRT_PALETTE[((person_h >> 22) as usize) % SHIRT_PALETTE.len()];

            if in_head {
                let dome = (1.0 - ((px / 0.21).powi(2) + ((fy - 0.74) / 0.20).powi(2)).clamp(0.0, 1.0)).sqrt();
                if has_cap && fy > 0.72 {
                    alb[idx * 4] = clamp_u8(cap_col[0] * (0.65 + 0.35 * dome));
                    alb[idx * 4 + 1] = clamp_u8(cap_col[1] * (0.65 + 0.35 * dome));
                    alb[idx * 4 + 2] = clamp_u8(cap_col[2] * (0.65 + 0.35 * dome));
                } else {
                    // Warm sunlit skin / hair
                    let hair = fy > 0.78 && !has_cap;
                    let (sr, sg, sb) = if hair { (54.0, 42.0, 34.0) } else { (208.0, 162.0, 134.0) };
                    alb[idx * 4] = clamp_u8(sr * (0.65 + 0.35 * dome));
                    alb[idx * 4 + 1] = clamp_u8(sg * (0.65 + 0.35 * dome));
                    alb[idx * 4 + 2] = clamp_u8(sb * (0.65 + 0.35 * dome));
                }
                alb[idx * 4 + 3] = 255;
                h[idx] = 0.55 + dome * 0.45;
                r[idx] = 0.72;
            } else if in_shoulders {
                let dome = (1.0 - ((px / 0.44).powi(2) + ((fy - 0.30) / 0.36).powi(2)).clamp(0.0, 1.0)).sqrt();
                alb[idx * 4] = clamp_u8(shirt[0] * (0.55 + 0.45 * dome));
                alb[idx * 4 + 1] = clamp_u8(shirt[1] * (0.55 + 0.45 * dome));
                alb[idx * 4 + 2] = clamp_u8(shirt[2] * (0.55 + 0.45 * dome));
                alb[idx * 4 + 3] = 255;
                h[idx] = 0.35 + dome * 0.50;
                r[idx] = 0.78;
            } else {
                // Dark shadowed gap between spectators
                alb[idx * 4] = 28;
                alb[idx * 4 + 1] = 30;
                alb[idx * 4 + 2] = 36;
                alb[idx * 4 + 3] = 255;
                h[idx] = 0.05;
                r[idx] = 0.90;
            }
        }
    }

    finalize_from_height("crowd", size, size, alb, &h, &r, 2.8)
}

/// Generate all 13 named tileable PBR texture sets required by the renderer.
pub fn generate_all_textures() -> Vec<TextureSet> {
    let (asphalt, asphalt_rubber) = gen_asphalt_pair(2048);
    vec![
        asphalt,
        asphalt_rubber,
        gen_grass(512),
        gen_gravel(512),
        gen_concrete(512),
        gen_kerb(512),
        gen_paint_green(512),
        carbon_texture(),
        leaves_texture(),
        bark_texture(),
        gen_tyre_wall(512),
        gen_air_fence(512),
        gen_crowd(512),
    ]
}
