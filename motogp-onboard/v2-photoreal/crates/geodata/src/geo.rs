//! Geographic frames: local ENU (common::GeoOrigin) and web-mercator tile pixels.

use common::GeoOrigin;
use serde::Deserialize;

const R_EARTH: f64 = 6_378_137.0;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: GeoOrigin,
}

impl Frame {
    pub fn at(p: LatLon) -> Frame {
        Frame { origin: GeoOrigin { lat: p.lat, lon: p.lon } }
    }

    pub fn local(&self, p: LatLon) -> [f64; 2] {
        self.origin.to_local(p.lat, p.lon)
    }

    /// Exact inverse of `GeoOrigin::to_local`.
    pub fn latlon(&self, x: f64, y: f64) -> LatLon {
        LatLon {
            lat: self.origin.lat + (y / R_EARTH).to_degrees(),
            lon: self.origin.lon + (x / (R_EARTH * self.origin.lat.to_radians().cos())).to_degrees(),
        }
    }

    /// Global web-mercator pixel (256 px tiles) of a local point at zoom `z`.
    pub fn merc(&self, x: f64, y: f64, z: u32) -> [f64; 2] {
        merc_px(self.latlon(x, y), z)
    }
}

pub fn merc_px(p: LatLon, z: u32) -> [f64; 2] {
    let n = 256.0 * f64::from(1u32 << z);
    let phi = p.lat.to_radians();
    [
        (p.lon + 180.0) / 360.0 * n,
        (1.0 - (phi.tan() + 1.0 / phi.cos()).ln() / std::f64::consts::PI) / 2.0 * n,
    ]
}

/// Axis-aligned rectangle in the local frame (metres).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn around<'a>(pts: impl IntoIterator<Item = &'a [f64; 2]>) -> Rect {
        let mut r = Rect { x0: f64::MAX, y0: f64::MAX, x1: f64::MIN, y1: f64::MIN };
        for p in pts {
            r.x0 = r.x0.min(p[0]);
            r.y0 = r.y0.min(p[1]);
            r.x1 = r.x1.max(p[0]);
            r.y1 = r.y1.max(p[1]);
        }
        r
    }

    pub fn centered(c: [f64; 2], half: f64) -> Rect {
        Rect { x0: c[0] - half, y0: c[1] - half, x1: c[0] + half, y1: c[1] + half }
    }

    pub fn expand(&self, m: f64) -> Rect {
        Rect { x0: self.x0 - m, y0: self.y0 - m, x1: self.x1 + m, y1: self.y1 + m }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    pub fn center(&self) -> [f64; 2] {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }

}
