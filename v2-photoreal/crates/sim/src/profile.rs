//! Quasi-steady-state lap speed profile: friction ellipse, power, wheelie, stoppie,
//! drag and gradient, with jerk-limited brake application and a roll-rate limit.

use crate::bike::{Bike, G};
use crate::geom::Line;

/// Per-index multipliers (rider style / slipstream / local weaknesses).
#[derive(Clone)]
pub struct Mods {
    pub power: Vec<f64>,
    pub brake: Vec<f64>,
    pub drag: Vec<f64>,
}

impl Mods {
    pub fn neutral(n: usize) -> Mods {
        Mods { power: vec![1.0; n], brake: vec![1.0; n], drag: vec![1.0; n] }
    }
}

#[derive(Clone)]
pub struct Profile {
    pub v: Vec<f64>,
    /// Net longitudinal acceleration from i to i+1 (m/s^2).
    pub ax: Vec<f64>,
    /// Tyre longitudinal force / mass (+ drive, - brake).
    pub tyre: Vec<f64>,
    /// Time at index i from the line (t[n] = lap time).
    pub t: Vec<f64>,
    pub lap_time: f64,
}

pub struct Ctx<'a> {
    pub l: &'a Line,
    pub b: &'a Bike,
    pub m: &'a Mods,
    lat: f64,
}

impl<'a> Ctx<'a> {
    pub fn new(l: &'a Line, b: &'a Bike, m: &'a Mods) -> Ctx<'a> {
        Ctx { l, b, m, lat: b.lat_coef() }
    }

    pub fn load(&self, i: usize, v: f64) -> f64 {
        (G * self.l.grade[i].cos() + v * v * self.l.kv[i]).clamp(0.9 * G, 1.05 * G)
    }

    fn ellipse(&self, i: usize, v: f64) -> (f64, f64) {
        let load = self.load(i, v);
        let r = (v * v * self.l.kappa[i].abs() / (self.lat * load)).min(1.0);
        ((1.0 - r * r).max(0.0).sqrt(), load)
    }

    pub fn resist(&self, i: usize, v: f64) -> f64 {
        self.b.drag(v) * self.m.drag[i] + self.b.crr * G + G * self.l.grade[i].sin()
    }

    fn tyre_drive(&self, i: usize, v: f64) -> f64 {
        let (e, load) = self.ellipse(i, v);
        (self.b.drive_accel(v) * self.m.power[i]).min(self.b.mu_drive * e * load).min(self.b.wheelie_limit(v, load))
    }

    fn tyre_brake(&self, i: usize, v: f64) -> f64 {
        let (e, load) = self.ellipse(i, v);
        let stoppie = self.b.stoppie * load - self.resist(i, v);
        ((self.b.mu_brake * e * load).min(stoppie) * self.m.brake[i]).max(0.0)
    }

    fn v_lat(&self, i: usize) -> f64 {
        let k = self.l.kappa[i].abs();
        if k < 1e-9 {
            return f64::INFINITY;
        }
        let mut v = (self.lat * G / k).sqrt();
        for _ in 0..4 {
            v = (self.lat * self.load(i, v) / k).sqrt();
        }
        v
    }

    /// Lean (physical, signed, + = right) for speed v at index i.
    pub fn lean(&self, i: usize, v: f64) -> f64 {
        let lean = Bike::phys_lean((v * v * self.l.kappa[i] / self.load(i, v)).atan());
        -lean.clamp(-self.b.lean_max, self.b.lean_max)
    }

    fn qss(&self, cap: &[f64]) -> Vec<f64> {
        let n = self.l.p.len();
        let ds = &self.l.ds;
        let vlat: Vec<f64> = (0..n).map(|i| self.v_lat(i).min(cap[i]).min(Bike::v_max())).collect();
        let k0 = (0..n).min_by(|&a, &b| vlat[a].total_cmp(&vlat[b])).unwrap_or(0);
        let idx = |j: usize| (k0 + j) % n;
        let mut vf = vec![0.0; n + 1];
        vf[0] = vlat[k0];
        for j in 0..n {
            let i = idx(j);
            let a = self.tyre_drive(i, vf[j]) - self.resist(i, vf[j]);
            vf[j + 1] = (vf[j] * vf[j] + 2.0 * a * ds[i]).max(1.0).sqrt().min(vlat[idx(j + 1)]);
        }
        let mut vb = vec![0.0; n + 1];
        vb[n] = vlat[k0];
        for j in (0..n).rev() {
            let i = idx(j);
            let d = self.tyre_brake(i, vb[j + 1]) + self.resist(i, vb[j + 1]);
            vb[j] = (vb[j + 1] * vb[j + 1] + 2.0 * d * ds[i]).max(1.0).sqrt().min(vlat[i]);
        }
        let mut sc = vec![0.0; n + 1];
        for j in 0..n {
            sc[j + 1] = sc[j] + ds[idx(j)];
        }
        let mut v: Vec<f64> = vf.iter().zip(&vb).map(|(a, b)| a.min(*b)).collect();
        let braking = |j: usize| vb[j] < vf[j] - 1e-6;
        for j in 1..n {
            if braking(j) && !braking(j - 1) {
                self.brake_ramp(&sc, &vb, &mut v, sc[j], &idx);
            }
        }
        let mut out = vec![0.0; n];
        for j in 0..n {
            out[idx(j)] = v[j];
        }
        out
    }

    /// Moves a braking onset earlier so the brake force ramps at `brake_jerk`
    /// and joins the full-braking curve `vb` without exceeding it.
    fn brake_ramp(&self, sc: &[f64], vb: &[f64], v: &mut [f64], s_onset: f64, idx: &dyn Fn(usize) -> usize) {
        let at = |arr: &[f64], s: f64| {
            let j = sc.partition_point(|&x| x <= s).clamp(1, sc.len() - 1) - 1;
            let f = ((s - sc[j]) / (sc[j + 1] - sc[j]).max(1e-9)).clamp(0.0, 1.0);
            (j, arr[j] + (arr[j + 1] - arr[j]) * f)
        };
        let sim = |sb: f64, v: &[f64]| -> Option<Vec<(f64, f64)>> {
            let (mut s, mut speed, mut tau) = (sb, at(v, sb).1, 0.0);
            let mut traj = vec![(s, speed)];
            loop {
                let (j, vmax) = at(vb, s);
                if speed > vmax + 1e-3 || j + 1 >= sc.len() - 1 {
                    return None;
                }
                let i = idx(j);
                let full = self.tyre_brake(i, speed);
                if self.b.brake_jerk * tau >= full {
                    return Some(traj);
                }
                let d = self.b.brake_jerk * tau + self.resist(i, speed);
                let h = 0.25;
                let nv = (speed * speed - 2.0 * d * h).max(1.0).sqrt();
                tau += 2.0 * h / (speed + nv);
                s += h;
                speed = nv;
                traj.push((s, speed));
            }
        };
        let (mut lo, mut hi) = ((s_onset - 400.0).max(0.0), s_onset);
        if sim(lo, v).is_none() {
            return;
        }
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if sim(mid, v).is_some() {
                lo = mid
            } else {
                hi = mid
            }
        }
        let Some(traj) = sim(lo, v) else { return };
        let mut k = 0;
        for j in 0..sc.len() {
            if sc[j] < traj[0].0 || sc[j] > traj[traj.len() - 1].0 {
                continue;
            }
            while k + 1 < traj.len() && traj[k + 1].0 < sc[j] {
                k += 1;
            }
            let (a, b) = (traj[k], traj[(k + 1).min(traj.len() - 1)]);
            let f = if b.0 > a.0 { (sc[j] - a.0) / (b.0 - a.0) } else { 0.0 };
            v[j] = v[j].min(a.1 + (b.1 - a.1) * f.clamp(0.0, 1.0));
        }
    }

