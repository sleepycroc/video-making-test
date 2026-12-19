//! Assembles the main circuit loop from the chain of oneway raceway ways.

use crate::error::{GeoError, Result};
use crate::geo::LatLon;
use crate::osm::Way;
use std::collections::HashMap;

const PIT_LANE_WAY: u64 = 197788411;
const EXCLUDED_NAMES: [&str; 3] = ["Pit Lane", "Bypass", "Mugellino"];

pub struct LoopWay {
    pub reference: Option<u32>,
    pub name: Option<String>,
    pub first: LatLon,
    pub last: LatLon,
}

pub struct Circuit {
    /// Loop nodes in race direction, first node not repeated at the end.
    pub nodes: Vec<LatLon>,
    pub ways: Vec<LoopWay>,
    pub pit_lane: Vec<LatLon>,
}

type NodeKey = (i64, i64);

fn key(p: LatLon) -> NodeKey {
    ((p.lat * 1e7).round() as i64, (p.lon * 1e7).round() as i64)
}

fn is_candidate(w: &Way) -> bool {
    w.tag("highway") == Some("raceway")
        && w.tag("oneway") == Some("yes")
        && w.tag("surface") == Some("asphalt")
        && !w.tag("name").is_some_and(|n| EXCLUDED_NAMES.contains(&n))
}

pub fn build(ways: &[Way]) -> Result<Circuit> {
    let cands: Vec<&Way> = ways.iter().filter(|w| is_candidate(w)).collect();
    let mut by_start: HashMap<NodeKey, Vec<usize>> = HashMap::new();
    for (i, w) in cands.iter().enumerate() {
        by_start.entry(key(w.geom[0])).or_default().push(i);
    }
    let start = cands
        .iter()
        .position(|w| w.tag("ref") == Some("1"))
        .ok_or_else(|| GeoError::Data("no raceway with ref=1".into()))?;
    let mut order = vec![start];
    loop {
        let cur = cands[*order.last().expect("non-empty")];
        let next = by_start.get(&key(cur.geom[cur.geom.len() - 1])).map(Vec::as_slice).unwrap_or(&[]);
        if next.contains(&start) {
            break;
        }
        let fresh: Vec<usize> = next.iter().copied().filter(|i| !order.contains(i)).collect();
        match fresh.as_slice() {
            [n] => order.push(*n),
            [] => return Err(GeoError::Data(format!("circuit chain breaks after way {}", cur.id))),
            _ => {
                let ids: Vec<u64> = fresh.iter().map(|&i| cands[i].id).collect();
                return Err(GeoError::Data(format!("ambiguous fork after way {}: {ids:?}", cur.id)));
            }
        }
    }
    let mut nodes = Vec::new();
    let mut loop_ways = Vec::new();
    for &i in &order {
        let w = cands[i];
        nodes.extend_from_slice(&w.geom[..w.geom.len() - 1]);
        loop_ways.push(LoopWay {
            reference: w.tag("ref").and_then(|r| r.parse().ok()),
            name: w.tag("short_name").or(w.tag("name")).map(str::to_string),
            first: w.geom[0],
            last: w.geom[w.geom.len() - 1],
        });
    }
    let pit_lane = ways
        .iter()
        .find(|w| w.id == PIT_LANE_WAY)
        .ok_or_else(|| GeoError::Data(format!("pit lane way {PIT_LANE_WAY} missing")))?
        .geom
        .clone();
    Ok(Circuit { nodes, ways: loop_ways, pit_lane })
}
