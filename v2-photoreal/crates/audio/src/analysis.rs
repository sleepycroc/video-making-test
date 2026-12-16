//! Programmatic checks on the written WAV plus the spectrogram image.

use crate::control::detect_shifts;
use crate::dsp::FS;
use crate::master::{lufs, TARGET_LUFS};
use common::Telemetry;
use image::{Rgb, RgbImage};
use realfft::RealFftPlanner;
use std::error::Error;
use std::path::Path;

const TRACK_WIN: usize = 4096;
const TRACK_NFFT: usize = 65_536;
const SPEC_WIN: usize = 4096;
const SPEC_HOP: usize = 480;

pub fn run(wav: &Path, png: &Path, tel: &Telemetry, engine_stem: &[f32]) -> Result<bool, Box<dyn Error>> {
    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    let raw: Vec<i16> = reader.samples::<i16>().collect::<Result<_, _>>()?;
    let mix: Vec<[f32; 2]> = raw.chunks_exact(2).map(|c| [f32::from(c[0]) / 32_768.0, f32::from(c[1]) / 32_768.0]).collect();
    let mono: Vec<f32> = mix.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    let mut ok = true;
    let mut check = |name: &str, pass: bool, detail: String| {
        println!("CHECK {name:<26} {} {detail}", if pass { "PASS" } else { "FAIL" });
        ok &= pass;
    };

    check(
        "format",
        spec.channels == 2 && spec.sample_rate == 48_000 && spec.bits_per_sample == 16,
        format!("{} ch, {} Hz, {} bit", spec.channels, spec.sample_rate, spec.bits_per_sample),
    );
    let dur = mix.len() as f64 / f64::from(FS);
    check("duration", (dur - tel.clip_duration).abs() < 0.010, format!("{dur:.4} s vs clip {:.4} s", tel.clip_duration));
    let peak = raw.iter().map(|&x| i32::from(x).abs()).max().unwrap_or(0) as f32 / 32_768.0;
    let peak_db = 20.0 * peak.max(1e-9).log10();
    check("peak <= -1 dBFS", peak_db <= -1.0, format!("{peak_db:.2} dBFS"));
    let clipped = raw.iter().filter(|&&x| x == i16::MAX || x == i16::MIN).count();
    check("no clipping", clipped == 0, format!("{clipped} full-scale samples"));
    let rms = (mono.iter().map(|x| f64::from(x * x)).sum::<f64>() / mono.len() as f64).sqrt();
    let loud = lufs(&mix);
    check(
        "loudness ~ -16 LUFS",
        (loud - TARGET_LUFS).abs() < 1.0,
        format!("{loud:.2} LUFS integrated, RMS {:.2} dBFS", 20.0 * rms.log10()),
    );

    let mut planner = RealFftPlanner::<f32>::new();
    let shifts = detect_shifts(&tel.player.states);
    let near_shift = |t: f64| shifts.up.iter().chain(&shifts.down).any(|&s| (s - t).abs() < 0.15);
    let cands: Vec<f64> = tel
        .player
        .states
        .iter()
        .filter(|s| s.t > 0.3 && s.t < dur - 0.3 && s.throttle > 0.8 && (6_000.0..17_600.0).contains(&s.rpm) && !near_shift(s.t))
        .map(|s| s.t)
        .collect();
    let picks: Vec<f64> = if cands.len() >= 6 { (0..6).map(|k| cands[k * (cands.len() - 1) / 5]).collect() } else { cands };
    let mut tracked = 0;
    for &t in &picks {
        let st = Telemetry::sample(&tel.player.states, tel.sample_rate, t);
        let cycle = (st.rpm / 120.0) as f32;
        let f = peak_freq(&mut planner, &mono, (t * f64::from(FS)) as usize, 0.8 * cycle, 5.2 * cycle);
        let order = f / cycle;
        let off = (order - order.round()).abs();
        tracked += usize::from(off < 0.04);
        println!(
            "  t={t:6.2}s gear {} rpm {:6.0}: cycle {cycle:6.1} Hz, peak {f:6.1} Hz = order {order:.3} (expected {:.0} x rpm/120 = {:6.1} Hz)",
            st.gear,
            st.rpm,
            order.round(),
            order.round() * cycle
        );
    }
    check(
        "rpm tracking (FFT)",
        picks.len() >= 5 && tracked >= 5,
        format!("{tracked}/{} peaks on an engine order (+-0.04)", picks.len()),
    );

    let mut dips: Vec<(f64, f32, f32)> = shifts
        .up
        .iter()
        .copied()
        .filter(|&u| u > 0.2 && u < dur - 0.1)
        .map(|u| (u, dip_db(engine_stem, u), dip_db(&mono, u)))
        .collect();
    dips.sort_by(|a, b| b.1.total_cmp(&a.1));
    for &(u, stem_db, mix_db) in dips.iter().take(3) {
        println!("  shallowest upshift t={u:6.2}s: ignition-cut dip engine {stem_db:6.1} dB, final mix {mix_db:6.1} dB");
    }
    let worst_mix = dips.iter().map(|d| d.2).fold(f32::MIN, f32::max);
    check(
        "upshift ignition-cut dip",
        !dips.is_empty() && dips.iter().all(|d| d.1 < -6.0),
        format!("all {} upshifts, engine dip <= {:.1} dB, final mix <= {worst_mix:.1} dB", dips.len(), dips.first().map_or(0.0, |d| d.1)),
    );

    spectrogram(&mut planner, &mono, tel, &shifts.up, png)?;
    println!("wrote {}", png.display());
    Ok(ok)
}

