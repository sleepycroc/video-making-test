//! Rider and machine channels sampled in time: lean, hang-off, tuck, throttle,
//! brake, gear/rpm with quickshifter and blipped downshifts, chassis pitch.

use crate::bike::{Bike, G, LIMITER_RPM, SHIFT_RPM};
use crate::timeline::{Kin, Run, Timeline};
use common::BikeState;

const DOWNSHIFT_RPM: f64 = 14_800.0;
const LUG_RPM: f64 = 8_500.0;
const SHIFT_GAP: f64 = 0.22;
const DIVE_DEG_PER_G: f64 = 2.05;
const SQUAT_DEG_PER_G: f64 = 0.45;
const WHEELIE_DEG: [f64; 3] = [5.0, 3.3, 1.8];

fn hash(x: i64, seed: u32) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (seed as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h % 1_000_000) as f64 / 500_000.0 - 1.0
}

/// Smooth value noise in [-1, 1] with unit feature size, repeating every
/// `period` units (`i64::MAX` for no repeat).
pub fn noise(x: f64, period: i64, seed: u32) -> f64 {
    let i = x.floor() as i64;
    let f = x - i as f64;
    let w = f * f * (3.0 - 2.0 * f);
    hash(i.rem_euclid(period), seed) * (1.0 - w) + hash((i + 1).rem_euclid(period), seed) * w
}

fn lag(x: &mut f64, target: f64, tau: f64, dt: f64) {
    *x += (target - *x) * (dt / (tau + dt));
}

fn rate_limit(x: &mut [f64], step: f64) {
    for k in 1..x.len() {
        x[k] = x[k].clamp(x[k - 1] - step, x[k - 1] + step);
    }
    for k in (0..x.len().saturating_sub(1)).rev() {
        x[k] = x[k].clamp(x[k + 1] - step, x[k + 1] + step);
    }
}

/// `count` states at `dt` spacing starting at `t_start` on the run's own clock;
/// the `t` field is the clip time (k * dt).
pub fn states(run: &Run, tl: &Timeline, t_start: f64, count: usize, dt: f64, seed: u32) -> Vec<BikeState> {
    let kin: Vec<Kin> = (0..count).map(|k| tl.at(run, t_start + k as f64 * dt)).collect();
    let mut lean: Vec<f64> = kin.iter().map(|k| k.lean).collect();
    rate_limit(&mut lean, run.bike.roll_rate * 1.1 * dt);
    let window = (0.6 / dt) as usize;
    let mut hang_target: Vec<f64> = (0..count)
        .map(|k| {
            let w = &lean[k..(k + window).min(count)];
            let peak = w.iter().copied().fold(0.0, |m: f64, x| if x.abs() > m.abs() { x } else { m });
            (peak / 0.35f64).clamp(-1.0, 1.0)
        })
        .collect();
    rate_limit(&mut hang_target, 4.0 * dt);

    let bike = &run.bike;
    let mut out = Vec::with_capacity(count);
    let first = kin[0];
    let mut gear = (1..=6u8).find(|&g| Bike::rpm(first.v, g) <= SHIFT_RPM).unwrap_or(6);
    let (mut last_shift, mut blip, mut rpm) = (-1.0, 0.0, Bike::rpm(first.v, gear));
    let (mut thr, mut brk, mut hang, mut tuck) = (1.0, 0.0, 0.0, 1.0);
    let (mut susp, mut susp_rate, mut wheelie) = (0.0, 0.0, 0.0);
    for (k, q) in kin.iter().enumerate() {
        let t = k as f64 * dt;
        let r = Bike::rpm(q.v, gear);
        if gear < 6 && r >= SHIFT_RPM && q.tyre > 0.0 {
            gear += 1;
            last_shift = t;
        } else if gear > 1
            && t - last_shift > SHIFT_GAP
            && ((q.tyre < -1.5 && Bike::rpm(q.v, gear - 1) <= DOWNSHIFT_RPM) || r < LUG_RPM)
        {
            gear -= 1;
            blip = 450.0;
            last_shift = t;
        }
        blip *= (-dt / 0.08f64).exp();

        let thr_raw = if q.tyre > 0.05 { (q.tyre / bike.drive_accel(q.v)).clamp(0.0, 1.0) } else { 0.0 };
        let brk_raw = if q.tyre < -0.3 { (-q.tyre / (bike.stoppie * G)).clamp(0.0, 1.0) } else { 0.0 };
        lag(&mut thr, thr_raw, 0.05, dt);
        lag(&mut brk, brk_raw, 0.04, dt);

        let slip = if gear <= 3 { 0.04 * thr * (1.0 - lean[k].abs() / 1.1).max(0.0) } else { 0.01 * thr };
        let rpm_target = (Bike::rpm(q.v, gear) * (1.0 + slip) + blip).clamp(3_500.0, LIMITER_RPM + 50.0);
        lag(&mut rpm, rpm_target, 0.025, dt);

        let a_g = q.ax / G;
        let target = if a_g < 0.0 { DIVE_DEG_PER_G * a_g } else { SQUAT_DEG_PER_G * a_g };
        let wn = 2.0 * std::f64::consts::PI * 1.6;
        susp_rate += (wn * wn * (target - susp) - 2.0 * 0.6 * wn * susp_rate) * dt;
        susp += susp_rate * dt;

        let wl = bike.wheelie_limit(q.v, G);
        let wheelie_target = if gear <= 3 && q.tyre > 0.0 && !q.after_flag {
            let drive = ((q.tyre - 0.88 * wl) / (0.12 * wl)).clamp(0.0, 1.0);
            let upright = ((0.35 - lean[k].abs()) / 0.15).clamp(0.0, 1.0);
            let event = 0.75 + 0.25 * hash((q.s / 150.0).floor() as i64, seed);
            WHEELIE_DEG[gear as usize - 1] * drive * upright * event
        } else {
            0.0
        };
        let wheelie_tau = if wheelie_target > wheelie { 0.18 } else { 0.30 };
        lag(&mut wheelie, wheelie_target, wheelie_tau, dt);
        let speed_f = (q.v / 40.0).min(1.0);
        let bumps = speed_f * (0.10 * noise(q.s / 7.0, i64::MAX, seed) + 0.05 * noise(q.s / 2.3, i64::MAX, seed + 1));
        let pitch_deg = susp + wheelie + bumps;

        lag(&mut hang, hang_target[k], 0.12, dt);
        let tuck_target = if q.after_flag && t_start + t > tl.lap_time + 1.0 {
            0.15
        } else if brk > 0.15 && lean[k].abs() < 0.26 {
            0.3
        } else if lean[k].abs() < 0.15 && thr > 0.7 && q.v > 40.0 {
            1.0
        } else {
            0.55
        };
        lag(&mut tuck, tuck_target, 0.25, dt);

        out.push(BikeState {
            t,
            s: q.s,
            pos: q.pos,
            heading: q.heading,
            lean: lean[k],
            pitch: pitch_deg.to_radians(),
            road_pitch: q.grade,
            speed: q.v,
            gear,
            rpm,
            throttle: thr,
            brake: brk,
            offset: q.off,
            hang_off: hang,
            tuck,
        });
    }
    out
}
