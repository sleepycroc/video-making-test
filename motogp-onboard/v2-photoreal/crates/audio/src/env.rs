//! Environment around the onboard microphone: speed-driven wind hiss with
//! gusts, low-frequency buffeting, tyre and road roar, kerb rumble.

use crate::dsp::{noise_norm, OnePole, Rng, Svf, ValueNoise, FS};
use common::{KerbSpan, Telemetry, TrackAsset};

/// Speed that maps to full wind level (350 km/h).
const V_REF: f64 = 97.2;
/// Ridge spacing of a kerb (m).
const RIDGE_M: f32 = 0.3;

pub struct KerbMap {
    s: Vec<f64>,
    half_left: Vec<f64>,
    half_right: Vec<f64>,
    length: f64,
    kerbs: Vec<KerbSpan>,
}

impl KerbMap {
    pub fn from_track(track: &TrackAsset) -> Self {
        KerbMap {
            s: track.points.iter().map(|p| p.s).collect(),
            half_left: track.points.iter().map(|p| p.half_left).collect(),
            half_right: track.points.iter().map(|p| p.half_right).collect(),
            length: track.length,
            kerbs: track.kerbs.clone(),
        }
    }

    pub fn uniform(half: f64, length: f64, kerbs: Vec<KerbSpan>) -> Self {
        KerbMap { s: vec![0.0], half_left: vec![half], half_right: vec![half], length, kerbs }
    }

    pub fn on_kerb(&self, s: f64, offset: f64) -> bool {
        let s = s.rem_euclid(self.length);
        let i = self.s.partition_point(|&x| x <= s).saturating_sub(1);
        self.kerbs.iter().any(|k| {
            let inside = if k.s_start <= k.s_end {
                (k.s_start..=k.s_end).contains(&s)
            } else {
                s >= k.s_start || s <= k.s_end
            };
            let (half, lateral) = if k.side > 0 { (self.half_right[i], offset) } else { (self.half_left[i], -offset) };
            inside && lateral > half && lateral < half + k.width + 0.5
        })
    }
}

pub fn render(tel: &Telemetry, kerbs: Option<&KerbMap>, n: usize) -> Vec<[f32; 2]> {
    let mut rng = Rng::new(7);
    let mut hiss: [Svf; 2] = Default::default();
    let mut hiss_hp: [OnePole; 2] = Default::default();
    let (mut buffet, mut buffet2) = (Svf::default(), Svf::default());
    let (mut tyre, mut road, mut kerb_f) = (Svf::default(), Svf::default(), Svf::default());
    let mut kerb_env = OnePole::default();
    let mut gust = [ValueNoise::default(); 3];
    let mut kerb_phase = 0.0f32;
    let (a_hp, a_kerb) = (OnePole::coef(120.0), OnePole::coef(25.0));
    (0..n)
        .map(|i| {
            let st = Telemetry::sample(&tel.player.states, tel.sample_rate, i as f64 / f64::from(FS));
            let v = (st.speed / V_REF).max(0.0) as f32;
            let g_slow = gust[0].next(1.3, &mut rng);
            let g_fast = gust[1].next(5.5, &mut rng);
            let g_buffet = gust[2].next(3.0, &mut rng);

            let fc = 700.0 + 7_500.0 * v.min(1.2);
            let hiss_amp = 0.45 * v.powf(2.6) * (1.0 + 0.35 * g_slow + 0.18 * g_fast) * noise_norm(fc);
            let mut out = [0.0f32; 2];
            for (c, o) in out.iter_mut().enumerate() {
                let x = hiss[c].process(rng.bipolar(), fc, 0.7).low;
                let side = 1.0 + 0.1 * (c as f32 - 0.5) * g_fast;
                *o = (x - hiss_hp[c].lp(x, a_hp)) * hiss_amp * side;
            }

            let low = buffet.process(rng.bipolar(), 55.0, 0.7).low;
            let rumble = buffet2.process(low, 90.0, 0.7).low * noise_norm(45.0) * 0.6 * v.powi(3) * (1.0 + 0.6 * g_buffet);
            let lean = st.lean.abs() as f32;
            let tyre_x = tyre.process(rng.bipolar(), 750.0, 0.9).bp
                * noise_norm(1_300.0)
                * 0.05
                * (v * 1.4).min(1.0)
                * (1.0 + 0.8 * lean);
            let road_x = road.process(rng.bipolar(), 140.0, 0.7).low * noise_norm(150.0) * 0.07 * v.min(1.0);

            let on = kerbs.is_some_and(|k| k.on_kerb(st.s, st.offset));
            let ke = kerb_env.lp(if on { 1.0 } else { 0.0 }, a_kerb);
            kerb_phase = (kerb_phase + st.speed as f32 / RIDGE_M / FS).fract();
            let ridge = (1.0 - kerb_phase * 4.0).max(0.0).powi(2) + 0.25 * rng.bipolar();
            let kerb_x = kerb_f.process(ridge, 260.0, 1.2).low * 0.5 * ke;

            let mono = rumble + tyre_x + road_x + kerb_x;
            [out[0] + mono, out[1] + 0.97 * mono]
        })
        .collect()
}
