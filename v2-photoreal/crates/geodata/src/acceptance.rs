//! Smoothness / stability checks printed with every run.

use crate::centerline::dist;
use crate::corners::apex;
use crate::track::Geom;
use common::{CornerInfo, TrackAsset};

/// Main straight from the Bucine exit to the San Donato braking zone (s relative to the line).
const MAIN_STRAIGHT: (f64, f64) = (-400.0, 690.0);
const WINDOW: f64 = 50.0;
const MAX_STRAIGHT_DEG: f64 = 0.8;
const MIN_STRAIGHT_LEN: f64 = 150.0;
/// Corner spans are trimmed by this much when a gap between corners is checked as a straight.
const TRIM: f64 = 30.0;
const MAX_APEX_SHIFT: f64 = 3.0;

fn heading(g: &Geom, s: f64) -> f64 {
    let t = g.tan[g.index_at(s)];
    t[1].atan2(t[0])
}

/// Largest heading change (deg) over any 50 m window inside [s0, s1].
fn max_turn(g: &Geom, s0: f64, s1: f64) -> f64 {
    let mut worst = 0.0f64;
    let mut s = s0;
    while s + WINDOW <= s1 {
        let d = (heading(g, s + WINDOW) - heading(g, s) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        worst = worst.max(d.abs().to_degrees());
        s += g.ds();
    }
    worst
}

pub fn print(g: &Geom, corners: &[CornerInfo], previous: Option<&TrackAsset>) {
    let main = max_turn(g, MAIN_STRAIGHT.0, MAIN_STRAIGHT.1);
    let verdict = |ok: bool| if ok { "PASS" } else { "FAIL" };
    println!(
        "straight check        main straight s [{}, {}]: max heading change {main:.2} deg / 50 m (limit {MAX_STRAIGHT_DEG}) {}",
        MAIN_STRAIGHT.0, MAIN_STRAIGHT.1, verdict(main < MAX_STRAIGHT_DEG)
    );
    for w in corners.windows(2) {
        let (s0, s1) = (w[0].s_end + TRIM, w[1].s_start - TRIM);
        if s1 - s0 >= MIN_STRAIGHT_LEN {
            println!("                      {:>2} -> {:<2} s [{s0:.0}, {s1:.0}]: {:.2} deg / 50 m", w[0].number, w[1].number, max_turn(g, s0, s1));
        }
    }
    println!("lap length check      {:.1} m vs 5245 m: {:+.2}% {}", g.len, (g.len / 5245.0 - 1.0) * 100.0, verdict((g.len / 5245.0 - 1.0).abs() < 0.015));
    let Some(prev) = previous else {
        println!("apex check            no previous assets/track.json to compare against");
        return;
    };
    let pg = Geom::new(
        prev.points.iter().map(|p| [p.pos[0], p.pos[1]]).collect(),
        prev.points.iter().map(|p| p.half_left).collect(),
        prev.points.iter().map(|p| p.half_right).collect(),
        prev.points.iter().map(|p| p.pos[2]).collect(),
    );
    let shifts: Vec<(u32, f64)> = corners
        .iter()
        .filter_map(|c| {
            let old = prev.corners.iter().find(|o| o.number == c.number)?;
            Some((c.number, dist(apex(g, c), apex(&pg, old))))
        })
        .collect();
    let worst = shifts.iter().map(|s| s.1).fold(0.0, f64::max);
    let list: Vec<String> = shifts.iter().map(|(n, d)| format!("{n}:{d:.2}")).collect();
    println!("apex check            shift vs previous track.json max {worst:.2} m (limit {MAX_APEX_SHIFT}) {}  [{}]", verdict(worst < MAX_APEX_SHIFT), list.join(" "));
}
