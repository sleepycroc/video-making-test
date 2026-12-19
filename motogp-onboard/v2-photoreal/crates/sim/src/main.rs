mod bike;
mod channels;
mod geom;
mod line_opt;
mod profile;
mod report;
mod rivals;
mod separation;
mod synthetic;
mod timeline;

use bike::Bike;
use common::{BikeTrack, Team, Telemetry, TrackAsset};
use geom::{Line, Nodes, Track};
use profile::Mods;
use std::process::ExitCode;
use timeline::{Run, Timeline};

const RATE: f64 = 240.0;
const TAIL: f64 = 4.0;
/// Drag factor while the player tows behind Quartararo down the main straight.
const SLIPSTREAM: f64 = 0.85;

fn load_track(synthetic: bool) -> Result<TrackAsset, String> {
    if synthetic {
        return Ok(synthetic::mugello_like());
    }
    let path = common::assets_dir().join("track.json");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e} (use --synthetic to run on the test track)", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn run() -> Result<(), String> {
    let synthetic = std::env::args().any(|a| a == "--synthetic");
    let asset = load_track(synthetic)?;
    let track = Track::new(&asset);
    println!("WORKING: sim - racing line ({} points, {:.0} m)", track.n(), track.length);
    let nodes = Nodes::new(&track);
    let base = line_opt::optimise(&nodes, track.length / nodes.m() as f64);
    let bike = Bike::gp25();
    let line = Line::from_nodes(&track, &nodes, &base);
    println!("WORKING: sim - speed profile (line length {:.0} m)", line.length);
    let mut mods = Mods::neutral(track.n());
    let towing = Run::new(line.clone(), bike.clone(), mods.clone());
    let turn_one = rivals::find_corner(&track, &["san donato"]).or(track.corners.first());
    if let Some((onset, _)) = turn_one.and_then(|c| rivals::braking_zone(&towing, &track, c)) {
        mods.drag[..onset].fill(SLIPSTREAM);
    }
    let player = Run::new(line, bike, mods);
    let lap_time = player.prof.lap_time;
    let clip = lap_time + TAIL;
    let dt = 1.0 / RATE;
    let count = (clip * RATE).ceil() as usize + 1;
    let tl = Timeline::new(&player, &track, TAIL + 1.0);
    let states = channels::states(&player, &tl, 0.0, count, dt, 7);

    println!("WORKING: sim - rivals");
    let mut riders = rivals::plan(&track, &nodes, &base, &player)?;
    let rival_states = separation::enforce(&track, &nodes, &states, &mut riders, clip, dt);

    println!("\n=== VALIDATION ({}) ===", if synthetic { "synthetic track" } else { "assets/track.json" });
    print!("{}", report::player_table(&states, dt, lap_time, &track.corners, track.length));
    if let Some(c) = turn_one {
        print!("{}", report::brake_zone(&states, c));
    }
    print!("{}", report::gearbox());
    let (text, separated) = report::rivals(&track, &states, &riders, &rival_states, dt, lap_time);
    print!("{text}");
    if !separated {
        return Err("bikes interpenetrate or follow too closely; telemetry not written".into());
    }

    let rivals_out = riders
        .iter()
        .zip(rival_states)
        .map(|(r, states)| BikeTrack { rider: r.spec.rider.into(), number: r.spec.number, team: r.spec.team, states })
        .collect();
    let telemetry = Telemetry {
        sample_rate: RATE,
        lap_time,
        clip_duration: clip,
        player: BikeTrack { rider: "Marc Marquez".into(), number: 93, team: Team::DucatiLenovo, states },
        rivals: rivals_out,
    };
    let out = common::out_dir();
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (tele_path, csv_path) = if synthetic {
        (out.join("telemetry_synthetic.json"), out.join("sim_debug_synthetic.csv"))
    } else {
        (common::assets_dir().join("telemetry.json"), out.join("sim_debug.csv"))
    };
    std::fs::write(&csv_path, report::debug_csv(&telemetry.player.states)).map_err(|e| e.to_string())?;
    std::fs::write(&tele_path, serde_json::to_vec(&telemetry).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    println!("wrote {} and {}", tele_path.display(), csv_path.display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sim: {e}");
            ExitCode::FAILURE
        }
    }
}
