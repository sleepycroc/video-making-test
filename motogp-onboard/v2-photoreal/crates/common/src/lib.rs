//! Shared contract between the v2 crates.
//!
//! World frame (every asset and telemetry file): local ENU in metres around
//! `GeoOrigin`. +x = east, +y = north, +z = up, z is elevation above sea level.
//! Angles are radians. Headings are measured counter-clockwise from +x (east).
//!
//! Bike frame (every mesh from `models`): metres, origin on the ground at the
//! rear tyre contact patch of an upright bike, +x forward, +y left, +z up.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("workspace root")
}

pub fn assets_dir() -> PathBuf {
    workspace_root().join("assets")
}

pub fn out_dir() -> PathBuf {
    workspace_root().join("out")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct GeoOrigin {
    pub lat: f64,
    pub lon: f64,
}

impl GeoOrigin {
    /// Equirectangular projection, accurate to centimetres over the ~10 km scene.
    pub fn to_local(&self, lat: f64, lon: f64) -> [f64; 2] {
        const R: f64 = 6_378_137.0;
        let x = (lon - self.lon).to_radians() * R * self.lat.to_radians().cos();
        let y = (lat - self.lat).to_radians() * R;
        [x, y]
    }
}

/// One sample of the circuit centreline, in race direction.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TrackPoint {
    /// Distance along the lap from the finish line (m).
    pub s: f64,
    /// Centreline position on the asphalt surface (world frame).
    pub pos: [f64; 3],
    /// Distance from centreline to the left / right asphalt edge (m, positive).
    pub half_left: f64,
    pub half_right: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CornerInfo {
    pub number: u32,
    pub name: String,
    pub s_start: f64,
    pub s_end: f64,
    /// +1 = right-hander, -1 = left-hander.
    pub direction: i32,
}

/// `side`: +1 = right of the centreline (in race direction), -1 = left.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KerbSpan {
    pub s_start: f64,
    pub s_end: f64,
    pub side: i32,
    pub width: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackAsset {
    pub origin: GeoOrigin,
    /// Closed loop, ~1 m spacing, index 0 is on the finish line; the last
    /// point connects back to the first.
    pub points: Vec<TrackPoint>,
    pub length: f64,
    pub corners: Vec<CornerInfo>,
    pub kerbs: Vec<KerbSpan>,
    /// Pit lane centreline (world frame), entry to exit.
    pub pit_lane: Vec<[f64; 3]>,
}

/// Height field stored as `terrain.json` (this struct without data) plus
/// `terrain.f32` (little-endian f32, row-major, row 0 = southmost = y0).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainMeta {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
}

pub struct Terrain {
    pub meta: TerrainMeta,
    pub heights: Vec<f32>,
}

impl Terrain {
    pub fn load(dir: &Path) -> std::io::Result<Terrain> {
        let meta: TerrainMeta = serde_json::from_slice(&std::fs::read(dir.join("terrain.json"))?)?;
        let bytes = std::fs::read(dir.join("terrain.f32"))?;
        let heights = bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Ok(Terrain { meta, heights })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::write(dir.join("terrain.json"), serde_json::to_vec_pretty(&self.meta)?)?;
        let mut bytes = Vec::with_capacity(self.heights.len() * 4);
        for h in &self.heights {
            bytes.extend_from_slice(&h.to_le_bytes());
        }
        std::fs::write(dir.join("terrain.f32"), bytes)
    }

    /// Bilinear height at a world (x, y); clamps at the border.
    pub fn height(&self, x: f64, y: f64) -> f64 {
        let m = &self.meta;
        let gx = ((x - m.x0) / m.cell).clamp(0.0, (m.nx - 1) as f64 - 1e-6);
        let gy = ((y - m.y0) / m.cell).clamp(0.0, (m.ny - 1) as f64 - 1e-6);
        let (ix, iy) = (gx as usize, gy as usize);
        let (fx, fy) = (gx - ix as f64, gy - iy as f64);
        let h = |i: usize, j: usize| self.heights[j * m.nx + i] as f64;
        let a = h(ix, iy) * (1.0 - fx) + h(ix + 1, iy) * fx;
        let b = h(ix, iy + 1) * (1.0 - fx) + h(ix + 1, iy + 1) * fx;
        a * (1.0 - fy) + b * fy
    }
}

/// Orthophoto mosaic: image file in `assets/`, covering the world rectangle
/// [x0, x1] x [y0, y1]. Image row 0 is the north edge (y1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrthoImage {
    pub file: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub metres_per_pixel: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    /// Counter-clockwise footprint (world x, y).
    pub footprint: Vec<[f64; 2]>,
    pub base_z: f64,
    pub height: f64,
    /// OSM building tag value, e.g. "grandstand", "yes", "garages".
    pub kind: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TreeInstance {
    pub pos: [f64; 3],
    pub height: f64,
    pub crown_radius: f64,
    /// 0 = broadleaf (oak/chestnut), 1 = cypress, 2 = umbrella pine.
    pub kind: u8,
    pub seed: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Barrier {
    pub points: Vec<[f64; 3]>,
    /// "air_fence", "tyre_wall", "armco", "concrete_wall", "debris_fence", "pit_wall".
    pub kind: String,
    pub height: f64,
}

/// Ground surface class painted along the circuit, used for near-field
/// materials on top of the orthophoto.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SurfacePatch {
    /// Closed polygon (world x, y).
    pub polygon: Vec<[f64; 2]>,
    /// "gravel", "runoff_asphalt", "grass", "paint_green".
    pub kind: String,
}

