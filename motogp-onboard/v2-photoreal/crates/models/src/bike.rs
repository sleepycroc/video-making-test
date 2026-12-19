use crate::geom::MeshBuilder;
use crate::materials::{
    build_race_number_quads, mat_carbon, mat_carbon_brake, mat_dark_anodized_alu, mat_emissive_led, mat_ohlins_gold,
    mat_paint, mat_plastic_dark, mat_rubber_tyre, mat_satin_paint, mat_steel_chrome, mat_titanium_exhaust,
    mat_windscreen_glass, team_palette,
};
use crate::math::{v3, Vec3};
use crate::textures::carbon_texture;
use common::{Mesh, Team};
use std::f32::consts::TAU;

pub const WHEELBASE: f32 = 1.45;
const REAR_R: f32 = 0.33;
const FRONT_R: f32 = 0.30;

/// Fairing cross-sections: (x, z_bottom, z_top, half_width).
const BODY: [(f32, f32, f32, f32); 14] = [
    (1.82, 0.75, 0.79, 0.02),
    (1.74, 0.66, 0.92, 0.13),
    (1.62, 0.64, 1.01, 0.23),
    (1.48, 0.63, 1.05, 0.29),
    (1.33, 0.42, 1.02, 0.33),
    (1.15, 0.30, 0.99, 0.32),
    (0.95, 0.30, 0.96, 0.29),
    (0.78, 0.33, 0.93, 0.25),
    (0.62, 0.44, 0.89, 0.19),
    (0.44, 0.54, 0.86, 0.15),
    (0.24, 0.60, 0.88, 0.13),
    (0.04, 0.65, 0.90, 0.11),
    (-0.13, 0.71, 0.91, 0.07),
    (-0.23, 0.77, 0.89, 0.015),
];

fn superellipse_ring(x: f32, zb: f32, zt: f32, hw: f32, segs: usize) -> Vec<Vec3> {
    let mid = (zb + zt) * 0.5;
    let hh = (zt - zb) * 0.5;
    let p = 2.0 / 3.2;
    (0..segs)
        .map(|i| {
            let a = i as f32 / segs as f32 * TAU;
            let (s, c) = a.sin_cos();
            let y = hw * c.signum() * c.abs().powf(p);
            let z = mid + hh * s.signum() * s.abs().powf(p);
            v3(x, y, z)
        })
        .collect()
}

fn wheel(b: &mut MeshBuilder, axle: Vec3, r: f32, w: f32, rim: [f32; 4], front: bool) {
    b.begin_material(mat_rubber_tyre("tyre"));
    let h = w * 0.5;
    let profile = [
        (-h * 0.82, 0.222),
        (-h, r - 0.07),
        (-h * 0.9, r - 0.035),
        (-h * 0.62, r - 0.012),
        (-h * 0.3, r - 0.003),
        (0.0, r),
        (h * 0.3, r - 0.003),
        (h * 0.62, r - 0.012),
        (h * 0.9, r - 0.035),
        (h, r - 0.07),
        (h * 0.82, 0.222),
    ];
    let shifted: Vec<(f32, f32)> = profile.iter().map(|&(a, rr)| (a, rr)).collect();
    b.add_lathe(axle, v3(0.0, 1.0, 0.0), &shifted, 40);
    b.begin_material(mat_satin_paint("rim", rim));
    b.add_frustum(axle - v3(0.0, h * 0.8, 0.0), axle + v3(0.0, h * 0.8, 0.0), 0.222, 0.222, 32, true, true);
    b.begin_material(mat_dark_anodized_alu("hub"));
    b.add_frustum(axle - v3(0.0, h * 1.05, 0.0), axle + v3(0.0, h * 1.05, 0.0), 0.045, 0.045, 16, true, true);
    if front {
        b.begin_material(mat_carbon_brake("front_disc"));
        for side in [-1.0f32, 1.0] {
            let c = axle + v3(0.0, side * 0.085, 0.0);
            b.add_frustum(c - v3(0.0, 0.005, 0.0), c + v3(0.0, 0.005, 0.0), 0.17, 0.17, 36, true, true);
        }
        b.begin_material(mat_plastic_dark("caliper"));
        for side in [-1.0f32, 1.0] {
            b.add_chamfer_box(axle + v3(-0.13, side * 0.085, 0.07), v3(0.035, 0.022, 0.06), 0.008);
        }
    } else {
        b.begin_material(mat_steel_chrome("rear_disc"));
        let c = axle + v3(0.0, -0.075, 0.0);
        b.add_frustum(c - v3(0.0, 0.003, 0.0), c + v3(0.0, 0.003, 0.0), 0.11, 0.11, 28, true, true);
    }
}

