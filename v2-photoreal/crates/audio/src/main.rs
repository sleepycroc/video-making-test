mod analysis;
mod control;
mod dsp;
mod engine;
mod env;
mod master;
mod rival;
mod synthetic;

use common::{Telemetry, TrackAsset};
use dsp::FS;
use engine::EngineSpec;
use env::KerbMap;
use std::error::Error;
use std::process::ExitCode;

const ENGINE_GAIN: f32 = 1.0;

fn main() -> ExitCode {
    let synthetic = std::env::args().skip(1).any(|a| a == "--synthetic");
    match run(synthetic) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("audio: one or more checks failed");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("audio: {e}");
            ExitCode::FAILURE
        }
    }
}

fn load(synthetic: bool) -> Result<(Telemetry, Option<KerbMap>), Box<dyn Error>> {
    if synthetic {
        let s = synthetic::generate();
        let kerbs = KerbMap::uniform(synthetic::HALF_WIDTH, s.length, s.kerbs);
        return Ok((s.telemetry, Some(kerbs)));
    }
    let path = common::assets_dir().join("telemetry.json");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let tel: Telemetry = serde_json::from_slice(&bytes)?;
    let track = common::assets_dir().join("track.json");
    let kerbs = if track.exists() {
        let t: TrackAsset = serde_json::from_slice(&std::fs::read(&track)?)?;
        Some(KerbMap::from_track(&t))
    } else {
        println!("note: {} missing, kerb rumble disabled", track.display());
        None
    };
    Ok((tel, kerbs))
}

fn run(synthetic: bool) -> Result<bool, Box<dyn Error>> {
    let (tel, kerbs) = load(synthetic)?;
    let n = (tel.clip_duration * f64::from(FS)).round() as usize;
    println!(
        "WORKING: audio - engine ({:.2} s clip, {} Hz telemetry, {} rivals)",
        tel.clip_duration,
        tel.sample_rate,
        tel.rivals.len()
    );
    let engine = control::render_voice(&tel.player, tel.sample_rate, n, EngineSpec::for_team(tel.player.team, true), 1);
    println!("WORKING: audio - environment");
    let env = env::render(&tel, kerbs.as_ref(), n);
    println!("WORKING: audio - rivals");
    let rivals = rival::render(&tel, n);
    balance(&tel, &engine, &env);

    let mut mix: Vec<[f32; 2]> = (0..n)
        .map(|i| [0, 1].map(|c| ENGINE_GAIN * engine[i][c] + env[i][c] + rivals[i][c]))
        .collect();
    println!("WORKING: audio - mastering");
    master::master(&mut mix);
    let out = common::out_dir();
    std::fs::create_dir_all(&out)?;
    let name = if synthetic { "audio_synthetic" } else { "audio" };
    let wav = out.join(format!("{name}.wav"));
    master::write_wav(&wav, &mix)?;
    println!("wrote {}", wav.display());
    let engine_mono: Vec<f32> = engine.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    analysis::run(&wav, &out.join(format!("{name}_spectrogram.png")), &tel, &engine_mono)
}

/// Engine vs environment RMS in slow and fast sections, before mastering.
fn balance(tel: &Telemetry, engine: &[[f32; 2]], env: &[[f32; 2]]) {
    let speed_at = |i: usize| Telemetry::sample(&tel.player.states, tel.sample_rate, i as f64 / f64::from(FS)).speed * 3.6;
    for (label, lo, hi) in [("< 150 km/h", 0.0, 150.0), ("> 250 km/h", 250.0, f64::MAX)] {
        let idx: Vec<usize> = (0..engine.len()).step_by(16).filter(|&i| (lo..hi).contains(&speed_at(i))).collect();
        if idx.is_empty() {
            continue;
        }
        let rms = |x: &[[f32; 2]]| {
            let p = idx.iter().map(|&i| f64::from(x[i][0] * x[i][0] + x[i][1] * x[i][1]) / 2.0).sum::<f64>() / idx.len() as f64;
            10.0 * p.max(1e-20).log10()
        };
        println!("  balance {label}: engine {:.1} dB, environment {:.1} dB", rms(engine) + 20.0 * f64::from(ENGINE_GAIN).log10(), rms(env));
    }
}
