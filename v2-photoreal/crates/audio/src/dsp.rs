//! Small DSP building blocks shared by every synthesis layer.

use std::f32::consts::PI;

pub const FS: f32 = 48_000.0;

/// xorshift64* - deterministic, allocation free noise source.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in [-1, 1).
    pub fn bipolar(&mut self) -> f32 {
        self.uniform() * 2.0 - 1.0
    }

    /// Approximately unit-variance gaussian.
    pub fn gauss(&mut self) -> f32 {
        (self.uniform() + self.uniform() + self.uniform() + self.uniform() - 2.0) * 1.732
    }
}

/// One-pole lowpass / smoother.
#[derive(Default)]
pub struct OnePole {
    y: f32,
}

impl OnePole {
    pub fn coef(fc: f32) -> f32 {
        1.0 - (-2.0 * PI * fc / FS).exp()
    }

    pub fn lp(&mut self, x: f32, a: f32) -> f32 {
        self.y += a * (x - self.y);
        self.y
    }
}

/// Topology-preserving state variable filter (Simper).
#[derive(Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

pub struct SvfOut {
    pub low: f32,
    /// Unity-peak bandpass.
    pub bp: f32,
}

impl Svf {
    pub fn process(&mut self, x: f32, fc: f32, q: f32) -> SvfOut {
        let g = (PI * fc.min(FS * 0.45) / FS).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        SvfOut { low: v2, bp: k * v1 }
    }
}

#[derive(Default)]
pub struct DcBlock {
    x1: f32,
    y1: f32,
}

impl DcBlock {
    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + 0.995 * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// Circular delay line with linear fractional reads.
pub struct Delay {
    buf: Vec<f32>,
    w: usize,
}

impl Delay {
    pub fn new(len: usize) -> Self {
        Delay { buf: vec![0.0; len.next_power_of_two()], w: 0 }
    }

    /// Value written `d` samples ago (`d >= 1`).
    pub fn read(&self, d: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let i = d.floor() as usize;
        let f = d - i as f32;
        let a = self.buf[self.w.wrapping_sub(i) & mask];
        let b = self.buf[self.w.wrapping_sub(i + 1) & mask];
        a + (b - a) * f
    }

    pub fn write(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) & (self.buf.len() - 1);
    }
}

/// Smooth random wobble in [-1, 1] (smoothstep-interpolated value noise).
#[derive(Clone, Copy, Default)]
pub struct ValueNoise {
    phase: f32,
    a: f32,
    b: f32,
}

impl ValueNoise {
    pub fn next(&mut self, rate_hz: f32, rng: &mut Rng) -> f32 {
        self.phase += rate_hz / FS;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.a = self.b;
            self.b = rng.bipolar();
        }
        let s = self.phase * self.phase * (3.0 - 2.0 * self.phase);
        self.a + (self.b - self.a) * s
    }
}

/// Gain that brings uniform white noise through a filter with equivalent
/// noise bandwidth `enbw` (Hz) to roughly unit RMS.
pub fn noise_norm(enbw: f32) -> f32 {
    1.732 * (FS / (2.0 * enbw)).sqrt()
}