fn hann(i: usize, n: usize) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (n - 1) as f32).cos()
}

fn peak_freq(planner: &mut RealFftPlanner<f32>, x: &[f32], center: usize, lo: f32, hi: f32) -> f32 {
    let fft = planner.plan_fft_forward(TRACK_NFFT);
    let mut input = fft.make_input_vec();
    let mut spec = fft.make_output_vec();
    let start = center.saturating_sub(TRACK_WIN / 2);
    for (i, v) in input.iter_mut().take(TRACK_WIN).enumerate() {
        *v = x.get(start + i).copied().unwrap_or(0.0) * hann(i, TRACK_WIN);
    }
    fft.process(&mut input, &mut spec).expect("buffers come from make_*_vec");
    let bin = FS / TRACK_NFFT as f32;
    let (k0, k1) = ((lo / bin) as usize, (hi / bin) as usize);
    let mag = |k: usize| spec[k].norm();
    let k = (k0..=k1).max_by(|&a, &b| mag(a).total_cmp(&mag(b))).unwrap_or(k0);
    let (a, b, c) = (mag(k - 1).ln(), mag(k).ln(), mag(k + 1).ln());
    let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + if shift.is_finite() { shift } else { 0.0 }) * bin
}

/// Level of the quietest 3 ms window inside the cut relative to the
/// 90 ms before it (dB).
fn dip_db(x: &[f32], t: f64) -> f32 {
    let w = (0.003 * FS) as usize;
    let rms_at = |c: f64| {
        let s = ((c * f64::from(FS)) as usize).min(x.len() - w);
        (x[s..s + w].iter().map(|v| v * v).sum::<f32>() / w as f32).sqrt()
    };
    let base = (0..30).map(|k| rms_at(t - 0.12 + 0.003 * f64::from(k))).sum::<f32>() / 30.0;
    let low = (0..30).map(|k| rms_at(t - 0.010 + 0.001 * f64::from(k))).fold(f32::MAX, f32::min);
    20.0 * (low / base.max(1e-9)).max(1e-6).log10()
}

