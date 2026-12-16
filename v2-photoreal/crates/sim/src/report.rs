//! Validation table for the player's lap and the debug CSV.

use crate::bike::{Bike, GEAR_KMH, G, LIMITER_RPM};
use crate::geom::Track;
use crate::rivals::{Rival, Role};
use crate::separation;
use common::{BikeState, CornerInfo};
use std::fmt::Write as _;

fn kmh(v: f64) -> f64 {
    v * 3.6
}

pub fn locate(corners: &[CornerInfo], s: f64, length: f64) -> String {
    let s = s.rem_euclid(length);
    if let Some(c) = corners.iter().find(|c| s >= c.s_start && s <= c.s_end) {
        return c.name.clone();
    }
    match corners.iter().find(|c| c.s_start > s).or(corners.first()) {
        Some(c) => format!("approach to {}", c.name),
        None => "straight".into(),
    }
}

/// Longitudinal and lateral acceleration (m/s^2) per sample, from speed and heading.
fn accels(st: &[BikeState], dt: f64) -> Vec<(f64, f64)> {
    (0..st.len())
        .map(|k| {
            let (a, b) = (k.saturating_sub(3), (k + 3).min(st.len() - 1));
            let span = (b - a) as f64 * dt;
            let mut dh = st[b].heading - st[a].heading;
            dh = (dh + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI) - std::f64::consts::PI;
            ((st[b].speed - st[a].speed) / span, st[k].speed * dh / span)
        })
        .collect()
}

pub fn player_table(st: &[BikeState], dt: f64, lap_time: f64, corners: &[CornerInfo], length: f64) -> String {
    let lap: Vec<&BikeState> = st.iter().filter(|s| s.t <= lap_time).collect();
    let acc = accels(st, dt);
    let mut o = String::new();
    let _ = writeln!(o, "Lap time            {}:{:06.3}", (lap_time / 60.0) as u32, lap_time % 60.0);
    let top = lap.iter().max_by(|a, b| a.speed.total_cmp(&b.speed)).copied().copied().unwrap_or_default();
    let _ = writeln!(o, "Top speed           {:.1} km/h at s={:.0} m ({})", kmh(top.speed), top.s, locate(corners, top.s, length));
    let k_brake = (0..lap.len()).min_by(|&a, &b| acc[a].0.total_cmp(&acc[b].0)).unwrap_or(0);
    let _ = writeln!(o, "Max braking         {:.2} g at s={:.0} m ({})", -acc[k_brake].0 / G, lap[k_brake].s, locate(corners, lap[k_brake].s, length));
    let k_lat = (0..lap.len()).max_by(|&a, &b| acc[a].1.abs().total_cmp(&acc[b].1.abs())).unwrap_or(0);
    let _ = writeln!(o, "Max lateral         {:.2} g at s={:.0} m ({})", acc[k_lat].1.abs() / G, lap[k_lat].s, locate(corners, lap[k_lat].s, length));
    let wh = lap.iter().max_by(|a, b| a.pitch.total_cmp(&b.pitch)).copied().copied().unwrap_or_default();
    let dv = lap.iter().min_by(|a, b| a.pitch.total_cmp(&b.pitch)).copied().copied().unwrap_or_default();
    let _ = writeln!(o, "Max wheelie pitch   {:+.2} deg at s={:.0} m ({})", wh.pitch.to_degrees(), wh.s, locate(corners, wh.s, length));
    let _ = writeln!(o, "Max fork dive       {:+.2} deg at s={:.0} m", dv.pitch.to_degrees(), dv.s);
    let max_lean = lap.iter().map(|s| s.lean.abs()).fold(0.0, f64::max);
    let max_rpm = st.iter().map(|s| s.rpm).fold(0.0, f64::max);
    let _ = writeln!(o, "Max lean            {:.1} deg    max rpm {:.0}", max_lean.to_degrees(), max_rpm);
    let _ = writeln!(o, "\n {:<3} {:<20} {:>9} {:>9} {:>5} {:>10}", "#", "corner", "min km/h", "lean deg", "gear", "entry km/h");
    for c in corners {
        let inside: Vec<&&BikeState> = lap.iter().filter(|s| s.s >= c.s_start && s.s <= c.s_end).collect();
        let Some(min) = inside.iter().min_by(|a, b| a.speed.total_cmp(&b.speed)) else { continue };
        let lean = inside.iter().map(|s| s.lean.abs()).fold(0.0, f64::max);
        let entry = lap.iter().filter(|s| s.s < min.s && s.s > min.s - 600.0).map(|s| s.speed).fold(0.0, f64::max);
        let _ = writeln!(o, " {:<3} {:<20} {:>9.1} {:>9.1} {:>5} {:>10.1}", c.number, c.name, kmh(min.speed), lean.to_degrees(), min.gear, kmh(entry));
    }
    o
}

/// Brembo reference for San Donato (2025): 342 -> 92 km/h, 5.0 s, 279 m, 1.5 g.
pub fn brake_zone(st: &[BikeState], corner: &CornerInfo) -> String {
    let Some(k_min) = (0..st.len()).filter(|&k| st[k].s >= corner.s_start && st[k].s <= corner.s_end).min_by(|&a, &b| st[a].speed.total_cmp(&st[b].speed)) else {
        return String::new();
    };
    let back = k_min.saturating_sub(2400);
    let top = (back..k_min).max_by(|&a, &b| st[a].speed.total_cmp(&st[b].speed)).unwrap_or(k_min);
    let k0 = (top..k_min).find(|&k| st[k].brake > 0.05).unwrap_or(top);
    let (a, b) = (&st[k0], &st[k_min]);
    format!(
        "{} braking: {:.0} -> {:.0} km/h in {:.2} s over {:.0} m (Brembo 2025: 342 -> 92 km/h, 5.0 s, 279 m)\n",
        corner.name,
        kmh(a.speed),
        kmh(b.speed),
        b.t - a.t,
        b.s - a.s
    )
}

