//! Engine voice: per-cylinder combustion pulses placed on the crank angle,
//! fed into a two-bank exhaust waveguide, megaphone formants and load-driven
//! saturation, plus intake roar and gear-train whine for the player bike.

use crate::dsp::{DcBlock, Delay, OnePole, Rng, Svf, FS};
use common::Team;

/// Speed of sound in hot exhaust gas (m/s).
const GAS_C: f32 = 520.0;
const GEARBOX_TEETH: [f64; 6] = [13.0, 16.0, 18.0, 20.0, 22.0, 23.0];

#[derive(Clone, Copy)]
pub struct EngineSpec {
    /// Firing angles within the 720 degree four-stroke cycle, in firing order.
    pub firing_deg: [f64; 4],
    /// Exhaust bank of each entry of `firing_deg`.
    pub bank: [usize; 4],
    /// Header + pipe length per bank (m).
    pub pipe_len: [f32; 2],
    /// Player bike: adds intake roar and mechanical whine.
    pub full: bool,
}

impl EngineSpec {
    pub fn for_team(team: Team, full: bool) -> Self {
        // Ducati Desmosedici / Panigale V4 "Twin Pulse": 90 deg V4 with 70 deg
        // offset crankpins, firing order 1-2-4-3 at 0, 90, 290, 380 deg
        // (front bank = cylinders 1, 2; rear bank = 4, 3).
        let twin_pulse = ([0.0, 90.0, 290.0, 380.0], [0, 0, 1, 1]);
        // Yamaha M1 crossplane inline four: 270-180-90-180 intervals.
        let crossplane = ([0.0, 270.0, 450.0, 540.0], [0, 1, 1, 0]);
        // Generic irregular-fire 90 deg V4 for the other manufacturers.
        let v4 = ([0.0, 90.0, 360.0, 450.0], [0, 1, 0, 1]);
        let ((firing_deg, bank), pipe_len) = match team {
            Team::DucatiLenovo | Team::Vr46 => (twin_pulse, [0.78, 0.92]),
            Team::Yamaha => (crossplane, [0.85, 0.85]),
            Team::Ktm | Team::Aprilia | Team::Honda => (v4, [0.74, 0.88]),
        };
        EngineSpec { firing_deg, bank, pipe_len, full }
    }
}

#[derive(Clone, Copy, Default)]
pub struct EngineInput {
    pub rpm: f64,
    /// Throttle/butterfly opening 0..1.
    pub load: f32,
    /// Quickshifter ignition cut: a clean hole, no combustion and no pops.
    pub cut: bool,
    /// Probability that a firing event is skipped (limiter, traction control).
    pub misfire: f32,
    /// Probability of an exhaust pop per overrun firing event.
    pub pop_rate: f32,
    /// One-shot crack at the end of an upshift cut.
    pub crack: bool,
    pub gear: u8,
}

struct Pulse {
    /// Samples since onset; negative = scheduled.
    age: f32,
    amp: f32,
    tau: f32,
    decay: f32,
    noise: f32,
    bank: usize,
}

pub struct Engine {
    spec: EngineSpec,
    theta: f64,
    rng: Rng,
    pulses: Vec<Pulse>,
    pipes: [Delay; 2],
    pipe_lp: [OnePole; 2],
    pipe_dc: [DcBlock; 2],
    formants: [Svf; 4],
    hollow: OnePole,
    intake_env: OnePole,
    intake_bp: Svf,
    mech_phase: [f64; 3],
    out_dc: [DcBlock; 2],
}

impl Engine {
    pub fn new(spec: EngineSpec, seed: u64) -> Self {
        Engine {
            spec,
            theta: 0.0,
            rng: Rng::new(seed),
            pulses: Vec::with_capacity(32),
            pipes: [Delay::new(1024), Delay::new(1024)],
            pipe_lp: Default::default(),
            pipe_dc: Default::default(),
            formants: Default::default(),
            hollow: OnePole::default(),
            intake_env: OnePole::default(),
            intake_bp: Svf::default(),
            mech_phase: [0.0; 3],
            out_dc: Default::default(),
        }
    }

    pub fn process(&mut self, inp: &EngineInput) -> [f32; 2] {
        let load = inp.load.clamp(0.0, 1.0);
        let rpm = inp.rpm.max(1_100.0);
        let prev = self.theta;
        self.theta += rpm * 6.0 / FS as f64;
        for c in 0..4 {
            let a = self.spec.firing_deg[c];
            if (prev - a).rem_euclid(720.0) > (self.theta - a).rem_euclid(720.0) {
                self.fire(c, inp, load);
            }
        }
        self.theta = self.theta.rem_euclid(720.0);
        if inp.crack {
            for b in 0..2 {
                let amp = 1.8 + 0.8 * self.rng.uniform();
                self.pop(b, amp, 0.0);
            }
        }
        let (exc, intake_drive) = self.excitation();
        let rad = self.exhaust(exc, load);
        let main = self.megaphone(rad[0] + rad[1], load, rpm);
        let width = 0.12 * (rad[0] - rad[1]) * (0.3 + 0.7 * load);
        let mut out = [main + width, main - width];
        if self.spec.full {
            let roar = self.intake(intake_drive, load, rpm);
            let mech = self.mechanical(rpm, load, inp.gear);
            out[0] += 0.9 * roar + mech;
            out[1] += roar + 0.9 * mech;
        }
        [self.out_dc[0].process(out[0]), self.out_dc[1].process(out[1])]
    }

