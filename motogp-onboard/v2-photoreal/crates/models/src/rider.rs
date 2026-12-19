use crate::geom::MeshBuilder;
use crate::materials::{build_race_number_quads, mat_leather, mat_paint, mat_plastic_dark, mat_visor_glass, team_palette};
use crate::math::{v3, Vec3};
use common::{Mesh, Team};
use std::f32::consts::TAU;

fn lerp(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Lofted body segment along a spine: `width(t)` across `side`, `depth(t)` across the
/// spine-normal in the plane of `side`.
fn loft(b: &mut MeshBuilder, spine: &[Vec3], side: Vec3, width: impl Fn(f32) -> f32, depth: impl Fn(f32) -> f32, rows: usize) {
    let segs = 18;
    let mut grid = Vec::with_capacity(rows + 1);
    for r in 0..=rows {
        let t = r as f32 / rows as f32;
        let f = t * (spine.len() - 1) as f32;
        let i = (f.floor() as usize).min(spine.len() - 2);
        let c = lerp(spine[i], spine[i + 1], f - i as f32);
        let tan = (spine[i + 1] - spine[i]).normalize();
        let up = tan.cross(side).normalize();
        let s = up.cross(tan).normalize();
        let (w, d) = (width(t) * 0.5, depth(t) * 0.5);
        let ring: Vec<Vec3> = (0..segs)
            .map(|k| {
                let a = k as f32 / segs as f32 * TAU;
                c + s * (w * a.cos()) + up * (d * a.sin())
            })
            .collect();
        grid.push(ring);
    }
    b.add_smooth_grid(&grid, [1.0, 1.0], true, false);
    let first = spine[0];
    let last = *spine.last().unwrap();
    b.add_ellipsoid(first, side * (width(0.0) * 0.5), (spine[1] - spine[0]).normalize() * 0.05, side.cross(spine[1] - spine[0]).normalize() * (depth(0.0) * 0.5), 6, 12);
    b.add_ellipsoid(last, side * (width(1.0) * 0.5), (last - spine[spine.len() - 2]).normalize() * 0.04, side.cross(last - spine[spine.len() - 2]).normalize() * (depth(1.0) * 0.5), 6, 12);
}

fn limb(b: &mut MeshBuilder, pts: &[Vec3], r0: f32, r1: f32) {
    b.add_spline_tube(pts, 10, 12, |t| r0 + (r1 - r0) * smooth(t), true);
}

/// Rider in the bike frame. `hang_off` +1 = body off to the right (-y), `tuck` 1 = flat on the tank.
pub fn build_rider(team: Team, number: u32, hang_off: f32, tuck: f32) -> Mesh {
    let pal = team_palette(team);
    let h = hang_off.clamp(-1.0, 1.0);
    let t = tuck.clamp(0.0, 1.0);
    let shift = -h * 0.22;
    let roll = h * 0.42;
    let side = v3(0.0, roll.cos(), -roll.sin());
    let mut b = MeshBuilder::with_capacity(6_000, 24_000);

    let hip = v3(0.38, shift, 0.95 - 0.06 * h.abs());
    let chest = lerp(v3(0.58, shift * 1.4, 1.22), v3(0.74, shift * 1.6, 1.08), t);
    let neck = lerp(v3(0.70, shift * 1.6, 1.36), v3(0.90, shift * 1.85, 1.12), t);
    let head = lerp(v3(0.76, shift * 1.7, 1.50), v3(1.00, shift * 2.0, 1.20), t);

    b.begin_material(mat_leather("suit_torso", pal.suit_primary));
    loft(&mut b, &[hip, lerp(hip, chest, 0.5) + v3(0.0, 0.0, 0.05 + 0.03 * t), chest, neck], side, |s| 0.33 + 0.1 * smooth(s), |s| 0.2 - 0.04 * s, 10);
    b.begin_material(mat_leather("suit_hump", pal.suit_secondary));
    let hump = lerp(chest, neck, 0.15) + (neck - hip).cross(side).normalize() * -0.11;
    let back_dir = (neck - hip).normalize();
    b.add_ellipsoid(hump, back_dir * 0.2, side * 0.12, back_dir.cross(side).normalize() * -0.085, 10, 16);

    for s in [-1.0f32, 1.0] {
        let inside = h.abs() > 0.05 && (s + h.signum()).abs() < 0.1;
        let hip_s = hip + side * (s * 0.12);
        let knee = if inside {
            v3(0.60, s * (0.34 + 0.18 * h.abs()) + shift * 0.4, 0.64 - 0.12 * h.abs())
        } else {
            v3(0.64, s * 0.21 + shift * 0.35, 0.74)
        };
        let ankle = v3(0.37, s * 0.2, 0.47);
        b.begin_material(mat_leather("thigh", pal.suit_primary));
        limb(&mut b, &[hip_s, lerp(hip_s, knee, 0.5) + v3(0.0, s * 0.02, 0.02), knee], 0.085, 0.06);
        b.begin_material(mat_leather("shin", pal.suit_secondary));
        limb(&mut b, &[knee, lerp(knee, ankle, 0.5), ankle], 0.058, 0.044);
        b.begin_material(mat_plastic_dark("boot"));
        b.add_ellipsoid(ankle + v3(0.06, 0.0, -0.035), v3(0.12, 0.0, 0.0), v3(0.0, 0.045, 0.0), v3(0.0, 0.0, 0.06), 6, 12);
        if inside {
            b.begin_material(mat_paint("knee_slider", pal.helmet_accent));
            b.add_ellipsoid(knee + v3(0.02, s * 0.055, -0.035), v3(0.055, 0.0, 0.0), v3(0.0, 0.02, 0.0), v3(0.0, 0.0, 0.045), 6, 10);
        }

        let shoulder = lerp(chest, neck, 0.6) + side * (s * 0.2);
        let grip = v3(1.07, s * 0.27, 0.955);
        let elbow = lerp(shoulder, grip, 0.55) + v3(-0.03, s * (0.09 + 0.05 * t), -0.07 - 0.05 * t);
        b.begin_material(mat_leather("upper_arm", pal.suit_primary));
        limb(&mut b, &[shoulder, lerp(shoulder, elbow, 0.5), elbow], 0.07, 0.055);
        b.begin_material(mat_leather("forearm", pal.suit_secondary));
        limb(&mut b, &[elbow, lerp(elbow, grip, 0.5), grip - v3(0.05, 0.0, 0.0)], 0.054, 0.042);
        b.begin_material(mat_plastic_dark("glove"));
        b.add_ellipsoid(grip, v3(0.065, 0.0, 0.0), v3(0.0, 0.045, 0.0), v3(0.0, 0.0, 0.045), 6, 12);
    }

    let fwd = v3(1.0, 0.0, -0.25 * (1.0 - t)).normalize();
    let up = side.cross(fwd).normalize() * -1.0;
    let up = if up.z < 0.0 { up * -1.0 } else { up };
    b.begin_material(mat_paint("helmet", pal.helmet_primary));
    b.add_ellipsoid(head, fwd * 0.155, side * 0.13, up * 0.14, 14, 22);
    b.add_ellipsoid(head + fwd * 0.07 - up * 0.08, fwd * 0.08, side * 0.1, up * 0.06, 8, 14);
    b.begin_material(mat_paint("helmet_spoiler", pal.helmet_accent));
    b.add_ellipsoid(head - fwd * 0.12 + up * 0.06, fwd * 0.07, side * 0.09, up * 0.025, 6, 12);
    let stripe_side = side * 0.03;
    b.add_ellipsoid(head + up * 0.004, fwd * 0.158, stripe_side + side * 0.012, up * 0.143, 10, 8);
    b.begin_material(mat_visor_glass());
    b.add_ellipsoid(head + fwd * 0.08 + up * 0.0, fwd * 0.08, side * 0.112, up * 0.052, 8, 14);

    b.begin_material(mat_paint("back_number", pal.number_fg));
    let n_center = hump + back_dir * -0.06 + back_dir.cross(side).normalize() * -0.08;
    let normal = back_dir.cross(side).normalize() * -1.0;
    for q in build_race_number_quads(number, n_center, side * -1.0, back_dir, normal, 0.14, 0.1) {
        b.add_flat_quad(q[0], q[1], q[2], q[3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    }
    b.finish()
}