    fn roll_limited(&self, v: &[f64], cap: &mut [f64]) -> bool {
        let n = v.len();
        let th: Vec<f64> = (0..n).map(|i| self.lean(i, v[i])).collect();
        let mut hit = false;
        for i in 0..n {
            let (a, b) = ((i + n - 1) % n, (i + 1) % n);
            let w = v[i] * (th[b] - th[a]) / (self.l.ds[a] + self.l.ds[i]);
            if w.abs() > self.b.roll_rate {
                let lim = v[i] * (self.b.roll_rate / w.abs()).cbrt() * 0.995;
                for k in 0..13 {
                    let q = (i + n + k - 6) % n;
                    cap[q] = cap[q].min(lim);
                }
                hit = true;
            }
        }
        hit
    }

    pub fn solve(&self) -> Profile {
        let n = self.l.p.len();
        let mut cap = vec![f64::INFINITY; n];
        let mut v = self.qss(&cap);
        for _ in 0..20 {
            if !self.roll_limited(&v, &mut cap) {
                break;
            }
            v = self.qss(&cap);
        }
        let mut t = vec![0.0; n + 1];
        for i in 0..n {
            t[i + 1] = t[i] + 2.0 * self.l.ds[i] / (v[i] + v[(i + 1) % n]);
        }
        self.profile(v, t)
    }

    /// Profile that passes index i at time `t[i]` (t[n] = lap time).
    pub fn timed(&self, t: Vec<f64>) -> Profile {
        let n = self.l.p.len();
        let seg: Vec<f64> = (0..n).map(|i| self.l.ds[i] / (t[i + 1] - t[i])).collect();
        let v = (0..n).map(|i| 0.5 * (seg[(i + n - 1) % n] + seg[i])).collect();
        self.profile(v, t)
    }

    fn profile(&self, v: Vec<f64>, t: Vec<f64>) -> Profile {
        let n = v.len();
        let ax: Vec<f64> = (0..n).map(|i| (v[(i + 1) % n].powi(2) - v[i].powi(2)) / (2.0 * self.l.ds[i])).collect();
        let tyre = (0..n).map(|i| ax[i] + self.resist(i, v[i])).collect();
        Profile { lap_time: t[n], v, ax, tyre, t }
    }
}
