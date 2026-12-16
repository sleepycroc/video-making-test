//! Rival riders: own line variation and pace. Riders the player overtakes get a
//! designed time deficit to the player along the lap: the player closes in,
//! draws level halfway through the chosen braking zone and leaves them behind.

use crate::bike::Bike;
use crate::channels::noise;
use crate::geom::{Line, Nodes, Track, NODE_SPACING};
use crate::profile::{Ctx, Mods};
use crate::timeline::Run;
use common::{CornerInfo, Team};

pub enum Role {
    /// Overtaken under braking for the first corner matching a key; afterwards
    /// the rider settles `lead_after` seconds behind the player.
    Pass { corner: &'static [&'static str], lead_after: f64 },
    /// Stays ahead with this lap-time deficit to the player (fraction, + = slower).
    Ahead { pace: f64 },
}

pub struct Spec {
    pub rider: &'static str,
    pub number: u32,
    pub team: Team,
    pub power: f64,
    pub line_amp: f64,
    pub seed: u32,
    /// Seconds by which the rival crosses the line before the player.
    pub gap: f64,
    pub role: Role,
}

pub const RIVALS: [Spec; 4] = [
    Spec { rider: "Fabio Quartararo", number: 20, team: Team::Yamaha, power: 0.975, line_amp: 0.5, seed: 20, gap: 0.30, role: Role::Pass { corner: &["san donato"], lead_after: 0.32 } },
    Spec { rider: "Pedro Acosta", number: 37, team: Team::Ktm, power: 0.99, line_amp: 0.6, seed: 37, gap: 0.42, role: Role::Pass { corner: &["correntaio", "bucine"], lead_after: 0.16 } },
    Spec { rider: "Francesco Bagnaia", number: 63, team: Team::DucatiLenovo, power: 1.0, line_amp: 0.4, seed: 63, gap: 1.5, role: Role::Ahead { pace: -0.002 } },
    Spec { rider: "Marco Bezzecchi", number: 72, team: Team::Aprilia, power: 0.985, line_amp: 0.5, seed: 72, gap: 2.6, role: Role::Ahead { pace: 0.003 } },
];

/// The player draws level somewhere in this part of the braking zone
/// (0 = brake onset, 1 = release), where his line leaves the most room beside it.
const PASS_WINDOW: (f64, f64) = (0.25, 0.75);
/// Distance either side of the crossing that the two bikes run side by side (m).
const SIDE_BY_SIDE: f64 = 60.0;
/// The pass takes this share of the braking zone length either side of the
/// crossing point, within these bounds (m), so it finishes before the apex.
const PASS_HALF_SHARE: f64 = 0.6;
const PASS_HALF_LENGTH: (f64, f64) = (120.0, 250.0);
/// Time behind the rider when the player starts the move.
const ATTACK_GAP: f64 = 0.25;

pub struct Rival {
    pub spec: &'static Spec,
    /// Node offsets of the rival's own line, and of the line actually ridden
    /// (own line plus the sideways moves that keep it clear of other bikes).
    pub line_off: Vec<f64>,
    pub off: Vec<f64>,
    pub run: Run,
    pub gap: f64,
    pub pass_s: Option<f64>,
}

pub fn find_corner<'a>(track: &'a Track, keys: &[&str]) -> Option<&'a CornerInfo> {
    keys.iter().find_map(|k| track.corners.iter().find(|c| c.name.to_lowercase().contains(k)))
}

