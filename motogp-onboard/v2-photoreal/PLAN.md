# v2-photoreal plan

Goal: a photoreal, first-person (fairing-cam) MotoGP onboard lap of Mugello, produced entirely by Rust code: 1920x1080, 60 fps, full flying lap, with engine audio.

## Pipeline

```
geodata  -> assets/track.json, terrain.{json,f32}, ortho_*.jpg, scene.json
sim      -> assets/telemetry.json            (reads track.json + terrain)
models   -> library: cockpit / bike / rider / tree meshes + procedural textures
audio    -> out/audio.wav                    (reads telemetry.json)
render   -> out/frames -> ffmpeg -> out/mugello_onboard_v2.mp4 (+ audio.wav)
```

The contract between crates is `crates/common/src/lib.rs` (frames, units, file formats). Only the lead edits it.

## Crates and owners

| Crate | Owner | Deliverable |
|---|---|---|
| common | lead | shared types + asset IO |
| geodata | worker (deep) | real-world data: OSM centreline/buildings/barriers, DEM terrain conditioned to the track, orthophoto mosaics, tree instances, kerbs, sun direction |
| sim | worker (ultrabrain) | lap simulation: racing line, speed profile, lean/pitch dynamics, gears/rpm, rivals |
| models | agy visual-engineering | procedural meshes and textures |
| audio | worker (deep) | V4 engine + wind + tyre + rivals audio synthesis |
| render | lead | wgpu deferred PBR renderer, atmosphere, shadows, AO, sub-frame motion blur, lens/post, encode |

## Realism targets (renderer)

- Physically based sky (Rayleigh + Mie single scattering) with the sun at race time (Mugello GP, early June, ~14:00 CEST), plus aerial perspective.
- Terrain from DEM with the orthophoto as albedo far away and procedural grass/gravel/asphalt detail up close.
- Track: asphalt with aggregate normal detail and a darker rubbered line, white edge lines, red/white kerbs, green-painted runoff, gravel traps, air fences.
- Buildings and grandstands extruded from OSM; trees instanced from canopy classification.
- Cascaded sun shadows, ambient occlusion, sky irradiance, specular sky reflections.
- Camera: rigid fairing mount, full lean roll, fork dive, vibration; 8 sub-frames per output frame (180 degree shutter) for real motion blur and AA; ACES tone mapping, bloom, lens distortion, chromatic aberration, vignette, sensor grain.
