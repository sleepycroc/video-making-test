//! Rival engines heard from the player camera: propagation delay (which
//! yields the doppler shift), distance attenuation, air absorption, pan by
//! bearing and a duller tone for bikes behind.

use crate::control::render_voice;
use crate::dsp::{OnePole, FS};
use crate::engine::EngineSpec;
use common::{BikeTrack, Telemetry};
use std::f32::consts::FRAC_PI_4;

const SOUND_MS: f64 = 343.0;
const CTRL: usize = 32;
const AUDIBLE_M: f32 = 400.0;
const REF_M: f32 = 2.5;
const GAIN: f32 = 0.5;

#[derive(Clone, Copy)]
struct Geo {
    dist: f32,
    /// -1 = hard left, +1 = hard right.
    pan: f32,
    /// +1 = dead ahead, -1 = straight behind.
    front: f32,
}

impl Geo {
    fn lerp(&self, o: &Geo, f: f32) -> Geo {
        Geo {
            dist: self.dist + (o.dist - self.dist) * f,
            pan: self.pan + (o.pan - self.pan) * f,
            front: self.front + (o.front - self.front) * f,
        }
    }
}

fn geometry(tel: &Telemetry, rival: &BikeTrack, t: f64) -> Geo {
    let p = Telemetry::sample(&tel.player.states, tel.sample_rate, t);
    let r = Telemetry::sample(&rival.states, tel.sample_rate, t);
    let d = [r.pos[0] - p.pos[0], r.pos[1] - p.pos[1], r.pos[2] - p.pos[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.5);
    let (s, c) = p.heading.sin_cos();
    let right = (d[0] * s - d[1] * c) / dist;
    let front = (d[0] * c + d[1] * s) / dist;
    Geo { dist: dist as f32, pan: right as f32, front: front as f32 }
}

pub fn render(tel: &Telemetry, n: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    for (k, rival) in tel.rivals.iter().enumerate() {
        let geo: Vec<Geo> =
            (0..n / CTRL + 2).map(|j| geometry(tel, rival, (j * CTRL) as f64 / f64::from(FS))).collect();
        let closest = geo.iter().map(|g| g.dist).fold(f32::MAX, f32::min);
        println!("  rival #{} {}: closest {:.1} m", rival.number, rival.rider, closest);
        if closest > AUDIBLE_M {
            continue;
        }
        let spec = EngineSpec::for_team(rival.team, false);
        let src: Vec<f32> = render_voice(rival, tel.sample_rate, n, spec, 100 + k as u64)
            .iter()
            .map(|s| 0.5 * (s[0] + s[1]))
            .collect();
        let mut air = OnePole::default();
        for (i, o) in out.iter_mut().enumerate() {
            let g = geo[i / CTRL].lerp(&geo[i / CTRL + 1], (i % CTRL) as f32 / CTRL as f32);
            let pos = i as f64 - f64::from(g.dist) / SOUND_MS * f64::from(FS);
            let x = if pos < 0.0 {
                0.0
            } else {
                let i0 = pos.floor() as usize;
                let fr = (pos - i0 as f64) as f32;
                src[i0] + (src[(i0 + 1).min(n - 1)] - src[i0]) * fr
            };
            let shade = 0.55 + 0.45 * (0.5 + 0.5 * g.front);
            let fc = (18_000.0 / (1.0 + g.dist / 35.0)).max(600.0) * shade;
            let y = air.lp(x, OnePole::coef(fc)) * GAIN * REF_M / g.dist.max(REF_M);
            let th = (g.pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
            o[0] += y * th.cos();
            o[1] += y * th.sin();
        }
    }
    out
}
