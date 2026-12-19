//! First-person MotoGP onboard cockpit (`cockpit`) and rider hands/gloves (`player_hands`).
//!
//! Coordinates are in the bike frame: metres, origin on the ground at the rear tyre contact patch,
//! `+x` forward, `+y` left, `+z` up.
//!
//! Camera mount (`CAMERA_MOUNT`, `CAMERA_PITCH_DOWN_DEG`, `CAMERA_HFOV_DEG`) replicates Dorna's
//! front MotoGP onboard gyro/tank-front camera looking forward through the double-bubble windscreen:
//! - TFT dash & machined top triple clamp fill the lower ~30% centre of the 16:9 frame
//! - Gold Öhlins fork tops, steering damper, clip-on handlebars, grips, switchgear, levers & guards
//!   and `player_hands()` gloves frame the bottom left and right
//! - Team-coloured upper fairing cheeks & abstract sponsor decals sit at the bottom/side edges
//! - Double-bubble polycarbonate windscreen (`MaterialKind::Glass`) with tear-off edge arches cleanly
//!   across the upper frame with the road clearly visible ahead.

use crate::geom::MeshBuilder;
use crate::materials::{
    mat_aluminium, mat_anodized_blue, mat_anodized_red, mat_brake_fluid_cup, mat_carbon,
    mat_dark_anodized_alu, mat_dash_screen, mat_emissive_led, mat_leather, mat_matte_carbon,
    mat_ohlins_gold, mat_paint, mat_plastic_dark, mat_rubber_grip, mat_satin_paint,
    mat_steel_chrome, mat_windscreen_glass, team_palette,
};
use crate::math::{srgb_hex, srgb_rgb, v3, Vec3};
use crate::textures::carbon_texture;
use common::{Mesh, Team};

/// Dorna-style front onboard camera mount on top of the front tank/airbox behind the windscreen,
/// looking forward over the top yoke and TFT dashboard.
pub const CAMERA_MOUNT: [f32; 3] = [0.82, 0.0, 1.10];
pub const CAMERA_PITCH_DOWN_DEG: f32 = 8.0;
pub const CAMERA_HFOV_DEG: f32 = 100.0;

/// Shared clip-on grip geometry so `cockpit()` and `player_hands()` lock together seamlessly.
pub(crate) struct GripAxis {
    pub inner: Vec3, // where rubber grip begins near switchgear
    pub outer: Vec3, // bar-end tip
}

pub(crate) fn left_grip_axis() -> GripAxis {
    // Swept back (-x), outward (+y), and slightly downward (-z) from the left fork clamp
    let clamp = v3(1.175, 0.105, 0.942);
    let dir = v3(-0.34, 0.91, -0.23).normalize();
    GripAxis {
        inner: clamp + dir * 0.082,
        outer: clamp + dir * 0.215,
    }
}

pub(crate) fn right_grip_axis() -> GripAxis {
    let l = left_grip_axis();
    GripAxis {
        inner: l.inner.mirror_y(),
        outer: l.outer.mirror_y(),
    }
}

