//! Cross-check of the terrarium track profile against EU-DEM 25 m (OpenTopoData). Terrarium
//! carries a ~25 m deep pit along the second half of the main straight that EU-DEM, SRTM and
//! ASTER all lack; samples deviating by more than MAX_DEV are replaced by the reference.

use crate::error::{GeoError, Result};
use crate::fetch::{self, Body, Request};
use crate::geo::Frame;
use serde::Deserialize;

const API: &str = "https://api.opentopodata.org/v1/eudem25m";
const STEP: usize = 10;
const BATCH: usize = 100;
const MAX_DEV: f64 = 5.0;
/// Repaired stretches grow by this many samples on each side.
const MARGIN: usize = 60;

#[derive(Deserialize)]
struct Response {
    results: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    elevation: Option<f64>,
}

pub struct Repair {
    pub replaced: usize,
    pub max_dev: f64,
}

fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// EU-DEM height at every STEP-th centreline sample.
fn reference(frame: &Frame, pts: &[[f64; 2]]) -> Result<Vec<f64>> {
    let locs: Vec<String> = pts
        .iter()
        .step_by(STEP)
        .map(|p| {
            let ll = frame.latlon(p[0], p[1]);
            format!("{:.6},{:.6}", ll.lat, ll.lon)
        })
        .collect();
    let mut out = Vec::with_capacity(locs.len());
    for chunk in locs.chunks(BATCH) {
        let query = chunk.join("|");
        let path = common::workspace_root().join(format!("cache/eudem/{:016x}.json", fnv1a(&query)));
        let fresh = !path.exists();
        let bytes = fetch::cached(Request::Get(&format!("{API}?locations={query}")), Body::Json, &path)?;
        if fresh {
            // OpenTopoData's public API allows one request per second.
            std::thread::sleep(std::time::Duration::from_millis(1100));
        }
        let resp: Response = serde_json::from_slice(&bytes)?;
        for s in resp.results {
            out.push(s.elevation.ok_or_else(|| GeoError::Data("EU-DEM returned no elevation".into()))?);
        }
    }
    Ok(out)
}

/// Replaces artefacts in `z` (one value per centreline sample) by the EU-DEM reference.
pub fn repair(frame: &Frame, pts: &[[f64; 2]], z: &mut [f64]) -> Result<Repair> {
    let refs = reference(frame, pts)?;
    let n = z.len();
    let at = |i: usize| {
        let (k, f) = (i / STEP, (i % STEP) as f64 / STEP as f64);
        let next = refs[(k + 1) % refs.len()];
        refs[k] * (1.0 - f) + next * f
    };
    let dev: Vec<f64> = (0..n).map(|i| z[i] - at(i)).collect();
    let max_dev = dev.iter().fold(0.0f64, |a, d| a.max(d.abs()));
    let bad: Vec<bool> = (0..n).map(|i| (0..=2 * MARGIN).any(|k| dev[(i + n + k - MARGIN) % n].abs() > MAX_DEV)).collect();
    let mut replaced = 0;
    for i in (0..n).filter(|&i| bad[i]) {
        z[i] = at(i);
        replaced += 1;
    }
    Ok(Repair { replaced, max_dev })
}
