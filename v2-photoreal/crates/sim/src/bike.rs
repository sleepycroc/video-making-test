//! Ducati Desmosedici GP25-class bike: engine, gearbox, aero and tyre limits.

pub const G: f64 = 9.81;
/// Air density at Mugello (~250 m asl, ~27 C race afternoon).
const RHO: f64 = 1.16;
/// Engine speed at which `GEAR_KMH` is quoted.
const RPM_REF: f64 = 18_000.0;
/// Hard limiter; the bike cannot be driven beyond this in top gear.
pub const LIMITER_RPM: f64 = 18_400.0;
/// Quickshifter upshift point.
pub const SHIFT_RPM: f64 = 17_900.0;
/// Road speed (km/h) at 18,000 rpm in each gear: overall ratios 11.75 .. 4.96 with a
/// 0.330 m rolling radius rear tyre.
pub const GEAR_KMH: [f64; 6] = [150.0, 190.0, 229.0, 268.0, 310.0, 356.0];
/// Crank power curve (rpm, hp).
const POWER_HP: [(f64, f64); 13] = [
    (4_000.0, 70.0),
    (6_000.0, 110.0),
    (8_000.0, 150.0),
    (10_000.0, 190.0),
    (12_000.0, 230.0),
    (13_000.0, 249.0),
    (14_000.0, 266.0),
    (15_000.0, 280.0),
    (16_000.0, 292.0),
    (17_000.0, 299.0),
    (17_500.0, 300.0),
    (18_000.0, 297.0),
    (18_400.0, 290.0),
];
const HP_TO_W: f64 = 745.7;
const WHEEL_RADIUS: f64 = 0.330;

#[derive(Clone, Debug)]
pub struct Bike {
    /// Bike + rider (kg).
    pub mass: f64,
    pub cda: f64,
    pub crr: f64,
    /// Crank-to-contact-patch efficiency.
    pub efficiency: f64,
    pub power_scale: f64,
    /// Peak lateral friction coefficient.
    pub mu_lat: f64,
    /// Rear-tyre drive grip (g) upright.
    pub mu_drive: f64,
    /// Combined front+rear braking grip (g) upright.
    pub mu_brake: f64,
    /// Drive force (g) at which the front lifts, before aero help.
    pub wheelie: f64,
    /// Total deceleration (g) at which the rear lifts (stoppie limit).
    pub stoppie: f64,
    /// Brake application rate (m/s^3).
    pub brake_jerk: f64,
    /// Maximum roll rate (rad/s).
    pub roll_rate: f64,
    /// Physical lean limit (rad).
    pub lean_max: f64,
}

impl Bike {
    pub fn gp25() -> Bike {
        Bike {
            mass: 157.0 + 70.0,
            cda: 0.320,
            crr: 0.018,
            efficiency: 0.90,
            power_scale: 1.0,
            mu_lat: 1.56,
            mu_drive: 1.30,
            mu_brake: 1.75,
            wheelie: 1.05,
            stoppie: 1.53,
            brake_jerk: 55.0,
            roll_rate: 150f64.to_radians(),
            lean_max: 62.5f64.to_radians(),
        }
    }

    pub fn scaled(&self, grip: f64, power: f64) -> Bike {
        Bike {
            mu_lat: self.mu_lat * grip,
            mu_drive: self.mu_drive * grip,
            mu_brake: self.mu_brake * grip,
            power_scale: self.power_scale * power,
            ..self.clone()
        }
    }

    pub fn crank_power(rpm: f64) -> f64 {
        let t = &POWER_HP;
        if rpm <= t[0].0 {
            return t[0].1 * HP_TO_W;
        }
        for w in t.windows(2) {
            if rpm <= w[1].0 {
                let f = (rpm - w[0].0) / (w[1].0 - w[0].0);
                return (w[0].1 + (w[1].1 - w[0].1) * f) * HP_TO_W;
            }
        }
        0.0
    }

    pub fn rpm(v: f64, gear: u8) -> f64 {
        RPM_REF * v * 3.6 / GEAR_KMH[gear as usize - 1]
    }

    /// Overall reduction (engine revs per rear-wheel rev) for the report.
    pub fn overall_ratio(gear: u8) -> f64 {
        let v = GEAR_KMH[gear as usize - 1] / 3.6;
        RPM_REF / 60.0 / (v / (2.0 * std::f64::consts::PI * WHEEL_RADIUS))
    }

    pub fn v_max() -> f64 {
        GEAR_KMH[5] / 3.6 * LIMITER_RPM / RPM_REF
    }

    /// Best-gear engine drive acceleration at the contact patch (m/s^2).
    pub fn drive_accel(&self, v: f64) -> f64 {
        let p = (1..=6u8)
            .map(|g| Bike::rpm(v, g))
            .filter(|&r| r <= LIMITER_RPM)
            .map(Bike::crank_power)
            .fold(0.0, f64::max);
        p * self.efficiency * self.power_scale / (self.mass * v.max(3.0))
    }

    pub fn drag(&self, v: f64) -> f64 {
        0.5 * RHO * self.cda * v * v / self.mass
    }

    /// Winglet downforce on the front raises the wheelie threshold (m/s^2).
    pub fn wheelie_limit(&self, v: f64, load: f64) -> f64 {
        self.wheelie * load + 3.5e-4 * v * v
    }

    /// Physical roll angle for a kinematic lean `tk` = atan(ay / g): tyre
    /// cross-section adds lean, the rider hanging off removes some.
    pub fn phys_lean(tk: f64) -> f64 {
        let a = tk.abs();
        let tyre = (0.065 * a.sin() / 0.56).asin();
        let x = (a / 0.70).min(1.0);
        let hang = 0.045 * x * x * (3.0 - 2.0 * x);
        (a + tyre - hang).copysign(tk)
    }

    /// Largest usable ay / g_eff: the smaller of grip and the lean limit.
    pub fn lat_coef(&self) -> f64 {
        let (mut lo, mut hi) = (0.0, 1.5);
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            if Bike::phys_lean(m) < self.lean_max {
                lo = m
            } else {
                hi = m
            }
        }
        self.mu_lat.min(lo.tan())
    }
}
