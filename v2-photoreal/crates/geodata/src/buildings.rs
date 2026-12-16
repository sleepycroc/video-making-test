//! Extruded building footprints from OSM.

use crate::geo::Frame;
use crate::osm::Way;
use crate::poly::signed_area;
use common::Building;

const LEVEL_HEIGHT: f64 = 3.2;

/// Counter-clockwise footprint without the closing vertex.
pub fn footprint(frame: &Frame, w: &Way) -> Vec<[f64; 2]> {
    let mut ring: Vec<[f64; 2]> = w.geom[..w.geom.len() - 1].iter().map(|&p| frame.local(p)).collect();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

fn parse_metres(v: &str) -> Option<f64> {
    v.trim().trim_end_matches('m').trim().replace(',', ".").parse().ok().filter(|h: &f64| *h > 0.0)
}

fn height(w: &Way, kind: &str) -> f64 {
    if let Some(h) = w.tag("height").and_then(parse_metres) {
        return h;
    }
    if let Some(levels) = w.tag("building:levels").and_then(parse_metres) {
        return levels * LEVEL_HEIGHT;
    }
    match kind {
        "grandstand" => 14.0,
        "garages" => 9.0,
        "yes" => 7.0,
        _ => 5.0,
    }
}

/// Buildings with a placeholder base; `base_z` is filled once the terrain exists.
pub fn from_osm(frame: &Frame, ways: &[Way]) -> Vec<Building> {
    ways.iter()
        .filter(|w| w.is_closed())
        .filter_map(|w| {
            let kind = w.tag("building")?;
            let footprint = footprint(frame, w);
            (signed_area(&footprint) > 4.0).then(|| Building {
                height: height(w, kind),
                kind: kind.to_string(),
                footprint,
                base_z: 0.0,
            })
        })
        .collect()
}