/// Player braking zone (onset, release) indices ending in `c`.
pub fn braking_zone(run: &Run, track: &Track, c: &CornerInfo) -> Option<(usize, usize)> {
    let n = track.n();
    let apex = (0..n).filter(|&i| track.s[i] >= c.s_start && track.s[i] <= c.s_end).min_by(|&a, &b| run.prof.v[a].total_cmp(&run.prof.v[b]))?;
    let braking = |i: usize| run.prof.tyre[i] < -2.0;
    let mut j = apex;
    for _ in 0..300 {
        if braking(j) {
            break;
        }
        j = (j + n - 1) % n;
    }
    if !braking(j) {
        return None;
    }
    let release = j;
    for _ in 0..n {
        if !braking((j + n - 1) % n) {
            break;
        }
        j = (j + n - 1) % n;
    }
    Some((j, release))
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Seconds the player is behind the rival when reaching lap distance `s`
/// (negative once past): from `gap` down to `ATTACK_GAP`, a smooth crossing
/// centred on `cross`, then `-lead_after`.
fn time_behind(s: f64, gap: f64, (cross, half): (f64, f64), lead_after: f64) -> f64 {
    let attack = cross - half;
    if s < attack {
        gap + (ATTACK_GAP - gap) * smoothstep(s / attack)
    } else {
        ATTACK_GAP - (ATTACK_GAP + lead_after) * smoothstep((s - attack) / (2.0 * half))
    }
}

/// Crossing point in the braking zone [z0, z1] where the player's line leaves
/// the widest lane on one side of it over the side-by-side stretch.
fn pick_crossing(track: &Track, player: &Run, z0: usize, z1: usize) -> f64 {
    let n = track.n();
    let len = (z1 + n - z0) % n;
    let room = |c: usize| {
        let w = SIDE_BY_SIDE as usize;
        let (mut right, mut left) = (f64::INFINITY, f64::INFINITY);
        for k in 0..=2 * w {
            let i = (c + n + k - w) % n;
            right = right.min(track.hi[i] - player.line.off[i]);
            left = left.min(player.line.off[i] - track.lo[i]);
        }
        right.max(left)
    };
    let from = (len as f64 * PASS_WINDOW.0) as usize;
    let to = (len as f64 * PASS_WINDOW.1) as usize;
    let best = (from..=to).map(|k| (z0 + k) % n).max_by(|&a, &b| room(a).total_cmp(&room(b))).unwrap_or(z0);
    track.s[best]
}

fn own_line(nodes: &Nodes, base: &[f64], spec: &Spec) -> Vec<f64> {
    let m = nodes.m();
    let cells = |len: f64| ((m as f64 * NODE_SPACING / len).round() as i64).max(1);
    let (long, short) = (cells(180.0), cells(70.0));
    let delta: Vec<f64> = (0..m)
        .map(|j| {
            let u = j as f64 / m as f64;
            spec.line_amp * (0.75 * noise(u * long as f64, long, spec.seed) + 0.25 * noise(u * short as f64, short, spec.seed + 9))
        })
        .collect();
    nodes.fit(base, &delta)
}

pub fn plan(track: &Track, nodes: &Nodes, base: &[f64], player: &Run) -> Result<Vec<Rival>, String> {
    let n = track.n();
    let mut out = Vec::new();
    for spec in RIVALS.iter() {
        let line_off = own_line(nodes, base, spec);
        let line = Line::from_nodes(track, nodes, &line_off);
        let bike = Bike::gp25().scaled(1.0, spec.power);
        let mods = Mods::neutral(n);
        let (run, pass_s) = match spec.role {
            Role::Pass { corner, lead_after } => {
                let c = find_corner(track, corner).ok_or_else(|| format!("no corner named {corner:?} for {}", spec.rider))?;
                let (z0, z1) = braking_zone(player, track, c).ok_or_else(|| format!("no braking zone into {}", c.name))?;
                let zone_len = (track.s[z1] - track.s[z0]).rem_euclid(track.length);
                let cross = pick_crossing(track, player, z0, z1);
                let half = (zone_len * PASS_HALF_SHARE).clamp(PASS_HALF_LENGTH.0, PASS_HALF_LENGTH.1);
                let t: Vec<f64> = (0..=n)
                    .map(|i| {
                        let s = if i == n { track.length } else { track.s[i] };
                        player.prof.t[i] + spec.gap - time_behind(s, spec.gap, (cross, half), lead_after)
                    })
                    .collect();
                let prof = Ctx::new(&line, &bike, &mods).timed(t);
                (Run { line, bike, mods, prof }, Some(cross))
            }
            Role::Ahead { pace } => {
                let goal = player.prof.lap_time * (1.0 + pace);
                let (mut lo, mut hi) = (0.9, 1.1);
                for _ in 0..16 {
                    let g = 0.5 * (lo + hi);
                    if Run::new(line.clone(), Bike::gp25().scaled(g, spec.power), mods.clone()).prof.lap_time > goal {
                        lo = g
                    } else {
                        hi = g
                    }
                }
                (Run::new(line, Bike::gp25().scaled(hi, spec.power), mods), None)
            }
        };
        out.push(Rival { spec, off: line_off.clone(), line_off, run, gap: spec.gap, pass_s });
    }
    Ok(out)
}
