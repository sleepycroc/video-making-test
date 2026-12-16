//! Mugello-like closed test track (clockwise, 15 corners, ~14 m wide), used with
//! `--synthetic` while the real OSM/DEM track asset is unavailable.

use common::{CornerInfo, GeoOrigin, KerbSpan, TrackAsset, TrackPoint};
use std::f64::consts::PI;

enum Seg {
    Straight(f64),
    /// name, angle (deg, + = left), radius (m)
    Turn(&'static str, f64, f64),
}

const LAYOUT: [Seg; 31] = [
    Seg::Straight(640.0),
    Seg::Turn("San Donato", -110.0, 32.0),
    Seg::Straight(60.0),
    Seg::Turn("Luco", 60.0, 40.0),
    Seg::Straight(30.0),
    Seg::Turn("Poggio Secco", -75.0, 45.0),
    Seg::Straight(260.0),
    Seg::Turn("Materassi", 55.0, 95.0),
    Seg::Straight(90.0),
    Seg::Turn("Borgo San Lorenzo", -80.0, 50.0),
    Seg::Straight(170.0),
    Seg::Turn("Casanova", 75.0, 60.0),
    Seg::Straight(60.0),
    Seg::Turn("Savelli", -85.0, 60.0),
    Seg::Straight(250.0),
    Seg::Turn("Arrabbiata 1", -80.0, 140.0),
    Seg::Straight(100.0),
    Seg::Turn("Arrabbiata 2", -75.0, 130.0),
    Seg::Straight(220.0),
    Seg::Turn("Scarperia", -95.0, 55.0),
    Seg::Straight(40.0),
    Seg::Turn("Palagio", 90.0, 70.0),
    Seg::Straight(450.0),
    Seg::Turn("Correntaio", -115.0, 42.0),
    Seg::Straight(160.0),
    Seg::Turn("Biondetti 1", 55.0, 120.0),
    Seg::Straight(20.0),
    Seg::Turn("Biondetti 2", -60.0, 120.0),
    Seg::Straight(230.0),
    Seg::Turn("Bucine", -160.0, 60.0),
    Seg::Straight(500.0),
];

pub fn mugello_like() -> TrackAsset {
    let (left, right): (f64, f64) = LAYOUT.iter().fold((0.0, 0.0), |(l, r), s| match s {
        Seg::Turn(_, a, _) if *a > 0.0 => (l + a, r),
        Seg::Turn(_, a, _) => (l, r - a),
        Seg::Straight(_) => (l, r),
    });
    let right_scale = (360.0 + left) / right;
    let mut kappa = Vec::new();
    let mut arcs = Vec::new();
    for seg in &LAYOUT {
        match seg {
            Seg::Straight(len) => kappa.extend(std::iter::repeat(0.0).take(*len as usize)),
            Seg::Turn(name, a, r) => {
                let ang = if *a < 0.0 { a * right_scale } else { *a };
                let len = (r * ang.abs().to_radians()).round() as usize;
                arcs.push((*name, kappa.len(), len, if ang < 0.0 { 1 } else { -1 }));
                kappa.extend(std::iter::repeat(ang.to_radians() / len as f64).take(len));
            }
        }
    }
    let n = kappa.len();
    let kappa = crate::geom::smooth(&kappa, 9.0);
    let total: f64 = kappa.iter().sum();
    let mut xy = vec![[0.0f64; 2]; n + 1];
    let mut h = 0.0;
    for i in 0..n {
        h += kappa[i] * (-2.0 * PI / total);
        xy[i + 1] = [xy[i][0] + h.cos(), xy[i][1] + h.sin()];
    }
    let err = xy[n];
    let points = (0..n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let s = i as f64;
            let z = 250.0 + 14.0 * (2.0 * PI * f).sin() + 6.0 * (4.0 * PI * f + 1.0).sin();
            TrackPoint { s, pos: [xy[i][0] - err[0] * f, xy[i][1] - err[1] * f, z], half_left: 7.0, half_right: 7.0 }
        })
        .collect();
    let mut corners = Vec::new();
    let mut kerbs = Vec::new();
    for (k, (name, start, len, dir)) in arcs.into_iter().enumerate() {
        let (a, b) = (start as f64, (start + len) as f64);
        corners.push(CornerInfo { number: k as u32 + 1, name: name.to_string(), s_start: a - 25.0, s_end: b + 15.0, direction: dir });
        let mid = 0.5 * (a + b);
        kerbs.push(KerbSpan { s_start: mid - 20.0, s_end: mid + 20.0, side: dir, width: 1.0 });
        kerbs.push(KerbSpan { s_start: b - 5.0, s_end: b + 35.0, side: -dir, width: 1.0 });
    }
    TrackAsset { origin: GeoOrigin { lat: 43.9975, lon: 11.3719 }, points, length: n as f64, corners, kerbs, pit_lane: vec![] }
}
