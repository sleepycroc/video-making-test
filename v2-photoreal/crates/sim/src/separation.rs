//! Keeps bikes apart. Every 240 Hz sample, each pair is compared in the
//! leading-check frame (longitudinal along the first bike's heading, lateral to
//! its right, world positions); wherever two bikes come close, the rival (or the
//! following rival) moves aside on long ramps, keeping its planned timing so the
//! fix converges. Also measures overtakes and the separation rules.

use crate::channels;
use crate::geom::{Line, Nodes, Track, NODE_SPACING};
use crate::rivals::Rival;
use crate::timeline::Timeline;
use common::BikeState;

/// Side by side: within this longitudinal distance bikes must be this far apart.
pub const SIDE_LON: f64 = 2.6;
pub const SIDE_LAT: f64 = 1.1;
/// Following on the same line (|lat| < `SIDE_LAT`) needs at least this gap.
pub const FOLLOW_LON: f64 = 4.0;
/// Enforcement envelope, with margin over the rules above; the lateral target
/// grows by `GUARD_STEP` each pass while a rule is still broken.
const GUARD_LON: f64 = 5.5;
const GUARD_LAT: f64 = 1.5;
const GUARD_STEP: f64 = 0.3;
/// Samples between two close approaches that still count as one contact event.
const EVENT_JOIN: usize = 48;
const RAMP_BEFORE: f64 = 260.0;
const RAMP_AFTER: f64 = 140.0;

pub fn sample(r: &Rival, track: &Track, clip: f64, count: usize, dt: f64) -> Vec<BikeState> {
    let tl = Timeline::new(&r.run, track, clip + r.gap - r.run.prof.lap_time + 1.0);
    channels::states(&r.run, &tl, r.gap, count, dt, r.spec.seed)
}

/// Position of `b` in `a`'s frame: (longitudinal ahead, lateral to the right).
pub fn relative(a: &BikeState, b: &BikeState) -> (f64, f64) {
    let (dx, dy) = (b.pos[0] - a.pos[0], b.pos[1] - a.pos[1]);
    let (c, s) = (a.heading.cos(), a.heading.sin());
    (dx * c + dy * s, dx * s - dy * c)
}

fn centre_index(track: &Track, s: f64) -> usize {
    let s = s.rem_euclid(track.length);
    track.s.partition_point(|&x| x < s).min(track.n() - 1)
}

/// A sample where the mover is within `GUARD_LON` of another bike whose
/// offset was `other`.
struct Close {
    partner: i64,
    k: usize,
    node: usize,
    other: f64,
}

