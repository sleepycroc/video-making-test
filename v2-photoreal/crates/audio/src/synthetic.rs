//! `--synthetic` telemetry: full-throttle run through gears 1-6 to 350 km/h
//! (bouncing off the limiter once in 4th), hard braking with downshifts, a
//! slow right-hander over the apex kerb, then a traction-limited exit. Two
//! rivals shadow the player's line: one gets overtaken, one follows.

use common::{BikeState, BikeTrack, KerbSpan, Team, Telemetry};
use std::f64::consts::PI;

const RATE: f64 = 100.0;
const MASS: f64 = 230.0;
/// Speed (m/s) at 17 500 rpm in each gear.
const V_TOP: [f64; 6] = [33.3, 45.8, 57.0, 69.4, 83.3, 97.5];
const SHIFT_RPM: f64 = 17_200.0;
const LIMIT_RPM: f64 = 18_000.0;
pub const HALF_WIDTH: f64 = 6.0;

pub struct Synthetic {
    pub telemetry: Telemetry,
    pub kerbs: Vec<KerbSpan>,
    pub length: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Accel,
    Brake,
    Corner,
    Exit,
}

fn rpm_per_ms(gear: u8) -> f64 {
    17_500.0 / V_TOP[usize::from(gear) - 1]
}

fn drive(v: f64, gear: u8, throttle: f64, lean: f64) -> f64 {
    let rpm = v * rpm_per_ms(gear);
    let power = 205e3 * (0.45 + 0.55 * (rpm / 17_500.0).min(1.0)) * throttle;
    (power / (MASS * v.max(5.0))).min(9.5 * (1.0 - 0.75 * lean.sin()))
}

pub fn generate() -> Synthetic {
    let dt = 1.0 / RATE;
    let mut st = BikeState { speed: 14.0, gear: 1, tuck: 1.0, ..Default::default() };
    let (mut phase, mut phase_t, mut t): (Phase, f64, f64) = (Phase::Accel, 0.0, 0.0);
    let (mut cut_left, mut limiter_hold, mut top_hold, mut last_down) = (0.0, 0.0, 0.0, -1.0);
    let mut kerbs = Vec::new();
    let mut states = Vec::new();
    loop {
        let v = st.speed;
        let drag = 0.5 * 1.2 * 0.32 * v * v / MASS + 0.2;
        let (mut throttle, mut brake, mut lean, mut offset) = (0.0, 0.0, 0.0, 0.0);
        let mut a;
        match phase {
            Phase::Accel | Phase::Exit => {
                if phase == Phase::Exit {
                    lean = 0.95 * (1.0 - phase_t / 2.5).max(0.0);
                    throttle = (0.2 + phase_t / 0.7).min(1.0);
                } else {
                    throttle = (0.6 + phase_t / 0.5).min(1.0);
                }
                a = if cut_left > 0.0 { -drag } else { drive(v, st.gear, throttle, lean) - drag };
                cut_left -= dt;
                let rpm = v * rpm_per_ms(st.gear);
                if st.gear < 6 && rpm >= SHIFT_RPM {
                    if st.gear == 4 && limiter_hold < 0.3 {
                        if rpm >= LIMIT_RPM - 25.0 {
                            a = a.min(0.0);
                            limiter_hold += dt;
                        }
                    } else {
                        st.gear += 1;
                        cut_left = 0.03;
                    }
                }
                if st.gear == 6 && v >= 96.5 {
                    a = a.min(0.0);
                    top_hold += dt;
                }
                if phase == Phase::Accel && top_hold > 0.8 {
                    (phase, phase_t) = (Phase::Brake, 0.0);
                }
                if phase == Phase::Exit && phase_t > 6.5 {
                    break;
                }
            }
            Phase::Brake => {
                brake = (phase_t / 0.12).min(1.0);
                a = -12.5 * brake - drag;
                lean = 0.95 * ((42.0 - v) / 16.0).clamp(0.0, 1.0);
                if st.gear > 1 && v * rpm_per_ms(st.gear - 1) < 16_000.0 && t - last_down > 0.35 {
                    st.gear -= 1;
                    last_down = t;
                }
                if v <= 26.0 {
                    (phase, phase_t) = (Phase::Corner, 0.0);
                    kerbs.push(KerbSpan { s_start: st.s + 0.6 * v, s_end: st.s + 1.6 * v, side: 1, width: 1.2 });
                }
            }
            Phase::Corner => {
                a = 0.0;
                throttle = 0.12;
                lean = 0.95;
                if (0.4..1.8).contains(&phase_t) {
                    offset = 7.0 * (PI * (phase_t - 0.4) / 1.4).sin();
                }
                if phase_t > 2.2 {
                    (phase, phase_t) = (Phase::Exit, 0.0);
                }
            }
        }
        st.t = t;
        st.throttle = throttle;
        st.brake = brake;
        st.lean = lean;
        st.offset = offset;
        st.hang_off = lean / 0.95;
        st.tuck = if brake > 0.0 || lean > 0.3 { 0.2 } else { 1.0 };
        st.rpm = v * rpm_per_ms(st.gear);
        st.pitch = if a > 7.5 && st.gear <= 2 && throttle > 0.9 { ((a - 7.5) * 0.04).min(0.12) } else { 0.0 };
        states.push(st);

        st.speed = (v + a * dt).max(5.0);
        if lean > 0.01 {
            st.heading -= 9.81 * lean.tan() / v * dt;
        }
        st.pos[0] += v * st.heading.cos() * dt;
        st.pos[1] += v * st.heading.sin() * dt;
        st.s += v * dt;
        t += dt;
        phase_t += dt;
    }
    let duration = t - dt;
    let length = st.s + 1_000.0;
    let rivals = vec![
        shadow(&states, "Synthetic Overtaken", 33, Team::Ktm, |t| 0.9 - 1.8 * t / duration, 1.6),
        shadow(&states, "Synthetic Follower", 12, Team::Aprilia, |_| -0.45, -1.2),
    ];
    let player = BikeTrack { rider: "Synthetic Player".into(), number: 63, team: Team::DucatiLenovo, states };
    let telemetry = Telemetry { sample_rate: RATE, lap_time: duration, clip_duration: duration, player, rivals };
    Synthetic { telemetry, kerbs, length }
}

/// A rival on the player's line, `lead(t)` seconds ahead and `lateral` m to the left.
fn shadow(
    player: &[BikeState],
    rider: &str,
    number: u32,
    team: Team,
    lead: impl Fn(f64) -> f64,
    lateral: f64,
) -> BikeTrack {
    let states = player
        .iter()
        .map(|p| {
            let mut st = Telemetry::sample(player, RATE, p.t + lead(p.t));
            st.t = p.t;
            st.pos[0] -= st.heading.sin() * lateral;
            st.pos[1] += st.heading.cos() * lateral;
            st.offset -= lateral;
            st
        })
        .collect();
    BikeTrack { rider: rider.into(), number, team, states }
}
