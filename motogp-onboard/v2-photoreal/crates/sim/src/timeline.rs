//! A bike's lap (line + bike + speed profile), extended past the line with an
//! easing-off tail, and interpolated kinematics at any time on its own clock.

use crate::bike::Bike;
use crate::geom::{Line, Track};
use crate::profile::{Ctx, Mods, Profile};

/// Deceleration (m/s^2) the rider settles to after the chequered flag.
const EASE_DECEL: f64 = 4.0;

pub struct Run {
    pub line: Line,
    pub bike: Bike,
    pub mods: Mods,
    pub prof: Profile,
}

impl Run {
    pub fn new(line: Line, bike: Bike, mods: Mods) -> Run {
        let prof = Ctx::new(&line, &bike, &mods).solve();
        Run { line, bike, mods, prof }
    }

    /// Same timing on a laterally shifted line (moving aside for another bike).
    pub fn relined(&self, line: Line) -> Run {
        Run { line, bike: self.bike.clone(), mods: self.mods.clone(), prof: self.prof.clone() }
    }

    pub fn ctx(&self) -> Ctx<'_> {
        Ctx::new(&self.line, &self.bike, &self.mods)
    }
}

struct Node {
    i: usize,
    s: f64,
    t: f64,
    v: f64,
    ax: f64,
    tyre: f64,
}

pub struct Timeline {
    nodes: Vec<Node>,
    pub lap_time: f64,
}

#[derive(Clone, Copy)]
pub struct Kin {
    pub s: f64,
    pub pos: [f64; 3],
    pub heading: f64,
    pub v: f64,
    pub ax: f64,
    pub tyre: f64,
    pub lean: f64,
    pub grade: f64,
    pub off: f64,
    pub after_flag: bool,
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Timeline {
    /// Lap from the line at full speed, then `tail` seconds easing off.
    pub fn new(run: &Run, track: &Track, tail: f64) -> Timeline {
        let (n, p) = (track.n(), &run.prof);
        let mut nodes: Vec<Node> = (0..n)
            .map(|i| Node { i, s: track.s[i], t: p.t[i], v: p.v[i], ax: p.ax[i], tyre: p.tyre[i] })
            .collect();
        let ctx = run.ctx();
        let (mut v, mut tau, mut k) = (p.v[0], 0.0, 0usize);
        loop {
            let i = k % n;
            let a = -EASE_DECEL * smoothstep(tau / 1.2);
            let ds = run.line.ds[i];
            let nv = (v * v + 2.0 * a * ds).max(1.0).sqrt().min(p.v[(i + 1) % n]);
            let ax = (nv * nv - v * v) / (2.0 * ds);
            let s = track.s[i] + track.length * (1 + k / n) as f64;
            nodes.push(Node { i, s, t: p.lap_time + tau, v, ax, tyre: ax + ctx.resist(i, v) });
            if tau > tail {
                break;
            }
            tau += 2.0 * ds / (v + nv);
            v = nv;
            k += 1;
        }
        Timeline { nodes, lap_time: p.lap_time }
    }

    pub fn at(&self, run: &Run, t: f64) -> Kin {
        let ns = &self.nodes;
        let k = ns.partition_point(|n| n.t <= t).clamp(1, ns.len() - 1) - 1;
        let (a, b) = (&ns[k], &ns[k + 1]);
        let f = ((t - a.t) / (b.t - a.t).max(1e-9)).clamp(0.0, 1.0);
        let l = |x: f64, y: f64| x + (y - x) * f;
        let line = &run.line;
        let (pa, pb) = (line.p[a.i], line.p[b.i]);
        let mut dh = line.heading[b.i] - line.heading[a.i];
        dh = (dh + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI) - std::f64::consts::PI;
        let ctx = run.ctx();
        Kin {
            s: l(a.s, b.s),
            pos: [l(pa[0], pb[0]), l(pa[1], pb[1]), l(pa[2], pb[2])],
            heading: line.heading[a.i] + dh * f,
            v: l(a.v, b.v),
            ax: l(a.ax, b.ax),
            tyre: l(a.tyre, b.tyre),
            lean: l(ctx.lean(a.i, a.v), ctx.lean(b.i, b.v)),
            grade: l(line.surface_pitch[a.i], line.surface_pitch[b.i]),
            off: l(line.off[a.i], line.off[b.i]),
            after_flag: t > self.lap_time,
        }
    }
}
