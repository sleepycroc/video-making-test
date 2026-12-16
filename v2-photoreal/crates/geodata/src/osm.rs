//! OpenStreetMap ways (Overpass `out geom` JSON).

use crate::error::{GeoError, Result};
use crate::fetch::{self, Body, Request};
use crate::geo::LatLon;
use serde::Deserialize;
use std::collections::HashMap;

/// Tried in order; the public overpass-api.de instance is often at capacity.
const OVERPASS: [&str; 4] = [
    "https://maps.mail.ru/osm/tools/overpass/api/interpreter",
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
];

#[derive(Deserialize)]
struct File {
    elements: Vec<Element>,
}

#[derive(Deserialize)]
struct Element {
    #[serde(rename = "type")]
    kind: String,
    id: u64,
    #[serde(default)]
    geometry: Vec<LatLon>,
    #[serde(default)]
    tags: HashMap<String, String>,
}

pub struct Way {
    pub id: u64,
    pub tags: HashMap<String, String>,
    pub geom: Vec<LatLon>,
}

impl Way {
    pub fn tag(&self, k: &str) -> Option<&str> {
        self.tags.get(k).map(String::as_str)
    }

    pub fn is_closed(&self) -> bool {
        self.geom.len() >= 4 && {
            let (a, b) = (self.geom[0], self.geom[self.geom.len() - 1]);
            a.lat == b.lat && a.lon == b.lon
        }
    }
}

fn parse(bytes: &[u8]) -> Result<Vec<Way>> {
    let file: File = serde_json::from_slice(bytes)?;
    Ok(file
        .elements
        .into_iter()
        .filter(|e| e.kind == "way" && e.geometry.len() >= 2)
        .map(|e| Way { id: e.id, tags: e.tags, geom: e.geometry })
        .collect())
}

/// The pre-fetched circuit extract (raceways, barriers, buildings).
pub fn load_circuit() -> Result<Vec<Way>> {
    parse(&std::fs::read(common::workspace_root().join("cache/osm_mugello.json"))?)
}

/// Buildings and woodland over the whole terrain extent (south, west, north, east).
pub fn load_wide(south: f64, west: f64, north: f64, east: f64) -> Result<Vec<Way>> {
    let bb = format!("{south:.5},{west:.5},{north:.5},{east:.5}");
    let query = format!(
        "[out:json][timeout:240];(way[building]({bb});way[natural=wood]({bb});way[landuse=forest]({bb});way[natural=tree_row]({bb}););out geom;"
    );
    let path = common::workspace_root().join(format!("cache/osm_wide_{bb}.json"));
    let mut failures = Vec::new();
    for url in OVERPASS {
        match fetch::cached(Request::PostForm { url, data: &query }, Body::Json, &path) {
            Ok(bytes) => return parse(&bytes),
            Err(e) => failures.push(e.to_string()),
        }
    }
    Err(GeoError::Data(format!("every Overpass mirror failed: {}", failures.join(" | "))))
}
