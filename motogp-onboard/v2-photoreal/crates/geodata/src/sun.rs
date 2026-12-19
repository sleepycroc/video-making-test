//! NOAA solar position (Meeus-based spreadsheet algorithm), UTC input.

pub struct Sun {
    pub elevation_deg: f64,
    /// Clockwise from true north.
    pub azimuth_deg: f64,
    /// ENU unit vector towards the sun.
    pub dir: [f64; 3],
}

fn julian_day(year: i32, month: u32, day: u32, hour_utc: f64) -> f64 {
    let (y, m) = if month <= 2 { (year - 1, month + 12) } else { (year, month) };
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y as f64 + 4716.0)).floor() + (30.6001 * (m as f64 + 1.0)).floor() + day as f64 + b - 1524.5
        + hour_utc / 24.0
}

pub fn position(lat: f64, lon: f64, (year, month, day): (i32, u32, u32), hour_utc: f64) -> Sun {
    let t = (julian_day(year, month, day, hour_utc) - 2_451_545.0) / 36_525.0;
    let l0 = (280.46646 + t * (36_000.76983 + t * 0.0003032)).rem_euclid(360.0);
    let m = 357.52911 + t * (35_999.05029 - 0.0001537 * t);
    let e = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
    let mr = m.to_radians();
    let c = mr.sin() * (1.914602 - t * (0.004817 + 0.000014 * t))
        + (2.0 * mr).sin() * (0.019993 - 0.000101 * t)
        + (3.0 * mr).sin() * 0.000289;
    let omega = (125.04 - 1934.136 * t).to_radians();
    let lambda = (l0 + c - 0.00569 - 0.00478 * omega.sin()).to_radians();
    let eps0 = 23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.00059 - t * 0.001813))) / 60.0) / 60.0;
    let eps = (eps0 + 0.00256 * omega.cos()).to_radians();
    let decl = (eps.sin() * lambda.sin()).asin();
    let y = (eps / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eot = 4.0
        * (y * (2.0 * l0r).sin() - 2.0 * e * mr.sin() + 4.0 * e * y * mr.sin() * (2.0 * l0r).cos()
            - 0.5 * y * y * (4.0 * l0r).sin()
            - 1.25 * e * e * (2.0 * mr).sin())
        .to_degrees();
    let tst = (hour_utc * 60.0 + eot + 4.0 * lon).rem_euclid(1440.0);
    let ha = if tst / 4.0 < 0.0 { tst / 4.0 + 180.0 } else { tst / 4.0 - 180.0 };
    let latr = lat.to_radians();
    let cos_zen = latr.sin() * decl.sin() + latr.cos() * decl.cos() * ha.to_radians().cos();
    let zen = cos_zen.clamp(-1.0, 1.0).acos();
    let az_cos = ((latr.sin() * zen.cos() - decl.sin()) / (latr.cos() * zen.sin())).clamp(-1.0, 1.0);
    let az = if ha > 0.0 {
        (az_cos.acos().to_degrees() + 180.0).rem_euclid(360.0)
    } else {
        (540.0 - az_cos.acos().to_degrees()).rem_euclid(360.0)
    };
    let el = std::f64::consts::FRAC_PI_2 - zen;
    let azr = az.to_radians();
    Sun { elevation_deg: el.to_degrees(), azimuth_deg: az, dir: [el.cos() * azr.sin(), el.cos() * azr.cos(), el.sin()] }
}