fn color(v: f32) -> Rgb<u8> {
    const STOPS: [(f32, [f32; 3]); 5] =
        [(0.0, [0.0, 0.0, 4.0]), (0.35, [80.0, 18.0, 123.0]), (0.6, [230.0, 80.0, 40.0]), (0.85, [250.0, 190.0, 40.0]), (1.0, [252.0, 253.0, 191.0])];
    let v = v.clamp(0.0, 1.0);
    let i = STOPS.iter().rposition(|s| s.0 <= v).unwrap_or(0).min(STOPS.len() - 2);
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    let f = (v - a.0) / (b.0 - a.0);
    Rgb([0, 1, 2].map(|c| (a.1[c] + (b.1[c] - a.1[c]) * f) as u8))
}

/// Top panel: log frequency 30 Hz - 16 kHz. Bottom panel: linear 0 - 1500 Hz
/// with white dots on the expected crank frequency; cyan ticks mark upshifts.
fn spectrogram(planner: &mut RealFftPlanner<f32>, x: &[f32], tel: &Telemetry, ups: &[f64], path: &Path) -> Result<(), Box<dyn Error>> {
    let frames = x.len().saturating_sub(SPEC_WIN) / SPEC_HOP + 1;
    let group = frames.div_ceil(1_800);
    let width = frames.div_ceil(group);
    let bins = SPEC_WIN / 2 + 1;
    let mut cols = vec![vec![-200.0f32; bins]; width];
    let fft = planner.plan_fft_forward(SPEC_WIN);
    let (mut input, mut spec) = (fft.make_input_vec(), fft.make_output_vec());
    for f in 0..frames {
        for (i, v) in input.iter_mut().enumerate() {
            *v = x.get(f * SPEC_HOP + i).copied().unwrap_or(0.0) * hann(i, SPEC_WIN);
        }
        fft.process(&mut input, &mut spec).expect("buffers come from make_*_vec");
        for (k, c) in spec.iter().enumerate() {
            let db = 20.0 * (c.norm() + 1e-9).log10();
            let cell = &mut cols[f / group][k];
            *cell = cell.max(db);
        }
    }
    let top_db = cols.iter().flatten().copied().fold(f32::MIN, f32::max);
    let (top, gap, bottom) = (480u32, 4u32, 320u32);
    let mut img = RgbImage::new(width as u32, top + gap + bottom);
    let bin_hz = FS / SPEC_WIN as f32;
    let shade = |db: f32| color((db - (top_db - 80.0)) / 80.0);
    for (cx, col) in cols.iter().enumerate() {
        let at = |hz: f32| col[((hz / bin_hz).round() as usize).min(bins - 1)];
        for y in 0..top {
            let hz = 30.0 * (16_000.0f32 / 30.0).powf((top - 1 - y) as f32 / (top - 1) as f32);
            img.put_pixel(cx as u32, y, shade(at(hz)));
        }
        for y in 0..gap {
            img.put_pixel(cx as u32, top + y, Rgb([90, 90, 90]));
        }
        for y in 0..bottom {
            let hz = 1_500.0 * (bottom - 1 - y) as f32 / (bottom - 1) as f32;
            img.put_pixel(cx as u32, top + gap + y, shade(at(hz)));
        }
        let t = (cx * group * SPEC_HOP + SPEC_WIN / 2) as f64 / f64::from(FS);
        if cx % 6 == 0 {
            let crank = (Telemetry::sample(&tel.player.states, tel.sample_rate, t).rpm / 60.0) as f32;
            if crank < 1_500.0 {
                let y = ((1.0 - crank / 1_500.0) * (bottom - 1) as f32) as u32;
                img.put_pixel(cx as u32, top + gap + y, Rgb([255, 255, 255]));
            }
        }
    }
    for &u in ups {
        let cx = ((u * f64::from(FS) - (SPEC_WIN / 2) as f64) / (group * SPEC_HOP) as f64).round();
        if (0.0..width as f64).contains(&cx) {
            for y in 0..12 {
                img.put_pixel(cx as u32, y, Rgb([0, 255, 255]));
            }
        }
    }
    img.save(path)?;
    Ok(())
}
