//! Broadcast-style mastering: bus compression and mic saturation, BS.1770
//! loudness normalisation, a look-ahead brick-wall limiter and 16-bit output.

use crate::dsp::{Rng, FS};
use std::collections::VecDeque;
use std::path::Path;

pub const TARGET_LUFS: f64 = -16.0;
const CEILING_DB: f32 = -1.1;
const LOOKAHEAD: usize = 96;

pub fn master(mix: &mut Vec<[f32; 2]>) {
    let pre = -20.0 - lufs(mix);
    gain(mix, pre);
    compress(mix);
    for s in mix.iter_mut() {
        for x in s.iter_mut() {
            *x = (1.6 * *x).tanh() / 1.6;
        }
    }
    let base = mix.clone();
    let mut g_db = TARGET_LUFS - lufs(&base);
    for pass in 0..5 {
        let mut y = base.clone();
        gain(&mut y, g_db);
        limit(&mut y);
        let l = lufs(&y);
        if (l - TARGET_LUFS).abs() < 0.1 || pass == 4 {
            *mix = y;
            return;
        }
        g_db += TARGET_LUFS - l;
    }
}

fn gain(mix: &mut [[f32; 2]], db: f64) {
    let g = 10f64.powf(db / 20.0) as f32;
    for s in mix.iter_mut() {
        s[0] *= g;
        s[1] *= g;
    }
}

/// Stereo-linked peak compressor: -14 dBFS threshold, 3:1, 3 ms / 150 ms.
fn compress(mix: &mut [[f32; 2]]) {
    let att = 1.0 - (-1.0 / (0.003 * FS)).exp();
    let rel = 1.0 - (-1.0 / (0.150 * FS)).exp();
    let mut env = 0.0f32;
    for s in mix.iter_mut() {
        let peak = s[0].abs().max(s[1].abs());
        env += (peak - env) * if peak > env { att } else { rel };
        let over = 20.0 * (env + 1e-9).log10() + 14.0;
        if over > 0.0 {
            let g = 10f32.powf(-over * (1.0 - 1.0 / 3.0) / 20.0);
            s[0] *= g;
            s[1] *= g;
        }
    }
}

/// Gain curve that never lets a sample exceed the ceiling: centred min over
/// +-LOOKAHEAD, centred moving average of the same width (each average only
/// contains minima that already cover the centre sample), smooth release.
fn limit(mix: &mut [[f32; 2]]) {
    let ceiling = 10f32.powf(CEILING_DB / 20.0);
    let req: Vec<f32> = mix.iter().map(|s| (ceiling / s[0].abs().max(s[1].abs()).max(1e-9)).min(1.0)).collect();
    let n = req.len();
    let mut minv = vec![1.0f32; n];
    let mut dq: VecDeque<usize> = VecDeque::new();
    for j in 0..n + LOOKAHEAD {
        if j < n {
            while dq.back().is_some_and(|&b| req[b] >= req[j]) {
                dq.pop_back();
            }
            dq.push_back(j);
        }
        if j >= LOOKAHEAD {
            let i = j - LOOKAHEAD;
            while dq.front().is_some_and(|&f| f + LOOKAHEAD < i) {
                dq.pop_front();
            }
            minv[i] = req[dq[0]];
        }
    }
    let mut prefix = vec![0.0f64; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + f64::from(minv[i]);
    }
    let rel = 1.0 - (-1.0 / (0.08 * FS)).exp();
    let mut g = 1.0f32;
    for (i, s) in mix.iter_mut().enumerate() {
        let (lo, hi) = (i.saturating_sub(LOOKAHEAD), (i + LOOKAHEAD + 1).min(n));
        let avg = ((prefix[hi] - prefix[lo]) / (hi - lo) as f64) as f32;
        g = if avg < g { avg } else { g + (avg - g) * rel };
        s[0] = (s[0] * g).clamp(-ceiling, ceiling);
        s[1] = (s[1] * g).clamp(-ceiling, ceiling);
    }
}

struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn process(&mut self, x0: f64) -> f64 {
        let y0 = self.b[0] * x0 + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x0, self.x[0]];
        self.y = [y0, self.y[0]];
        y0
    }
}

/// ITU-R BS.1770-4 integrated loudness (48 kHz K-weighting, gated).
pub fn lufs(mix: &[[f32; 2]]) -> f64 {
    let mut sq = vec![0.0f64; mix.len()];
    for c in 0..2 {
        let mut shelf = Biquad {
            b: [1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85],
            a: [-1.690_659_293_182_41, 0.732_480_774_215_85],
            x: [0.0; 2],
            y: [0.0; 2],
        };
        let mut hp = Biquad { b: [1.0, -2.0, 1.0], a: [-1.990_047_454_833_98, 0.990_072_250_366_21], x: [0.0; 2], y: [0.0; 2] };
        for (i, s) in mix.iter().enumerate() {
            let k = hp.process(shelf.process(f64::from(s[c])));
            sq[i] += k * k;
        }
    }
    let (block, step) = ((0.4 * FS) as usize, (0.1 * FS) as usize);
    let blocks: Vec<f64> = (0..)
        .map(|b| b * step)
        .take_while(|&start| start + block <= sq.len())
        .map(|start| sq[start..start + block].iter().sum::<f64>() / block as f64)
        .collect();
    let loud = |z: f64| -0.691 + 10.0 * z.log10();
    let gated = |thr: f64| -> Vec<f64> { blocks.iter().copied().filter(|&z| loud(z) > thr).collect() };
    let abs = gated(-70.0);
    if abs.is_empty() {
        return -70.0;
    }
    let rel = loud(abs.iter().sum::<f64>() / abs.len() as f64) - 10.0;
    let kept = gated(rel.max(-70.0));
    loud(kept.iter().sum::<f64>() / kept.len() as f64)
}

pub fn write_wav(path: &Path, mix: &[[f32; 2]]) -> Result<(), hound::Error> {
    let spec = hound::WavSpec { channels: 2, sample_rate: FS as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    let mut rng = Rng::new(99);
    for s in mix {
        for &x in s {
            let dither = rng.uniform() - rng.uniform();
            w.write_sample((x * 32_767.0 + dither).round().clamp(-32_768.0, 32_767.0) as i16)?;
        }
    }
    w.finalize()
}
