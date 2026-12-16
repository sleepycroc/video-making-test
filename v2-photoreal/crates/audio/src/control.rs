//! Turns telemetry into per-sample engine inputs: quickshifter cuts, auto-blip
//! downshifts, overrun pops, rev limiter and traction/anti-wheelie stutter.

use crate::dsp::{OnePole, Rng, ValueNoise, FS};
use crate::engine::{Engine, EngineInput, EngineSpec};
use common::{BikeState, BikeTrack, Telemetry};

/// Rev limiter: rpm pinned flat near the top of the range at full throttle.
const LIMITER_MIN_RPM: f64 = 17_500.0;
const LIMITER_FLAT_RPM_S: f64 = 150.0;
const LIMITER_HOLD_S: f64 = 0.03;
/// Quickshifter ignition cut window around the gear change (~34 ms).
const CUT_BEFORE: f64 = 0.012;
const CUT_AFTER: f64 = 0.022;

pub struct Shifts {
    pub up: Vec<f64>,
    pub down: Vec<f64>,
}

pub fn detect_shifts(states: &[BikeState]) -> Shifts {
    let mut shifts = Shifts { up: Vec::new(), down: Vec::new() };
    for w in states.windows(2) {
        let t = 0.5 * (w[0].t + w[1].t);
        if w[1].gear > w[0].gear && w[0].gear > 0 {
            shifts.up.push(t);
        } else if w[1].gear < w[0].gear && w[1].gear > 0 {
            shifts.down.push(t);
        }
    }
    shifts
}

struct Controller {
    shifts: Shifts,
    up_i: usize,
    down_i: usize,
    load: OnePole,
    rng: Rng,
    tc_gate: ValueNoise,
    prev_rpm: f64,
    pinned_s: f64,
}

impl Controller {
    fn input(&mut self, t: f64, st: &BikeState) -> EngineInput {
        let up = &self.shifts.up;
        let mut crack = false;
        while self.up_i < up.len() && t > up[self.up_i] + CUT_AFTER {
            crack = true;
            self.up_i += 1;
        }
        let cut = self.up_i < up.len() && t >= up[self.up_i] - CUT_BEFORE;

        let down = &self.shifts.down;
        while self.down_i < down.len() && t > down[self.down_i] + 0.6 {
            self.down_i += 1;
        }
        let (mut blip, mut after) = (0.0f32, 0.0f32);
        for &d in down.iter().skip(self.down_i).take(2) {
            let (b, a) = blip_shape(t - d);
            blip = blip.max(b);
            after = after.max(a);
        }

        let throttle = st.throttle.clamp(0.0, 1.0) as f32;
        let smooth = self.load.lp(throttle, OnePole::coef(20.0));
        let rpm = st.rpm + 1_100.0 * f64::from(blip);
        let load = smooth.max(0.55 * blip);

        let mut pop_rate = 0.25 * after;
        if throttle < 0.08 {
            pop_rate += 0.03 + 0.06 * (rpm / 16_000.0) as f32 + 0.04 * st.brake as f32;
        }
        let slope = (st.rpm - self.prev_rpm) * f64::from(FS);
        self.prev_rpm = st.rpm;
        let pinned = st.rpm >= LIMITER_MIN_RPM && slope.abs() < LIMITER_FLAT_RPM_S && st.throttle > 0.85;
        self.pinned_s = if pinned { self.pinned_s + 1.0 / f64::from(FS) } else { 0.0 };
        let mut misfire = 0.0f32;
        if self.pinned_s > LIMITER_HOLD_S {
            misfire = 0.55;
            pop_rate += 0.1;
        }
        let gate = if self.tc_gate.next(9.0, &mut self.rng) > 0.1 { 1.0 } else { 0.0 };
        misfire = misfire.max(0.5 * tc_severity(st) * gate);
        EngineInput { rpm, load, cut, misfire, pop_rate, crack, gear: st.gear }
    }
}

/// (rpm/load blip, pop likelihood) around a downshift at `dt = 0`.
fn blip_shape(dt: f64) -> (f32, f32) {
    let blip = if (-0.05..0.0).contains(&dt) {
        (dt + 0.05) / 0.05
    } else if (0.0..0.15).contains(&dt) {
        (-dt / 0.04).exp()
    } else {
        0.0
    };
    let after = if (0.0..0.6).contains(&dt) { (-dt / 0.25).exp() } else { 0.0 };
    (blip as f32, after as f32)
}

/// Traction control on slow, leaned exits; anti-wheelie when the nose lifts.
pub fn tc_severity(st: &BikeState) -> f32 {
    let thr = ((st.throttle - 0.55) / 0.45).clamp(0.0, 1.0);
    let lean = ((st.lean.abs() - 0.45) / 0.35).clamp(0.0, 1.0);
    let slow = if st.speed < 50.0 { 1.0 } else { 0.0 };
    let wheelie = ((st.pitch - 0.06) / 0.08).clamp(0.0, 1.0) * thr;
    (thr * lean * slow).max(wheelie) as f32
}

/// Renders one bike's engine at the bike (no propagation), stereo.
pub fn render_voice(track: &BikeTrack, rate: f64, n: usize, spec: EngineSpec, seed: u64) -> Vec<[f32; 2]> {
    let mut ctl = Controller {
        shifts: detect_shifts(&track.states),
        up_i: 0,
        down_i: 0,
        load: OnePole::default(),
        rng: Rng::new(seed ^ 0x5EED),
        tc_gate: ValueNoise::default(),
        prev_rpm: 0.0,
        pinned_s: 0.0,
    };
    let mut engine = Engine::new(spec, seed);
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(FS);
            let st = Telemetry::sample(&track.states, rate, t);
            let inp = ctl.input(t, &st);
            engine.process(&inp)
        })
        .collect()
}