/// Required deviation from the mover's own line per node. Every contact event
/// (one partner, consecutive samples) passes on one side: the mover's natural
/// side, unless that would leave the track.
fn demands(mut close: Vec<Close>, own: &[f64], nodes: &Nodes, guard: f64) -> Vec<(usize, f64)> {
    close.sort_by_key(|h| (h.partner, h.k));
    let mut out = Vec::new();
    let mut start = 0;
    while start < close.len() {
        let mut end = start + 1;
        while end < close.len() && close[end].partner == close[start].partner && close[end].k <= close[end - 1].k + EVENT_JOIN {
            end += 1;
        }
        let event = &close[start..end];
        let side = event.iter().map(|h| own[h.node] - h.other).sum::<f64>();
        let fits = |dir: f64| event.iter().all(|h| (nodes.lo[h.node]..=nodes.hi[h.node]).contains(&(h.other + dir * guard)));
        let natural = if side >= 0.0 { 1.0 } else { -1.0 };
        let dir = if fits(natural) || !fits(-natural) { natural } else { -natural };
        out.extend(event.iter().map(|h| (h.node, dir * (dir * (h.other + dir * guard - own[h.node])).max(0.0))));
        start = end;
    }
    out
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn enforce(track: &Track, nodes: &Nodes, player: &[BikeState], rivals: &mut [Rival], clip: f64, dt: f64) -> Vec<Vec<BikeState>> {
    let (n, m) = (track.n(), nodes.m());
    let count = player.len();
    let mut samples: Vec<Vec<BikeState>> = rivals.iter().map(|r| sample(r, track, clip, count, dt)).collect();
    for pass in 0..8 {
        let mut all: Vec<&[BikeState]> = vec![player];
        all.extend(samples.iter().map(|v| v.as_slice()));
        if (0..all.len()).all(|i| separated(&all, i)) {
            break;
        }
        let guard = GUARD_LAT + GUARD_STEP * pass as f64;
        let mut hits: Vec<Vec<Close>> = (0..rivals.len()).map(|_| Vec::new()).collect();
        for k in 0..count {
            let mut bikes: Vec<(Option<usize>, &BikeState)> = vec![(None, &player[k])];
            bikes.extend(samples.iter().enumerate().map(|(r, s)| (Some(r), &s[k])));
            for a in 0..bikes.len() {
                for b in a + 1..bikes.len() {
                    let (lon, lat) = relative(bikes[a].1, bikes[b].1);
                    if lon.abs() >= GUARD_LON || lat.abs() >= 4.0 {
                        continue;
                    }
                    let b_moves = match (bikes[a].0, bikes[b].0) {
                        (None, _) => true,
                        (_, None) => false,
                        _ => lon < 0.0,
                    };
                    let (mover, other) = if b_moves { (bikes[b], bikes[a]) } else { (bikes[a], bikes[b]) };
                    let Some(ri) = mover.0 else { continue };
                    hits[ri].push(Close {
                        partner: other.0.map_or(-1, |o| o as i64),
                        k,
                        node: nodes.node_of(centre_index(track, mover.1.s) as f64, n),
                        other: other.1.offset,
                    });
                }
            }
        }
        let demand: Vec<Vec<(usize, f64)>> = hits.into_iter().zip(rivals.iter()).map(|(h, r)| demands(h, &r.line_off, nodes, guard)).collect();
        let before = (RAMP_BEFORE / NODE_SPACING) as isize;
        let after = (RAMP_AFTER / NODE_SPACING) as isize;
        for (ri, d) in demand.iter().enumerate() {
            if d.is_empty() {
                continue;
            }
            let (mut pos, mut neg) = (vec![0.0f64; m], vec![0.0f64; m]);
            for &(j, push) in d {
                for dj in -before..=after {
                    let w = match dj {
                        -4..=4 => 1.0,
                        _ if dj < 0 => smoothstep(1.0 - (-dj - 4) as f64 / (before - 4) as f64),
                        _ => smoothstep(1.0 - (dj - 4) as f64 / (after - 4) as f64),
                    };
                    let q = (j as isize + dj).rem_euclid(m as isize) as usize;
                    let tgt = if push > 0.0 { &mut pos } else { &mut neg };
                    tgt[q] = tgt[q].max(push.abs() * w);
                }
            }
            let r = &mut rivals[ri];
            let push: Vec<f64> = (0..m).map(|j| pos[j] - neg[j]).collect();
            r.off = nodes.fit(&r.line_off, &push);
            r.run = r.run.relined(Line::from_nodes(track, nodes, &r.off));
            samples[ri] = sample(r, track, clip, count, dt);
        }
    }
    samples
}

/// Whether bike `i` keeps both rules against every other bike.
pub fn separated(all: &[&[BikeState]], i: usize) -> bool {
    let (side, follow) = clearance(all, i);
    side.dist >= SIDE_LAT && follow.dist >= FOLLOW_LON
}

pub struct Overtake {
    pub rival: usize,
    pub s: f64,
    pub t: f64,
    pub by_player: bool,
}

pub fn overtakes(player: &[BikeState], rivals: &[Vec<BikeState>]) -> Vec<Overtake> {
    let mut out = Vec::new();
    for (ri, r) in rivals.iter().enumerate() {
        for k in 1..player.len() {
            let (was, now) = (player[k - 1].s - r[k - 1].s, player[k].s - r[k].s);
            if (was < 0.0) != (now < 0.0) {
                out.push(Overtake { rival: ri, s: player[k].s, t: player[k].t, by_player: now > 0.0 });
            }
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

/// Closest approach of bike `i` to the bike at index `with`, at clip time `t`.
#[derive(Clone, Copy)]
pub struct Closest {
    pub dist: f64,
    pub with: usize,
    pub t: f64,
}

/// For bike `i` against every other bike, over all samples: the smallest |lat|
/// while |lon| < `SIDE_LON`, and the smallest |lon| while |lat| < `SIDE_LAT`.
pub fn clearance(all: &[&[BikeState]], i: usize) -> (Closest, Closest) {
    let none = Closest { dist: f64::INFINITY, with: i, t: 0.0 };
    let (mut side, mut follow) = (none, none);
    for (j, other) in all.iter().enumerate() {
        if j == i {
            continue;
        }
        for (a, b) in all[i].iter().zip(other.iter()) {
            let (lon, lat) = relative(a, b);
            if lon.abs() < SIDE_LON && lat.abs() < side.dist {
                side = Closest { dist: lat.abs(), with: j, t: a.t };
            }
            if lat.abs() < SIDE_LAT && lon.abs() < follow.dist {
                follow = Closest { dist: lon.abs(), with: j, t: a.t };
            }
        }
    }
    (side, follow)
}

/// Fastest speed (m/s) at which a rival 2.6..40 m ahead closes on the player's
/// racing line at the rival's own position (only within 1.5 m of that line).
pub fn max_cut_in(player: &[BikeState], rival: &[BikeState], dt: f64) -> f64 {
    let line_at = |s: f64| {
        let k = player.partition_point(|p| p.s < s).clamp(1, player.len() - 1);
        let (a, b) = (&player[k - 1], &player[k]);
        let f = ((s - a.s) / (b.s - a.s).max(1e-9)).clamp(0.0, 1.0);
        a.offset + (b.offset - a.offset) * f
    };
    let mut worst: f64 = 0.0;
    for k in 1..player.len() {
        let lon = relative(&player[k], &rival[k]).0;
        let off_line = (rival[k].offset - line_at(rival[k].s)).abs();
        if !(SIDE_LON..40.0).contains(&lon) || off_line > 1.5 {
            continue;
        }
        let before = (rival[k - 1].offset - line_at(rival[k - 1].s)).abs();
        worst = worst.max((before - off_line) / dt);
    }
    worst
}