pub fn build_cockpit(team: Team) -> Mesh {
    let pal = team_palette(team);
    let carbon_tex = Some(carbon_texture());
    let mut b = MeshBuilder::with_capacity(9_000, 32_000);

    // Steering axis (~24 deg rake from vertical: tilted back towards rider as z increases)
    let steer_dir = v3(-0.4067, 0.0, 0.9135).normalize();
    let steer_fwd = v3(0.9135, 0.0, 0.4067).normalize();
    let steer_top = v3(1.185, 0.0, 0.955);

    // -------------------------------------------------------------------------
    // 1. FRONT TANK / AIRBOX COVER & CAMERA MOUNT BASE (bottom foreground)
    // -------------------------------------------------------------------------
    b.begin_material(mat_paint("tank_paint_primary", pal.primary));
    {
        // Sculpted front airbox/tank hood sloping up from steering well toward camera mount
        let rows = 10_usize;
        let cols = 17_usize;
        let mut grid = vec![vec![Vec3::ZERO; cols]; rows];
        for (r, row) in grid.iter_mut().enumerate() {
            let t = r as f32 / (rows - 1) as f32; // 0 = rear near camera (x=0.88), 1 = front airbox cut-out (x=1.11)
            let x = 0.86 + t * 0.255;
            let half_w = 0.195 * (1.0 - 0.34 * t * t);
            let crown_z = 0.992 - 0.045 * t * t - 0.014 * (1.0 - t).powi(2);
            let side_drop = 0.085 * (1.0 - 0.25 * t);
            for (c, cell) in row.iter_mut().enumerate() {
                let u = (c as f32 / (cols - 1) as f32) * 2.0 - 1.0; // -1 (right) .. +1 (left)
                let y = u * half_w;
                let profile = (1.0 - u * u * 0.88).max(0.0).sqrt();
                let well_scoop = if t > 0.55 {
                    let wt = (t - 0.55) / 0.45;
                    wt * wt * 0.032 * (1.0 - (u * 1.3).min(1.0).powi(2)).max(0.0)
                } else {
                    0.0
                };
                let z = crown_z - (1.0 - profile) * side_drop - well_scoop;
                *cell = v3(x, y, z);
            }
        }
        // Check winding: r increases -> +X; c increases -> +Y; (+X) x (+Y) = +Z (upward!). So flip = false.
        b.add_thick_grid(&grid, 0.008, [1.0, 1.0], false);
    }

    // Center tank carbon knee/chin pad + abstract sponsor stripe on tank front
    b.begin_material(mat_carbon("cockpit_carbon_gloss", carbon_tex.clone()));
    b.add_chamfer_box(v3(1.065, 0.0, 0.935), v3(0.052, 0.068, 0.014), 0.005);
    // Ram-air central intake duct running forward under the dash to the nose
    b.add_spline_tube(
        &[
            v3(1.10, 0.0, 0.89),
            v3(1.22, 0.0, 0.90),
            v3(1.36, 0.0, 0.905),
            v3(1.48, 0.0, 0.89),
        ],
        8,
        14,
        |t| 0.048 + 0.012 * t,
        true,
    );
    // Carbon inner fairing cockpit tub / stay arms flanking the dash
    for side in [1.0_f32, -1.0_f32] {
        b.add_spline_tube(
            &[
                v3(1.16, 0.085 * side, 0.90),
                v3(1.28, 0.135 * side, 0.945),
                v3(1.40, 0.110 * side, 0.975),
            ],
            8,
            10,
            |t| 0.016 * (1.0 - 0.25 * t),
            true,
        );
    }

    // Inner carbon fairing liner panels (left & right inside the nose cowl, visible left/right of dash)
    {
        let rows = 10_usize;
        let cols = 9_usize;
        for side in [1.0_f32, -1.0_f32] {
            let mut liner = vec![vec![Vec3::ZERO; cols]; rows];
            for (r, row) in liner.iter_mut().enumerate() {
                let t = r as f32 / (rows - 1) as f32; // 0 = rear (x=1.10), 1 = nose apex (x=1.47)
                let x = 1.09 + t * 0.38;
                let y_in = (0.145 - 0.085 * t * t) * side;
                let y_out = (0.285 - 0.135 * t.powf(1.3)) * side;
                let z_in = 0.86 + 0.07 * t;
                let z_out = 0.975 + 0.045 * (t * std::f32::consts::PI).sin() - 0.02 * t;
                for (c, cell) in row.iter_mut().enumerate() {
                    let s = c as f32 / (cols - 1) as f32;
                    let y = y_in + (y_out - y_in) * s;
                    let z = z_in + (z_out - z_in) * s - 0.022 * (s * std::f32::consts::PI).sin();
                    *cell = v3(x, y, z);
                }
            }
            // For side > 0 (left): r -> +X, c -> +Y & +Z => (+X) x (+Y) = +Z (inward/upward into cockpit!)
            b.add_thick_grid(&liner, 0.005, [2.5, 2.5], side < 0.0);
        }
    }

    // -------------------------------------------------------------------------
    // 2. TEAM-COLOURED UPPER FAIRING COWL & ABSTRACT SPONSOR DECALS
    // -------------------------------------------------------------------------
    b.begin_material(mat_paint("fairing_team_primary", pal.primary));
    {
        // Sculpted upper nose & side fairing shoulders visible around the windscreen & lower corners
        let rows = 14_usize;
        let cols = 10_usize;
        for side in [1.0_f32, -1.0_f32] {
            let mut cowl = vec![vec![Vec3::ZERO; cols]; rows];
            for (r, row) in cowl.iter_mut().enumerate() {
                let t = r as f32 / (rows - 1) as f32; // 0 = rear cheek (x=1.03), 1 = front nose tip (x=1.51)
                let x = 1.03 + t * 0.48;
                // Windscreen cutout inner lip `y_lip, z_lip`
                let y_lip = (0.215 * (1.0 - 0.72 * t.powf(1.25))).max(0.0) * side;
                let z_lip = 1.015 + 0.032 * (t * 2.1).sin() - 0.065 * t * t;
                // Outer aerodynamic shoulder `y_outer, z_outer`
                let y_outer = (0.315 * (1.0 - 0.58 * t.powf(1.45))) * side;
                let z_outer = 0.855 + 0.035 * t - 0.025 * t * t;

                for (c, cell) in row.iter_mut().enumerate() {
                    let s = c as f32 / (cols - 1) as f32; // 0 = windscreen lip, 1 = lower outer shoulder
                    let arch = (s * std::f32::consts::PI).sin();
                    let y = y_lip + (y_outer - y_lip) * s.powf(0.82) + side * 0.018 * arch;
                    let z = z_lip + (z_outer - z_lip) * s.powf(1.15) + 0.016 * arch;
                    *cell = v3(x, y, z);
                }
            }
            // For side > 0 (+Y left): r -> +X, c -> +Y & -Z => (+X) x (-Z) = +Y (outward) and (+X) x (+Y) = +Z (upward)!
            b.add_thick_grid(&cowl, 0.006, [1.0, 1.0], side < 0.0);
        }
    }

    // Secondary livery flash panels & abstract sponsor graphics on the fairing upper cheeks & tank front
    b.begin_material(mat_paint("fairing_team_secondary", pal.secondary));
    for side in [1.0_f32, -1.0_f32] {
        // Bold livery swoosh band along upper fairing edge (visible at bottom-left / bottom-right of camera)
        let stripe = vec![
            vec![
                v3(1.06, 0.228 * side, 1.006),
                v3(1.06, 0.272 * side, 0.964),
            ],
            vec![
                v3(1.18, 0.198 * side, 1.018),
                v3(1.18, 0.246 * side, 0.972),
            ],
            vec![
                v3(1.31, 0.152 * side, 1.008),
                v3(1.31, 0.200 * side, 0.964),
            ],
            vec![
                v3(1.42, 0.102 * side, 0.980),
                v3(1.42, 0.145 * side, 0.944),
            ],
        ];
        b.add_thick_grid(&stripe, 0.0025, [1.0, 1.0], side < 0.0);

        // Abstract geometric sponsor badge bars on inner-upper fairing rim
        for k in 0..3 {
            let x0 = 1.11 + k as f32 * 0.032;
            let p0 = v3(x0, (0.214 - k as f32 * 0.005) * side, 1.014);
            let p1 = v3(x0 + 0.020, (0.211 - k as f32 * 0.005) * side, 1.015);
            let p2 = v3(x0 + 0.016, (0.228 - k as f32 * 0.005) * side, 0.999);
            let p3 = v3(x0 - 0.004, (0.231 - k as f32 * 0.005) * side, 0.998);
            if side > 0.0 {
                b.add_quad_uv([p0, p3, p2, p1]);
            } else {
                b.add_quad_uv([p0, p1, p2, p3]);
            }
        }
    }
    // Abstract sponsor chevron on tank front right below camera view
    b.add_chamfer_box(v3(0.995, 0.0, 0.976), v3(0.016, 0.058, 0.003), 0.001);

    b.begin_material(mat_paint("fairing_team_accent", pal.accent));
    for side in [1.0_f32, -1.0_f32] {
        // Accent pinstripe bordering the secondary flash
        let pin = vec![
            vec![v3(1.07, 0.220 * side, 1.012), v3(1.07, 0.229 * side, 1.006)],
            vec![v3(1.22, 0.182 * side, 1.020), v3(1.22, 0.193 * side, 1.013)],
            vec![v3(1.36, 0.128 * side, 0.998), v3(1.36, 0.140 * side, 0.990)],
        ];
        b.add_thick_grid(&pin, 0.0028, [1.0, 1.0], side < 0.0);
    }

    // -------------------------------------------------------------------------
    // 3. MACHINED ALUMINIUM TOP TRIPLE CLAMP (YOKE), STEERING STEM & DAMPER
    // -------------------------------------------------------------------------
    let fork_y = 0.105_f32;
    let fork_top_left = steer_top + v3(-0.010, fork_y, -0.004);
    let fork_top_right = fork_top_left.mirror_y();

    b.begin_material(mat_aluminium("machined_triple_clamp"));
    {
        // Sculpted CNC billet wing bridge connecting left fork bore, steering stem, and right fork bore
        let yoke_center = steer_top - steer_dir * 0.014;
        b.add_chamfer_box(yoke_center, v3(0.032, 0.055, 0.011), 0.004);

        for side in [1.0_f32, -1.0_f32] {
            let f_c = steer_top + v3(-0.010, fork_y * side, -0.004) - steer_dir * 0.014;
            // Angled CNC wing spar from central stem boss out to fork clamp collar
            let mid = (yoke_center + v3(0.004, 0.035 * side, 0.0) + f_c) * 0.5;
            let span_dir = (f_c - (yoke_center + v3(0.004, 0.035 * side, 0.0))).normalize();
            let up_ax = steer_dir;
            let fwd_ax = span_dir.cross(up_ax).normalize();
            b.add_oriented_box(mid, fwd_ax * 0.022, span_dir * 0.044, up_ax * 0.010);
            // Machined fork split-clamp outer collar
            b.add_cylinder(f_c - steer_dir * 0.015, f_c + steer_dir * 0.015, 0.034, 24, true);
            // Pinch-bolt lug at rear of fork collar
            b.add_oriented_box(
                f_c - steer_fwd * 0.032,
                steer_fwd * 0.012,
                v3(0.0, 0.014, 0.0),
                steer_dir * 0.013,
            );
        }

        // Steering stem central nut flange
        b.add_cylinder(steer_top - steer_dir * 0.004, steer_top + steer_dir * 0.010, 0.021, 18, true);
    }

    // CNC weight-reduction pockets (dark recessed reliefs in the billet triple clamp) + steering damper clamp
    b.begin_material(mat_dark_anodized_alu("cnc_pocket_and_clamps"));
    for side in [1.0_f32, -1.0_f32] {
        for p in 0..2 {
            let py = (0.040 + p as f32 * 0.024) * side;
            let px = 1.182 - p as f32 * 0.003;
            b.add_chamfer_box(v3(px, py, 0.949), v3(0.009, 0.009, 0.004), 0.002);
        }
    }
    // Steering stem anodized hollow hex nut center bore
    b.add_cylinder(steer_top + steer_dir * 0.008, steer_top + steer_dir * 0.014, 0.012, 6, true);

    // Öhlins transverse linear steering damper mounted just ahead/above the triple clamp
    let damp_left = v3(1.222, 0.072, 0.962);
    let damp_right = v3(1.222, -0.062, 0.962);
    b.begin_material(mat_aluminium("steering_damper_body"));
    b.add_cylinder(damp_left, damp_right, 0.0135, 18, true);
    // Damper mounting bracket to frame headstock & clamp to right clip-on
    b.add_cylinder(v3(1.195, 0.0, 0.945), v3(1.222, 0.0, 0.962), 0.006, 10, true);

    b.begin_material(mat_steel_chrome("damper_piston_rod"));
    b.add_cylinder(damp_right, v3(1.222, -0.118, 0.962), 0.0055, 12, true);
    // Ball-joint end-eye on right fork clamp
    b.add_cylinder(
        v3(1.222, -0.118, 0.955),
        v3(1.222, -0.118, 0.970),
        0.009,
        12,
        true,
    );

    // -------------------------------------------------------------------------
    // 4. ÖHLINS GOLD FORK LEGS, TOP CAPS & ANODIZED CLICKER ADJUSTERS
    // -------------------------------------------------------------------------
    b.begin_material(mat_ohlins_gold("ohlins_fork_gold"));
    for &ft in &[fork_top_left, fork_top_right] {
        // Upper 48mm inverted outer fork tube descending into the cockpit well
        b.add_cylinder(ft - steer_dir * 0.24, ft + steer_dir * 0.018, 0.027, 24, true);
        // Chamfered fork top cap hex shoulder
        b.add_cylinder(ft + steer_dir * 0.018, ft + steer_dir * 0.025, 0.024, 24, true);
        b.add_cylinder(ft + steer_dir * 0.025, ft + steer_dir * 0.031, 0.016, 6, true);
    }
    // Gold preload dial on steering damper left end
    b.add_cylinder(v3(1.222, 0.072, 0.962), v3(1.222, 0.084, 0.962), 0.011, 14, true);

    // Anodized blue & red compression/rebound needle adjusters on top of the Öhlins fork caps
    b.begin_material(mat_anodized_blue("fork_adjuster_blue"));
    for &ft in &[fork_top_left, fork_top_right] {
        b.add_cylinder(ft + steer_dir * 0.031, ft + steer_dir * 0.037, 0.010, 12, true);
    }
    b.begin_material(mat_anodized_red("fork_adjuster_red"));
    for &ft in &[fork_top_left, fork_top_right] {
        b.add_cylinder(ft + steer_dir * 0.037, ft + steer_dir * 0.042, 0.0048, 10, true);
    }

    // -------------------------------------------------------------------------
    // 5. DASHBOARD TFT HOUSING, SHIFT LEDs & `MaterialKind::DashScreen` QUAD
    // -------------------------------------------------------------------------
    // Positioned at x ~ 1.29, z ~ 0.985, tilted toward CAMERA_MOUNT [1.01, 0.0, 1.075]
    let dash_center = v3(1.292, 0.0, 0.988);
    // Screen outward normal points backward & slightly upward toward the camera/rider
    let dash_normal = v3(-0.925, 0.0, 0.380).normalize();
    // Screen horizontal right vector (from camera's viewpoint looking +X, right on screen is -Y!)
    // Let's verify: camera looks along +X (`fwd = (+X)`), `up = +Z`, so camera right = `fwd x up = (+X) x (+Z) = -Y`!
    // And `(dash_right) x (dash_up) = (-Y) x (dash_up)`:
    // If `dash_up = dash_normal x dash_right = (-0.925, 0, 0.380) x (0, -1, 0) = (0.380, 0, 0.925)`,
    // then `dash_right x dash_up = (0, -1, 0) x (0.380, 0, 0.925) = (-0.925, 0, 0.380) = dash_normal`!
    // That means `[bl, br, tr, tl]` is strictly counter-clockwise when seen from the camera!
    let dash_right = v3(0.0, -1.0, 0.0);
    let dash_up = dash_normal.cross(dash_right).normalize();

    // Carbon/composite Magneti Marelli MotoGP dash housing + sun hood visor
    b.begin_material(mat_matte_carbon("dash_housing_carbon", carbon_tex.clone()));
    {
        let hw = 0.082_f32; // housing outer half-width (screen is 0.14 m wide = 0.070 half-width)
        let hh = 0.054_f32; // housing outer half-height (screen is 0.08 m tall = 0.040 half-height)
        b.add_oriented_box(
            dash_center - dash_normal * 0.015,
            dash_normal * 0.014,
            dash_right * hw,
            dash_up * hh,
        );
        // Raised bezel frame & top anti-glare sun visor lip around the TFT
        let bezel_t = 0.006_f32;
        // Top sun-hood lip protruding 16 mm toward rider
        b.add_oriented_box(
            dash_center + dash_up * (hh - bezel_t * 0.7) + dash_normal * 0.006,
            dash_normal * 0.010,
            dash_right * hw,
            dash_up * bezel_t,
        );
        // Bottom bezel bar
        b.add_oriented_box(
            dash_center - dash_up * (hh - bezel_t * 0.7) + dash_normal * 0.002,
            dash_normal * 0.004,
            dash_right * hw,
            dash_up * bezel_t,
        );
        // Left & right side bezel bars
        for s in [-1.0_f32, 1.0_f32] {
            b.add_oriented_box(
                dash_center + dash_right * (s * (hw - bezel_t)) + dash_normal * 0.003,
                dash_normal * 0.005,
                dash_right * bezel_t,
                dash_up * (hh - bezel_t),
            );
        }
        // Dash mounting stay bracket down to front fairing stay
        b.add_oriented_box(
            dash_center - dash_normal * 0.045 - dash_up * 0.02,
            dash_normal * 0.028,
            dash_right * 0.028,
            dash_up * 0.014,
        );
    }

    // RPM shift-light LED array across the top bezel of the dash housing (green -> amber -> red/blue)
    b.begin_material(mat_emissive_led("shift_led_green", [40, 235, 75], 2.2));
    for i in 0..3 {
        let u = -0.056 + i as f32 * 0.014;
        let c = dash_center + dash_up * 0.0465 + dash_right * u + dash_normal * 0.0015;
        b.add_oriented_box(c, dash_normal * 0.0015, dash_right * 0.0045, dash_up * 0.0025);
    }
    b.begin_material(mat_emissive_led("shift_led_amber", [255, 190, 20], 2.4));
    for i in 0..3 {
        let u = -0.014 + i as f32 * 0.014;
        let c = dash_center + dash_up * 0.0465 + dash_right * u + dash_normal * 0.0015;
        b.add_oriented_box(c, dash_normal * 0.0015, dash_right * 0.0045, dash_up * 0.0025);
    }
    b.begin_material(mat_emissive_led("shift_led_red", [255, 36, 36], 2.8));
    for i in 0..3 {
        let u = 0.028 + i as f32 * 0.014;
        let c = dash_center + dash_up * 0.0465 + dash_right * u + dash_normal * 0.0015;
        b.add_oriented_box(c, dash_normal * 0.0015, dash_right * 0.0045, dash_up * 0.0025);
    }

    // EXACTLY ONE `MaterialKind::DashScreen` submesh: ~0.14 x 0.08 m quad, UVs [0..1] covering the screen!
    // Check UV orientation: row 0 = v 0 in common::TextureSet; standard screen quad:
    // bottom-left = (0, 1) or (0, 0)? Let's check common:
    // `TextureSet`: "row 0 = v 0" (top-down image convention where row 0 is top of image, v=0 is top, v=1 is bottom;
    // u=0 is left, u=1 is right). Let's set:
    // top-left -> [0.0, 0.0], top-right -> [1.0, 0.0], bottom-right -> [1.0, 1.0], bottom-left -> [0.0, 1.0].
    // That covers UV 0..1 cleanly with u left-to-right and v top-to-bottom!
    b.begin_new_submesh(mat_dash_screen());
    {
        let sw = 0.070_f32; // 0.14 m width
        let sh = 0.040_f32; // 0.08 m height
        let sc = dash_center - dash_up * 0.003 + dash_normal * 0.0005;
        let bl = sc - dash_right * sw - dash_up * sh;
        let br = sc + dash_right * sw - dash_up * sh;
        let tr = sc + dash_right * sw + dash_up * sh;
        let tl = sc - dash_right * sw + dash_up * sh;

        let i0 = b.push_vertex(bl, dash_normal, [0.0, 1.0]);
        let i1 = b.push_vertex(br, dash_normal, [1.0, 1.0]);
        let i2 = b.push_vertex(tr, dash_normal, [1.0, 0.0]);
        let i3 = b.push_vertex(tl, dash_normal, [0.0, 0.0]);
        b.push_quad_indices(i0, i1, i2, i3);
    }

    // -------------------------------------------------------------------------
    // 6. CLIP-ON HANDLEBARS, GRIPS, MOTOGP MULTI-BUTTON SWITCHGEAR, LEVERS & GUARDS
    // -------------------------------------------------------------------------
    let lg = left_grip_axis();
    let bar_dir_l = (lg.outer - lg.inner).normalize();
    let clamp_l = fork_top_left - steer_dir * 0.036;

    // Forged dark-anodized clip-on fork clamps & bar tubes
    b.begin_material(mat_dark_anodized_alu("clipon_bars_and_mounts"));
    {
        let mark = b.mark();
        // Clip-on collar around upper fork tube just under top yoke
        b.add_cylinder(clamp_l - steer_dir * 0.016, clamp_l + steer_dir * 0.016, 0.032, 20, true);
        // Hollow billet handlebar tube extending out to bar-end
        b.add_cylinder(clamp_l + v3(-0.008, 0.022, -0.004), lg.outer, 0.0112, 16, true);
        // Master cylinder perch clamp & lever pivot housing on inner bar
        let perch = lg.inner - bar_dir_l * 0.026;
        b.add_cylinder(perch - bar_dir_l * 0.012, perch + bar_dir_l * 0.012, 0.0165, 14, true);
        b.add_chamfer_box(perch + v3(0.022, 0.005, 0.008), v3(0.020, 0.013, 0.014), 0.003);
        b.mirror_y_since(mark);
    }

    // Rubber handlebar grips (waffle/ribbed flange + grip sleeve)
    b.begin_material(mat_rubber_grip("handlebar_grips"));
    {
        let mark = b.mark();
        // Inner safety flange
        b.add_cylinder(lg.inner, lg.inner + bar_dir_l * 0.006, 0.0235, 18, true);
        // Main textured rubber grip barrel
        b.add_cylinder(lg.inner + bar_dir_l * 0.006, lg.outer - bar_dir_l * 0.008, 0.0168, 18, true);
        // Outer grip lip
        b.add_cylinder(lg.outer - bar_dir_l * 0.008, lg.outer - bar_dir_l * 0.003, 0.0190, 18, true);
        b.mirror_y_since(mark);
    }

    // MotoGP left-hand multi-button electronics pod (5 colorful tactile buttons: TC, EB, Map, Pit, Launch)
    // and right-hand throttle housing / kill-switch pod + rear thumb-brake paddle on left clip-on!
    b.begin_material(mat_plastic_dark("switchgear_pods"));
    {
        // Left multi-switch housing block
        let pod_l = lg.inner - bar_dir_l * 0.016;
        b.add_chamfer_box(pod_l + v3(0.003, 0.0, 0.006), v3(0.023, 0.019, 0.026), 0.005);
        // Thumb-brake lever mount under left bar
        b.add_chamfer_box(pod_l + v3(-0.016, -0.015, -0.020), v3(0.015, 0.012, 0.010), 0.003);

        // Right quick-turn throttle housing + start/kill pod
        let rg = right_grip_axis();
        let bar_dir_r = (rg.outer - rg.inner).normalize();
        let pod_r = rg.inner - bar_dir_r * 0.016;
        b.add_chamfer_box(pod_r + v3(0.003, 0.0, 0.004), v3(0.021, 0.018, 0.022), 0.005);
        // Domino quick-action throttle cable drum
        b.add_cylinder(rg.inner - bar_dir_r * 0.004, rg.inner + bar_dir_r * 0.003, 0.026, 18, true);
    }

    // Coloured MotoGP electronics buttons on left pod (facing rider/camera!)
    let pod_l_face = lg.inner - bar_dir_l * 0.016 + v3(-0.020, 0.0, 0.006);
    let btn_specs: [(&str, [f32; 4], Vec3); 5] = [
        ("btn_red", srgb_hex(0xE62020), v3(0.0, 0.006, 0.015)),
        ("btn_yellow", srgb_hex(0xF0C808), v3(0.0, -0.006, 0.012)),
        ("btn_blue", srgb_hex(0x1E78E8), v3(0.0, 0.006, 0.001)),
        ("btn_green", srgb_hex(0x24C248), v3(0.0, -0.006, -0.002)),
        ("btn_white", srgb_hex(0xECEEF2), v3(0.0, 0.002, -0.013)),
    ];
    for (bname, bcol, boff) in btn_specs {
        b.begin_material(mat_satin_paint(bname, bcol));
        let bc = pod_l_face + boff;
        b.add_cylinder(bc + v3(0.006, 0.0, 0.0), bc - v3(0.004, 0.0, 0.0), 0.0042, 10, true);
    }
    // Right kill-switch red rocker + ride-height device latch lever
    {
        let rg = right_grip_axis();
        let bar_dir_r = (rg.outer - rg.inner).normalize();
        let pod_r_face = rg.inner - bar_dir_r * 0.016 + v3(-0.019, 0.0, 0.010);
        b.begin_material(mat_satin_paint("btn_red", srgb_hex(0xE62020)));
        b.add_chamfer_box(pod_r_face, v3(0.004, 0.006, 0.008), 0.0015);
    }

    // Forged aluminium Brembo brake & clutch levers + FIM mandatory carbon/alu lever guards!
    b.begin_material(mat_aluminium("forged_levers"));
    for side in [1.0_f32, -1.0_f32] {
        let g = if side > 0.0 { left_grip_axis() } else { right_grip_axis() };
        let bdir = (g.outer - g.inner).normalize();
        let pivot = g.inner - bdir * 0.024 + v3(0.032, 0.0, 0.004);
        let mid1 = g.inner + bdir * 0.030 + v3(0.045, 0.004 * side, -0.002);
        let mid2 = g.inner + bdir * 0.088 + v3(0.038, 0.006 * side, -0.006);
        let ball = g.outer - bdir * 0.012 + v3(0.026, 0.004 * side, -0.008);
        // Sculpted blade lever + safety ball-end
        b.add_elliptical_limb(
            &[pivot, mid1, mid2, ball],
            &[(0.005, 0.010), (0.0035, 0.0085), (0.003, 0.007), (0.0065, 0.0065)],
            Vec3::Z,
            8,
            10,
            true,
        );
        b.add_ellipsoid(
            ball,
            v3(0.0075, 0.0, 0.0),
            v3(0.0, 0.0075, 0.0),
            v3(0.0, 0.0, 0.0075),
            6,
            10,
        );
    }

    // Carbon/anodized FIM front brake & clutch lever guards curving forward from the bar-ends
    b.begin_material(mat_carbon("cockpit_carbon_gloss", carbon_tex));
    for side in [1.0_f32, -1.0_f32] {
        let g = if side > 0.0 { left_grip_axis() } else { right_grip_axis() };
        let bdir = (g.outer - g.inner).normalize();
        let p0 = g.outer;
        let p1 = g.outer + bdir * 0.018 + v3(0.022, 0.006 * side, -0.003);
        let p2 = g.outer + v3(0.056, -0.006 * side, -0.006);
        let p3 = g.outer - bdir * 0.026 + v3(0.064, -0.016 * side, -0.008);
        b.add_spline_tube(&[p0, p1, p2, p3], 10, 10, |t| 0.0085 * (1.0 - 0.35 * t), true);
    }

    // Translucent Brembo master-cylinder fluid reservoirs (big front brake reservoir on right, smaller clutch on left)
    b.begin_material(mat_brake_fluid_cup("brembo_fluid_reservoir"));
    let res_r = v3(1.186, -0.148, 0.992);
    let res_l = v3(1.182, 0.142, 0.984);
    b.add_cylinder(res_r - v3(0.0, 0.0, 0.020), res_r + v3(0.0, 0.0, 0.018), 0.0185, 18, true);
    b.add_cylinder(res_l - v3(0.0, 0.0, 0.015), res_l + v3(0.0, 0.0, 0.014), 0.0135, 16, true);

    b.begin_material(mat_plastic_dark("reservoir_caps_and_cables"));
    // Screw-on black reservoir caps + mounting brackets
    b.add_cylinder(res_r + v3(0.0, 0.0, 0.018), res_r + v3(0.0, 0.0, 0.025), 0.020, 18, true);
    b.add_cylinder(res_l + v3(0.0, 0.0, 0.014), res_l + v3(0.0, 0.0, 0.020), 0.015, 16, true);

    // Braided hydraulic brake lines, remote front-brake span adjuster cable across the cockpit, throttle cables & dash loom
    // 1) Front brake braided hose from right master cylinder down past right fork leg
    b.add_spline_tube(
        &[
            v3(1.185, -0.165, 0.948),
            v3(1.225, -0.135, 0.935),
            v3(1.230, -0.098, 0.885),
            v3(1.215, -0.095, 0.800),
        ],
        10,
        8,
        |_| 0.0042,
        true,
    );
    // 2) Reservoir feed EPDM hose
    b.add_spline_tube(
        &[
            res_r - v3(0.0, 0.0, 0.020),
            v3(1.182, -0.156, 0.958),
            v3(1.176, -0.164, 0.945),
        ],
        6,
        8,
        |_| 0.0045,
        true,
    );
    // 3) Remote front-brake lever adjuster cable arcing from left clip-on dial across yoke to right master cylinder!
    b.add_spline_tube(
        &[
            v3(1.168, 0.148, 0.950),
            v3(1.215, 0.065, 0.956),
            v3(1.220, -0.055, 0.954),
            v3(1.188, -0.155, 0.952),
        ],
        12,
        8,
        |_| 0.0032,
        true,
    );
    // 4) Dual throttle cables curving from right Domino drum down into fairing well
    for off in [0.0_f32, 0.009_f32] {
        b.add_spline_tube(
            &[
                v3(1.155, -0.176, 0.944 + off),
                v3(1.205, -0.142, 0.922 + off * 0.7),
                v3(1.210, -0.080, 0.875),
            ],
            8,
            7,
            |_| 0.0030,
            true,
        );
    }
    // 5) Left switchgear electronics wiring loom wrapped into dash harness
    b.add_spline_tube(
        &[
            v3(1.152, 0.165, 0.932),
            v3(1.205, 0.115, 0.922),
            v3(1.265, 0.045, 0.952),
        ],
        8,
        8,
        |_| 0.0052,
        true,
    );

    // -------------------------------------------------------------------------
    // 7. WINDSCREEN BLACK SEAL TRIM, TEAR-OFF POSTS & DOUBLE-BUBBLE GLASS
    // -------------------------------------------------------------------------
    // Build smooth double-bubble polycarbonate dome grid spanning rear arch (x ~ 1.07, z_top ~ 1.155)
    // down to nose intake peak (x ~ 1.47, z ~ 0.975)
    let ws_rows = 14_usize;
    let ws_cols = 21_usize;
    let mut ws_grid = vec![vec![Vec3::ZERO; ws_rows]; 0];
    ws_grid.clear();
    for r in 0..ws_rows {
        let t = r as f32 / (ws_rows - 1) as f32; // 0 = rear arch facing rider, 1 = forward nose apex
        // Longitudinal spine curve of the MotoGP tall aero double-bubble screen
        let x_center = 1.085 + t * 0.395;
        let z_spine = 1.158 - 0.185 * t.powf(1.42) + 0.018 * (t * std::f32::consts::PI).sin();
        let half_w = 0.214 * (1.0 - 0.74 * t.powf(1.28)).max(0.08);
        let z_base = 1.016 + 0.030 * (t * 2.1).sin() - 0.068 * t * t;

        let mut row = Vec::with_capacity(ws_cols);
        for c in 0..ws_cols {
            let u = (c as f32 / (ws_cols - 1) as f32) * 2.0 - 1.0; // -1 (right) .. +1 (left)
            let y = u * half_w;
            // Swept-back side wings: sides sweep rearward at the trailing edge (`t = 0`) like a real MotoGP bubble!
            let x = x_center - (1.0 - t) * 0.048 * u * u;
            let dome = (1.0 - (u * 0.985).powi(2)).max(0.0).sqrt();
            // Subtle "double-bubble" central step ridge around |u| < 0.62
            let bubble_step = (1.0 - (u / 0.68).clamp(-1.0, 1.0).powi(4)).max(0.0) * 0.016 * (1.0 - t * 0.6);
            let z = z_base + (z_spine - z_base) * dome + bubble_step;
            row.push(v3(x, y, z));
        }
        ws_grid.push(row);
    }

    // Black rubber/silkscreened border trim & anodized fasteners along the windscreen base & trailing arch lip
    b.begin_material(mat_plastic_dark("windscreen_rubber_trim"));
    for r in 0..(ws_rows - 1) {
        // Left & right fairing seam rubber trim strips
        b.add_cylinder(ws_grid[r][0], ws_grid[r + 1][0], 0.0026, 8, false);
        b.add_cylinder(ws_grid[r][ws_cols - 1], ws_grid[r + 1][ws_cols - 1], 0.0026, 8, false);
    }
    // Thin safety bead along the rear arch edge (`r = 0`)
    for c in 0..(ws_cols - 1) {
        b.add_cylinder(ws_grid[0][c], ws_grid[0][c + 1], 0.0009, 6, false);
    }

    // Windscreen bubble (`MaterialKind::Glass`, slightly smoky, with tear-off film edge!)
    // Emit glass last so transparent submeshes naturally follow opaque cockpit geometry.
    b.begin_new_submesh(mat_windscreen_glass());
    // Check winding of `ws_grid`: r increases -> +X; c increases -> +Y; (+X) x (+Y) = +Z (outward dome normal!).
    // `add_thick_grid` emits outer surface (+Z/+radial), inner surface (-Z/-radial), and sealed edges.
    b.add_thick_grid(&ws_grid, 0.0025, [1.0, 1.0], false);

    // Subtle tear-off film edge & pull-tab along the upper bubble (slightly offset 0.8 mm outside outer surface)
    {
        let mut tear_off = Vec::with_capacity(10);
        for row in ws_grid.iter().take(11).skip(1) {
            let mut trow = Vec::with_capacity(ws_cols - 4);
            for pt in row.iter().take(ws_cols - 2).skip(2) {
                trow.push(*pt + v3(0.0005, 0.0, 0.0009));
            }
            tear_off.push(trow);
        }
        // Thin perimeter edge highlight strip of the tear-off sheet so its border is subtly visible
        for c in 0..(tear_off[0].len() - 1) {
            let a0 = tear_off[0][c];
            let a1 = tear_off[0][c + 1];
            let b0 = a0 + v3(0.003, 0.0, -0.0012);
            let b1 = a1 + v3(0.003, 0.0, -0.0012);
            b.add_sheet_quad(a0, b0, b1, a1, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        }
    }

    b.finish()
}

/// Rider's racing gloves gripping the left & right clip-on handlebars, with two fingers
/// covering the front brake & clutch levers, carbon knuckle armor, gauntlet cuff, and forearm leathers.
/// Separate mesh so the renderer can apply subtle high-frequency engine/bar vibration.
pub fn build_player_hands() -> Mesh {
    let carbon_tex = Some(carbon_texture());
    let mut b = MeshBuilder::with_capacity(3_500, 12_000);

    let lg = left_grip_axis();
    let bar_dir = (lg.outer - lg.inner).normalize(); // outward along left bar (-x, +y, -z)
    let grip_mid = lg.inner.lerp(lg.outer, 0.46);

    // Local hand coordinate frame on the left grip:
    // `bar_dir` points from thumb side (`lg.inner`) toward pinky/bar-end (`lg.outer`)
    // `fwd_lever` points forward toward the brake/clutch lever (+X, slightly down)
    let fwd_lever = v3(0.95, 0.14, -0.26).normalize();
    let dorsal_up = fwd_lever.cross(bar_dir).normalize(); // points up/back out of the back of the hand!

    // 1. Dark kangaroo-leather palm, fingers wrapped around grip & two index/middle fingers on lever!
    b.begin_material(mat_leather("glove_palm_black", srgb_rgb(24, 25, 29)));
    {
        let mark = b.mark();

        // Main dorsal/palm hand body wrapping over the top & back of the grip
        let hand_back = grip_mid - fwd_lever * 0.014 + dorsal_up * 0.020;
        b.add_ellipsoid(
            hand_back,
            fwd_lever * 0.038,
            bar_dir * 0.044,
            dorsal_up * 0.019,
            8,
            14,
        );

        // Thumb wrapping under the inner grip (`lg.inner + bar_dir * 0.020`)
        let th0 = lg.inner + bar_dir * 0.018 - fwd_lever * 0.024 + dorsal_up * 0.008;
        let th1 = lg.inner + bar_dir * 0.008 - fwd_lever * 0.010 - dorsal_up * 0.016;
        let th2 = lg.inner + bar_dir * 0.022 + fwd_lever * 0.014 - dorsal_up * 0.021;
        b.add_spline_tube(&[th0, th1, th2], 7, 10, |t| 0.0115 * (1.0 - 0.22 * t), true);

        // Index & middle fingers extended forward resting on top of the forged brake/clutch lever!
        for fi in 0..2 {
            let s = 0.24 + fi as f32 * 0.20;
            let knuckle = lg.inner.lerp(lg.outer, s) + dorsal_up * 0.022 + fwd_lever * 0.010;
            let pip = lg.inner.lerp(lg.outer, s) + dorsal_up * 0.014 + fwd_lever * 0.036;
            let tip = lg.inner.lerp(lg.outer, s) - dorsal_up * 0.002 + fwd_lever * 0.056;
            b.add_spline_tube(&[knuckle, pip, tip], 7, 10, |t| 0.0098 * (1.0 - 0.24 * t), true);
        }

        // Ring & pinky fingers curled tightly around the rubber grip barrel
        for fi in 2..4 {
            let s = 0.24 + fi as f32 * 0.20;
            let base_c = lg.inner.lerp(lg.outer, s);
            let knuckle = base_c + dorsal_up * 0.021 + fwd_lever * 0.012;
            let front = base_c + fwd_lever * 0.024 - dorsal_up * 0.002;
            let under = base_c + fwd_lever * 0.004 - dorsal_up * 0.022;
            let palm_curl = base_c - fwd_lever * 0.016 - dorsal_up * 0.014;
            b.add_spline_tube(
                &[knuckle, front, under, palm_curl],
                8,
                9,
                |t| 0.0094 * (1.0 - 0.22 * t),
                true,
            );
        }

        b.mirror_y_since(mark);
    }

    // 2. White/high-contrast racing leather dorsal panels, gauntlet wrist cuff & forearm leathers
    let wrist = grip_mid - fwd_lever * 0.058 - bar_dir * 0.014 + dorsal_up * 0.012;
    let gauntlet_end = wrist + v3(-0.088, 0.030, -0.026);
    let forearm_end = gauntlet_end + v3(-0.135, 0.042, -0.048);

    b.begin_material(mat_leather("glove_gauntlet_white", srgb_hex(0xEAECEF)));
    {
        let mark = b.mark();
        // Dorsal white leather finger/backhand overlay
        b.add_ellipsoid(
            grip_mid - fwd_lever * 0.010 + dorsal_up * 0.026,
            fwd_lever * 0.030,
            bar_dir * 0.038,
            dorsal_up * 0.012,
            6,
            12,
        );
        // Flared MotoGP protective gauntlet cuff overlapping the leather suit sleeve
        b.add_elliptical_limb(
            &[
                grip_mid - fwd_lever * 0.030 + dorsal_up * 0.014,
                wrist,
                gauntlet_end,
            ],
            &[(0.036, 0.026), (0.040, 0.032), (0.048, 0.042)],
            Vec3::Z,
            8,
            14,
            true,
        );
        b.mirror_y_since(mark);
    }

    // 3. Forearm racing suit leathers extending back/outward out of lower frame corners
    b.begin_material(mat_leather("forearm_suit_leather", srgb_rgb(26, 28, 33)));
    {
        let mark = b.mark();
        b.add_elliptical_limb(
            &[gauntlet_end + v3(0.012, -0.004, 0.004), forearm_end],
            &[(0.044, 0.040), (0.056, 0.052)],
            Vec3::Z,
            6,
            14,
            true,
        );
        b.mirror_y_since(mark);
    }

    // 4. Red racing stripe & wrist strap accent on gauntlet/forearm
    b.begin_material(mat_leather("glove_accent_red", srgb_hex(0xD81820)));
    {
        let mark = b.mark();
        // Velcro wrist retention strap ring
        b.add_elliptical_limb(
            &[wrist + v3(0.008, -0.002, 0.002), wrist - v3(0.012, -0.004, 0.003)],
            &[(0.0415, 0.0335), (0.0425, 0.0345)],
            Vec3::Z,
            3,
            14,
            false,
        );
        // Forearm leather racing stripe along outer ridge
        b.add_spline_tube(
            &[
                gauntlet_end + v3(-0.005, 0.036, 0.022),
                forearm_end + v3(0.0, 0.044, 0.026),
            ],
            5,
            8,
            |_| 0.012,
            true,
        );
        b.mirror_y_since(mark);
    }

    // 5. Molded carbon-fibre knuckle armor & ulna gauntlet slider pods!
    b.begin_material(mat_carbon("glove_knuckle_carbon", carbon_tex));
    {
        let mark = b.mark();
        // 4 sculpted carbon main knuckle domes across the dorsal ridge
        for ki in 0..4 {
            let s = 0.22 + ki as f32 * 0.19;
            let kc = lg.inner.lerp(lg.outer, s) + dorsal_up * 0.032 + fwd_lever * 0.006;
            b.add_ellipsoid(
                kc,
                fwd_lever * 0.012,
                bar_dir * 0.010,
                dorsal_up * 0.008,
                5,
                8,
            );
        }
        // Carbon wrist/ulna impact protector shell on outer gauntlet
        let ulna = wrist.lerp(gauntlet_end, 0.45) + dorsal_up * 0.028 + bar_dir * 0.018;
        b.add_ellipsoid(
            ulna,
            (gauntlet_end - wrist).normalize() * 0.034,
            bar_dir * 0.020,
            dorsal_up * 0.012,
            6,
            10,
        );
        b.mirror_y_since(mark);
    }

    b.finish()
}