pub fn build_bike(team: Team, number: u32) -> Mesh {
    let pal = team_palette(team);
    let mut b = MeshBuilder::with_capacity(14_000, 48_000);
    let rear_axle = v3(0.0, 0.0, REAR_R);
    let front_axle = v3(WHEELBASE, 0.0, FRONT_R);
    wheel(&mut b, rear_axle, REAR_R, 0.20, pal.dark, false);
    wheel(&mut b, front_axle, FRONT_R, 0.125, pal.dark, true);

    let rake = 24.5f32.to_radians();
    let fork_dir = v3(-rake.sin(), 0.0, rake.cos());
    for side in [-1.0f32, 1.0] {
        let base = front_axle + v3(0.0, side * 0.105, 0.0);
        b.begin_material(mat_plastic_dark("fork_lower"));
        b.add_frustum(base, base + fork_dir * 0.34, 0.034, 0.034, 16, true, true);
        b.begin_material(mat_ohlins_gold("fork_upper"));
        b.add_frustum(base + fork_dir * 0.32, base + fork_dir * 0.66, 0.027, 0.027, 16, true, true);
    }
    b.begin_material(mat_dark_anodized_alu("swingarm"));
    let pivot = v3(0.56, 0.0, 0.47);
    for side in [-1.0f32, 1.0] {
        let a = pivot + v3(0.0, side * 0.115, 0.0);
        let c = rear_axle + v3(0.0, side * 0.115, 0.0);
        let mid = (a + c) * 0.5;
        let along = (a - c) * 0.5;
        let up = along.cross(v3(0.0, 1.0, 0.0)).normalize() * 0.045;
        b.add_oriented_box(mid, along, v3(0.0, 0.022, 0.0), up);
    }
    b.begin_material(mat_plastic_dark("chain"));
    b.add_oriented_box(v3(0.31, 0.13, 0.40), v3(0.31, 0.0, 0.035), v3(0.0, 0.006, 0.0), v3(0.0, 0.0, 0.012));
    b.begin_material(mat_titanium_exhaust("exhaust", 0.6));
    b.add_frustum(v3(0.5, -0.08, 0.42), v3(-0.16, -0.07, 0.64), 0.048, 0.062, 20, true, false);
    b.begin_material(mat_plastic_dark("exhaust_end"));
    b.add_frustum(v3(-0.16, -0.07, 0.64), v3(-0.18, -0.07, 0.65), 0.062, 0.05, 20, false, true);

    let rings: Vec<Vec<Vec3>> = BODY.iter().rev().map(|&(x, zb, zt, hw)| superellipse_ring(x, zb, zt, hw, 28)).collect();
    b.begin_material(mat_paint("fairing", pal.primary));
    b.add_smooth_grid(&rings, [1.0, 1.0], true, true);

    b.begin_material(mat_paint("livery", pal.secondary));
    for side in [-1.0f32, 1.0] {
        let y = side * 0.334;
        let quad = [v3(1.42, y, 0.64), v3(1.0, y * 0.97, 0.5), v3(1.0, y * 0.95, 0.78), v3(1.42, y * 0.92, 0.9)];
        if side > 0.0 {
            b.add_flat_quad(quad[0], quad[3], quad[2], quad[1], [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        } else {
            b.add_flat_quad(quad[0], quad[1], quad[2], quad[3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        }
    }
    b.begin_material(mat_paint("accent", pal.accent));
    for side in [-1.0f32, 1.0] {
        let y = side * 0.112;
        let q = [v3(0.30, y, 0.74), v3(-0.10, y * 0.65, 0.78), v3(-0.10, y * 0.65, 0.83), v3(0.30, y, 0.82)];
        if side > 0.0 {
            b.add_flat_quad(q[0], q[3], q[2], q[1], [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        } else {
            b.add_flat_quad(q[0], q[1], q[2], q[3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        }
    }
    b.begin_material(mat_paint("number", pal.number_fg));
    for side in [-1.0f32, 1.0] {
        let normal = v3(0.0, side, 0.0);
        let right = v3(-side, 0.0, 0.0);
        let center = v3(0.16, side * 0.137, 0.74);
        for q in build_race_number_quads(number, center, right, v3(0.0, 0.0, 1.0), normal, 0.16, 0.11) {
            b.add_flat_quad(q[0], q[1], q[2], q[3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        }
    }

    b.begin_material(mat_carbon("winglets", Some(carbon_texture())));
    for side in [-1.0f32, 1.0] {
        for (dz, out) in [(0.0f32, 0.10f32), (0.07, 0.08)] {
            b.add_oriented_box(
                v3(1.6, side * (0.27 + out * 0.5), 0.84 + dz),
                v3(0.07, 0.0, 0.01),
                v3(0.0, out * 0.5, 0.0),
                v3(0.0, 0.0, 0.006),
            );
        }
    }
    b.begin_material(mat_plastic_dark("seat"));
    b.add_chamfer_box(v3(0.36, 0.0, 0.875), v3(0.13, 0.12, 0.02), 0.012);
    b.begin_material(mat_emissive_led("tail_light", [255, 30, 20], 6.0));
    b.add_chamfer_box(v3(-0.205, 0.0, 0.83), v3(0.01, 0.03, 0.012), 0.003);

    b.begin_material(mat_windscreen_glass());
    let rows: Vec<Vec<Vec3>> = (0..6)
        .map(|i| {
            let t = i as f32 / 5.0;
            let x = 1.24 + t * 0.34;
            let top = 1.15 - 0.13 * t * t;
            (0..9)
                .map(|j| {
                    let u = j as f32 / 8.0 * 2.0 - 1.0;
                    let hw = 0.20 + 0.06 * t;
                    v3(x, u * hw, top - 0.09 * u * u)
                })
                .collect()
        })
        .collect();
    b.add_smooth_grid(&rows, [1.0, 1.0], false, false);
    b.finish()
}
