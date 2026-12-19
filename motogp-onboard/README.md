# motogp-onboard

A Rust project that renders one lap of Mugello (Autodromo Internazionale del Mugello) from a MotoGP rider's first-person onboard view. The video and the sound are generated entirely by code.

## Versions

| Folder | What | Output |
|---|---|---|
| `v1-pseudo3d/` | CPU pseudo-3D (scanline) renderer with no external crates. Approximate track layout, speed/lean physics, cockpit, dash and HUD, 3 rivals, synthesized engine sound. | `v1-pseudo3d/output/mugello_onboard_v1.mp4` (1280x720, 30 fps, 1:51) |
| `v2-photoreal/` | GPU (wgpu/Metal) PBR renderer driven by real terrain and track data, lap simulation, synthesized V4 engine sound | [Release motogp-onboard-v2.0.0 `mugello_onboard_v2.mp4`](https://github.com/sleepycroc/video-making-test/releases/tag/motogp-onboard-v2.0.0) (1920x1080, 60 fps, 1:50, lap time 1:46.820; a release asset because it is 122 MB) |

## v2 pipeline

```
geodata  real data -> assets/   OSM centreline, buildings and barriers, DEM terrain (cross-checked against EU-DEM),
         Esri orthophotos, detected kerbs, gravel and trees, sun position on race day
sim      assets/track.json -> assets/telemetry.json   racing line, speed profile, lean and pitch (dive, wheelies),
         gears and rpm, 4 rivals with overtakes
audio    telemetry -> out/audio.wav   Ducati Twin Pulse V4 firing, exhaust resonance, quickshifter, blips, wind,
         rival doppler
models   procedural meshes and textures: cockpit (windscreen, TFT, triple clamp), bike, rider (hang-off, tuck),
         trees, PBR textures
render   wgpu PBR: physically based atmospheric sky, cascaded shadows, orthophoto + detail terrain,
         sub-frame motion blur, lens distortion, chromatic aberration, bloom, ACES,
         broadcast graphics (timing tower, lap time, onboard box) -> ffmpeg
```

The contract between crates (coordinate frames, units, file formats) lives in `v2-photoreal/crates/common/src/lib.rs`.

## Running

Requirements: Rust (cargo), `ffmpeg` (libx264, aac), macOS (Metal; other platforms need a different backend in `gpu.rs`), and a network connection (the first geodata run downloads tiles, later runs reuse `cache/`).

```sh
cd v2-photoreal
cargo run --release -p geodata   # real data -> assets/
cargo run --release -p sim       # lap telemetry
cargo run --release -p audio     # engine and wind sound -> out/audio.wav
cargo run --release -p render    # full lap -> out/mugello_onboard_v2.mp4
cargo run --release -p render -- --still 3,25,70   # stills at given times -> out/stills/
```

Data sources: OpenStreetMap (ODbL), Mapzen Terrarium / EU-DEM elevation, Esri World Imagery orthophotos (personal, non-commercial use).

![v2 contact sheet](v2-photoreal/output/contact_sheet_v2.jpg)

### Running v1

```sh
cd v1-pseudo3d
cargo run --release -- mugello_onboard.mp4
```

![v1 contact sheet](v1-pseudo3d/output/frames/contact_sheet.jpg)
