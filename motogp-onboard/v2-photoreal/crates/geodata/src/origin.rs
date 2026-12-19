//! Start/finish line: OSM has no finish-line feature at Mugello, so the line is the point
//! on the main straight closest to the centroid of the pit-garage buildings.

use crate::centerline::{arc_lengths, dist, point_at, project};
use crate::circuit::Circuit;
use crate::error::{GeoError, Result};
use crate::geo::{Frame, LatLon};
use crate::osm::Way;
use crate::poly;

/// A pit garage sits within this distance of the pit-lane centreline, on its far side from the track.
const GARAGE_MAX_PIT_DIST: f64 = 45.0;
const GARAGE_MIN_AREA: f64 = 100.0;

pub struct FinishLine {
    pub point: LatLon,
    pub garages: usize,
    /// Distance between the garage centroid and the chosen line point (m).
    pub offset: f64,
}

pub fn locate(circuit: &Circuit, ways: &[Way]) -> Result<FinishLine> {
    let frame = Frame::at(circuit.nodes[0]);
    let track: Vec<[f64; 2]> = circuit.nodes.iter().map(|&p| frame.local(p)).collect();
    let mut track_open = track.clone();
    track_open.push(track[0]);
    let pit: Vec<[f64; 2]> = circuit.pit_lane.iter().map(|&p| frame.local(p)).collect();
    let (mut sum, mut area_sum, mut garages) = ([0.0, 0.0], 0.0, 0);
    for w in ways.iter().filter(|w| w.tag("building").is_some() && w.is_closed()) {
        let ring: Vec<[f64; 2]> = w.geom[..w.geom.len() - 1].iter().map(|&p| frame.local(p)).collect();
        let (c, a) = (poly::centroid(&ring), poly::signed_area(&ring).abs());
        let d_pit = poly::polyline_dist(&pit, c);
        if a >= GARAGE_MIN_AREA && d_pit <= GARAGE_MAX_PIT_DIST && poly::polyline_dist(&track_open, c) > d_pit {
            sum = [sum[0] + c[0] * a, sum[1] + c[1] * a];
            area_sum += a;
            garages += 1;
        }
    }
    if garages == 0 {
        return Err(GeoError::Data("no pit-garage buildings next to the pit lane".into()));
    }
    let c = [sum[0] / area_sum, sum[1] / area_sum];
    let s = project(&track, c);
    let (arc, len) = arc_lengths(&track);
    let p = point_at(&track, &arc, len, s);
    let offset = dist(p, c);
    Ok(FinishLine { point: frame.latlon(p[0], p[1]), garages, offset })
}