pub fn gearbox() -> String {
    let mut o = String::from("Gearbox             ");
    for g in 1..=6u8 {
        let _ = write!(o, "{g}: {:.2} ({:.0} km/h)  ", Bike::overall_ratio(g), GEAR_KMH[g as usize - 1] * LIMITER_RPM / 18_000.0);
    }
    o.push('\n');
    o
}

fn check(o: &mut String, ok: bool, what: String) -> bool {
    let _ = writeln!(o, "  [{}] {what}", if ok { "PASS" } else { "FAIL" });
    ok
}

/// The table, and whether the hard separation rules hold for every bike.
pub fn rivals(track: &Track, player: &[BikeState], riders: &[Rival], rs: &[Vec<BikeState>], dt: f64, lap_time: f64) -> (String, bool) {
    let mut o = String::from("\nRivals\n");
    for r in riders {
        let pace = r.run.prof.lap_time / lap_time - 1.0;
        let plan = match (&r.spec.role, r.pass_s) {
            (Role::Pass { .. }, Some(s)) => format!("planned pass at s={s:.0} ({})", locate(&track.corners, s, track.length)),
            _ => "stays ahead".into(),
        };
        let _ = writeln!(o, "  #{:<2} {:<18} starts {:.2} s ahead, lap {:.3} s ({:+.2}%), {plan}", r.spec.number, r.spec.rider, r.gap, r.run.prof.lap_time, pace * 100.0);
    }
    let passes = separation::overtakes(player, rs);
    let _ = writeln!(o, "Overtakes");
    for p in &passes {
        let r = &riders[p.rival].spec;
        let who = if p.by_player { format!("player passes #{} {}", r.number, r.rider) } else { format!("#{} {} passes player", r.number, r.rider) };
        let _ = writeln!(o, "  t={:6.2} s  s={:6.0} m  {who} ({})", p.t, p.s, locate(&track.corners, p.s, track.length));
    }
    let mut all: Vec<&[BikeState]> = vec![player];
    all.extend(rs.iter().map(|v| v.as_slice()));
    let _ = writeln!(o, "Separation (world frame, every 240 Hz sample, against all other bikes)");
    let mut separated = true;
    let names: Vec<String> = std::iter::once("#93 Marc Marquez".to_string()).chain(riders.iter().map(|r| format!("#{} {}", r.spec.number, r.spec.rider))).collect();
    let near = |c: separation::Closest| if c.dist.is_finite() { format!("{:5.2} m (vs {}, t={:.1} s)", c.dist, names[c.with], c.t) } else { "never".into() };
    for (i, name) in names.iter().enumerate() {
        let (side, follow) = separation::clearance(&all, i);
        let ok = separation::separated(&all, i);
        separated &= ok;
        let _ = writeln!(
            o,
            "  [{}] {name:<22} min |lat| while |lon| < {} m: {:<36} min |lon| while |lat| < {} m: {}",
            if ok { "PASS" } else { "FAIL" },
            separation::SIDE_LON,
            near(side),
            separation::SIDE_LAT,
            near(follow)
        );
    }
    let cut = rs.iter().map(|r| separation::max_cut_in(player, r, dt)).fold(0.0, f64::max);
    let top = player.iter().filter(|s| s.t <= lap_time).map(|s| s.speed * 3.6).fold(0.0, f64::max);
    let _ = writeln!(o, "Checks");
    check(&mut o, (104.0..=109.0).contains(&lap_time), format!("lap time {lap_time:.3} s in 104..109 s (Mugello target)"));
    check(&mut o, (350.0..=366.0).contains(&top), format!("top speed {top:.1} km/h in 350..366"));
    let gaps_ok = riders.iter().all(|r| (0.3..=3.0).contains(&r.gap));
    check(&mut o, gaps_ok, "rival start gaps in 0.3..3.0 s".into());
    let pace_ok = riders.iter().all(|r| (0.0019..=0.0061).contains(&(r.run.prof.lap_time / lap_time - 1.0).abs()));
    check(&mut o, pace_ok, "rival pace within 0.2..0.6 % of the player".into());
    let by_player = passes.iter().filter(|p| p.by_player).count();
    let planned = passes.iter().all(|p| p.by_player && matches!(riders[p.rival].spec.role, Role::Pass { .. }));
    check(&mut o, by_player == 2 && planned, format!("player makes exactly 2 overtakes, none lost (made {by_player})"));
    check(&mut o, separated, format!("side by side >= {} m apart, following >= {} m behind", separation::SIDE_LAT, separation::FOLLOW_LON));
    check(&mut o, cut < 1.0, format!("max rival drift onto the player's line while 2.6..40 m ahead: {cut:.2} m/s"));
    (o, separated)
}

pub fn debug_csv(st: &[BikeState]) -> String {
    let mut o = String::from("s,t,speed_kmh,lean_deg,pitch_deg,gear,rpm,offset,throttle,brake,hang_off,tuck\n");
    for s in st {
        let _ = writeln!(
            o,
            "{:.2},{:.4},{:.2},{:.2},{:.3},{},{:.0},{:.3},{:.3},{:.3},{:.3},{:.3}",
            s.s,
            s.t,
            kmh(s.speed),
            s.lean.to_degrees(),
            s.pitch.to_degrees(),
            s.gear,
            s.rpm,
            s.offset,
            s.throttle,
            s.brake,
            s.hang_off,
            s.tuck
        );
    }
    o
}