/// Index file `assets/scene.json` written by `geodata`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneIndex {
    pub origin: GeoOrigin,
    pub track_file: String,
    pub ortho: Vec<OrthoImage>,
    pub buildings: Vec<Building>,
    pub trees: Vec<TreeInstance>,
    pub barriers: Vec<Barrier>,
    pub surfaces: Vec<SurfacePatch>,
    /// Sun direction for the race (unit vector towards the sun, world frame).
    pub sun_dir: [f64; 3],
}

/// Kinematic state of one bike at one instant.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BikeState {
    pub t: f64,
    /// Lap distance along the centreline (m, may exceed the lap length after the line).
    pub s: f64,
    /// Rear contact patch on the road surface (world frame).
    pub pos: [f64; 3],
    /// Direction of travel, CCW from +x (rad).
    pub heading: f64,
    /// Roll; positive = leaning to the right (rad).
    pub lean: f64,
    /// Chassis pitch relative to the road surface; positive = nose up (rad).
    /// Fork dive, squat and wheelies.
    pub pitch: f64,
    /// Road gradient in the direction of travel; positive = uphill (rad).
    pub road_pitch: f64,
    pub speed: f64,
    pub gear: u8,
    pub rpm: f64,
    pub throttle: f64,
    pub brake: f64,
    /// Lateral offset from the centreline, positive = right of centre (m).
    pub offset: f64,
    /// Rider body hang-off, -1 (left) .. +1 (right).
    pub hang_off: f64,
    /// Rider tuck 0 (sitting up, braking) .. 1 (fully tucked).
    pub tuck: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Team {
    DucatiLenovo,
    Ktm,
    Aprilia,
    Yamaha,
    Honda,
    Vr46,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BikeTrack {
    pub rider: String,
    pub number: u32,
    pub team: Team,
    /// Same timebase as `Telemetry::sample_rate`.
    pub states: Vec<BikeState>,
}

/// `assets/telemetry.json`, written by `sim`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Telemetry {
    pub sample_rate: f64,
    pub lap_time: f64,
    /// Duration of the clip that should be rendered (s), from t = 0.
    pub clip_duration: f64,
    pub player: BikeTrack,
    pub rivals: Vec<BikeTrack>,
}

impl Telemetry {
    /// Linearly interpolated state at time `t` (seconds).
    pub fn sample(states: &[BikeState], rate: f64, t: f64) -> BikeState {
        let x = (t * rate).clamp(0.0, (states.len() - 1) as f64);
        let i = (x.floor() as usize).min(states.len() - 2);
        let f = x - i as f64;
        let (a, b) = (&states[i], &states[i + 1]);
        let l = |p: f64, q: f64| p + (q - p) * f;
        let mut dh = b.heading - a.heading;
        while dh > std::f64::consts::PI {
            dh -= 2.0 * std::f64::consts::PI;
        }
        while dh < -std::f64::consts::PI {
            dh += 2.0 * std::f64::consts::PI;
        }
        BikeState {
            t: l(a.t, b.t),
            s: l(a.s, b.s),
            pos: [l(a.pos[0], b.pos[0]), l(a.pos[1], b.pos[1]), l(a.pos[2], b.pos[2])],
            heading: a.heading + dh * f,
            lean: l(a.lean, b.lean),
            pitch: l(a.pitch, b.pitch),
            road_pitch: l(a.road_pitch, b.road_pitch),
            speed: l(a.speed, b.speed),
            gear: if f < 0.5 { a.gear } else { b.gear },
            rpm: l(a.rpm, b.rpm),
            throttle: l(a.throttle, b.throttle),
            brake: l(a.brake, b.brake),
            offset: l(a.offset, b.offset),
            hang_off: l(a.hang_off, b.hang_off),
            tuck: l(a.tuck, b.tuck),
        }
    }
}

/// Triangle mesh in the bike frame (or tree-local frame) with per-submesh materials.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub submeshes: Vec<SubMesh>,
}

#[derive(Clone, Debug)]
pub struct SubMesh {
    /// Range into `indices`.
    pub first_index: u32,
    pub index_count: u32,
    pub material: Material,
}

/// Physically based metallic-roughness material. Colours are linear RGB.
#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    /// Clear-coat layer strength 0..1 (painted fairings, carbon lacquer).
    pub clearcoat: f32,
    pub kind: MaterialKind,
    /// Optional texture set (RGBA8 sRGB albedo, RGBA8 linear normal+roughness).
    pub texture: Option<TextureSet>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MaterialKind {
    Opaque,
    /// Alpha-tested foliage / decals; discard below 0.5 alpha.
    Cutout,
    /// Transparent tinted glass/polycarbonate.
    Glass { tint: [f32; 3], opacity: f32 },
    /// The dashboard TFT; the renderer draws live telemetry onto it via UVs 0..1.
    DashScreen,
}

#[derive(Clone, Debug)]
pub struct TextureSet {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// sRGB RGBA8, row-major, row 0 = v 0.
    pub albedo: Vec<u8>,
    /// Linear RGBA8: rgb = tangent-space normal * 0.5 + 0.5, a = roughness.
    pub normal_rough: Vec<u8>,
}