    fn fire(&mut self, c: usize, inp: &EngineInput, load: f32) {
        if inp.cut {
            return;
        }
        let bank = self.spec.bank[c];
        if self.rng.uniform() < inp.misfire {
            // Unburnt charge reaching the hot header ignites late: pop.
            if self.rng.uniform() < 0.25 + inp.pop_rate {
                let (amp, delay) = (0.8 + 1.4 * self.rng.uniform(), self.rng.uniform() * 0.006);
                self.pop(bank, amp, delay);
            }
            return;
        }
        let amp = (0.3 + 0.7 * load.powf(0.8)) * (1.0 + 0.07 * self.rng.gauss());
        let tau = (0.000_22 + 0.000_30 * load) * FS;
        self.pulses.push(Pulse { age: 0.0, amp, tau, decay: tau * 6.0, noise: 0.10 + 0.30 * load, bank });
        if load < 0.08 && self.rng.uniform() < inp.pop_rate {
            let (amp, delay) = (0.5 + 1.3 * self.rng.uniform(), 0.002 + self.rng.uniform() * 0.012);
            self.pop(bank, amp, delay);
        }
    }

    fn pop(&mut self, bank: usize, amp: f32, delay_s: f32) {
        let tau = 0.000_12 * FS;
        self.pulses.push(Pulse { age: -delay_s * FS, amp, tau, decay: 0.002_5 * FS, noise: 1.2, bank });
    }

    /// Pressure excitation per bank and the summed pulse envelope for the intake.
    fn excitation(&mut self) -> ([f32; 2], f32) {
        let mut exc = [0.0f32; 2];
        let mut env = 0.0;
        for p in &mut self.pulses {
            if p.age >= 0.0 {
                let x = p.age / p.tau;
                let shape = x * (1.0 - x).exp();
                let hiss = p.noise * self.rng.bipolar() * (-p.age / p.decay).exp();
                exc[p.bank] += p.amp * (shape + hiss);
                env += p.amp * shape;
            }
            p.age += 1.0;
        }
        self.pulses.retain(|p| p.age < (p.tau * 40.0).max(p.decay * 8.0));
        (exc, env)
    }

    /// Quarter-wave pipe per bank: closed at the valve, inverting open end.
    fn exhaust(&mut self, exc: [f32; 2], load: f32) -> [f32; 2] {
        let r = -(0.55 + 0.25 * (1.0 - load));
        let a = OnePole::coef(2_500.0 + 3_500.0 * load);
        let mut rad = [0.0f32; 2];
        for b in 0..2 {
            let round_trip = self.spec.pipe_len[b] * 2.0 / GAS_C * FS;
            let fb = self.pipe_lp[b].lp(self.pipes[b].read(round_trip), a);
            let y = exc[b] + r * fb;
            self.pipes[b].write(y);
            rad[b] = self.pipe_dc[b].process(y);
        }
        rad
    }

    /// Open megaphone bark: body + formants, saturation growing with load,
    /// darker and hollower on overrun.
    fn megaphone(&mut self, m: f32, load: f32, rpm: f64) -> f32 {
        let f = &mut self.formants;
        let body = f[0].process(m, 105.0, 0.9).bp;
        let f1 = f[1].process(m, 480.0 + rpm as f32 * 0.012, 2.2).bp;
        let f2 = f[2].process(m, 1_350.0, 3.0).bp;
        let f3 = f[3].process(m, 2_900.0, 4.0).bp;
        let bark = 0.5 * m
            + 1.2 * body
            + (0.5 + 0.9 * load) * f1
            + (0.25 + 0.8 * load) * f2
            + (0.1 + 0.6 * load) * f3;
        let drive = 1.0 + 3.0 * load;
        let sat = (bark * drive).tanh() / drive.sqrt();
        let dark = self.hollow.lp(sat, OnePole::coef(1_800.0 + 14_000.0 * load.powf(0.7)));
        let rpm_n = (rpm as f32 / 16_000.0).min(1.15);
        dark * (0.45 + 0.55 * load) * (0.35 + 0.65 * rpm_n)
    }

    fn intake(&mut self, drive: f32, load: f32, rpm: f64) -> f32 {
        let env = self.intake_env.lp(drive, OnePole::coef(120.0));
        let rpm_n = rpm as f32 / 16_000.0;
        let noise = self.rng.bipolar();
        let band = self.intake_bp.process(noise, 250.0 + rpm as f32 * 0.035, 1.2).bp;
        band * env * load * rpm_n.powf(1.5) * 3.0
    }

    /// Straight-cut primary gears, gear-driven cams and the gearbox mesh.
    fn mechanical(&mut self, rpm: f64, load: f32, gear: u8) -> f32 {
        let crank_hz = rpm / 60.0;
        let teeth = GEARBOX_TEETH[usize::from(gear.clamp(1, 6) - 1)];
        let freqs = [crank_hz * 27.0, crank_hz * 0.5 * 42.0, crank_hz / 1.85 * teeth];
        let rpm_n = rpm as f32 / 16_000.0;
        let amps = [0.010 * rpm_n * rpm_n, 0.005 * rpm_n * rpm_n, 0.007 * rpm_n * (1.2 - load)];
        let mut sum = 0.0;
        for i in 0..3 {
            self.mech_phase[i] = (self.mech_phase[i] + freqs[i] / FS as f64).fract();
            let ph = self.mech_phase[i] * std::f64::consts::TAU;
            sum += amps[i] * (ph.sin() as f32 + 0.25 * (2.0 * ph).sin() as f32);
        }
        sum
    }
}
