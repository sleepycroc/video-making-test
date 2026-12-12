# blender/ - steam train on a forest path (bpy, path-traced)

Builds the shared scene from `shared/scene.json` + `shared/timeline.json` with Blender 5.3 and renders it.
Run from the repo root (`/Users/hefxpzwk/sleepycroc/name4`).

## Commands

```bash
export TMPDIR=<scratch dir>/blender   # optional; keeps Blender temp files out of the default tmp

# Preview: EEVEE, 480x270 preview.mp4 (240 frames, 24 fps, H.264 yuv420p) + five 1920x1080 stills
/Applications/Blender.app/Contents/MacOS/Blender -b -P blender/scene.py -- --preview

# Final: Cycles (Metal GPU + OIDN), 1920x1080 blender/out/blender.mp4
/Applications/Blender.app/Contents/MacOS/Blender -b -P blender/scene.py
```

Outputs (all in `blender/out/`):

| File | Made by |
|---|---|
| `scene.blend` | every run (saved with the final Cycles settings; open it to inspect or render from the GUI) |
| `preview.mp4`, `frames_preview/f_0000..0239.png` | `--preview` |
| `stills/t00 t02 t05 t08 t10.png` | `--preview` (frames 0, 48, 120, 192, 239) |
| `blender.mp4`, `frames_final/f_0000..0239.png` | final |

Extra flags for look development: `--engine eevee|cycles`, `--samples N`, `--stills-only`,
`--frame N` (one 1920x1080 frame to `out/test_NNN.png`).

## Timing (Apple M3 Max, 30-core GPU)

| Pass | Measured |
|---|---|
| Scene build (all geometry + 240-frame bake) | ~1 s |
| First EEVEE render after a cold start (shader compile) | ~2 min, once per machine/driver cache |
| `--preview` total (warm shader cache) | ~164 s: 240 preview frames ~144 s (~0.6 s/frame) + 5 stills ~19 s |
| Cycles 1920x1080 frame, 160 samples + OIDN | ~39 s |
| **Final render estimate** | **240 x ~39 s = ~2.6 h** (plus ~10 s ffmpeg encode) |

For a quicker final at slightly more noise: `-- --samples 96` measured ~30 s/frame (~2 h).

## Engine settings

- **Preview: EEVEE** (`BLENDER_EEVEE`, 5.x "Next"): 64 TAA samples, ray tracing on, volumetrics
  tile 2 / 96 samples / 0.5-130 m range, volumetric shadows (32 samples) for the light shafts.
- **Final: Cycles** on Metal GPU: 160 samples, adaptive threshold 0.03, OpenImageDenoise on GPU,
  bounces 6 total (diffuse 2, glossy 2, transmission 2, volume 1), caustics off, persistent data on.
- **Colour**: AgX view, look `AgX - High Contrast`, white balance 7200 K (warm), +0.6 EV base exposure;
  Cycles gets +0.7 EV more in the compositor so both engines land at the same brightness.
- **Compositor** (5.x node-group compositor): per-engine exposure -> Bloom glare -> vignette
  (blurred ellipse mask, strength `grade.vignette` = 0.35).
- **Fade**: `view_settings.exposure` is keyed per frame from `grade.fade_in_s` / `fade_out_s`. Exposure =
  log2(f): measured on the preview frames, this gives on-screen brightness ~f through AgX (f = 0 -> -10 EV, black).

## Approach

- Coordinates: spec Y-up -> Blender Z-up via `(x, y, z) -> (x, -z, y)` (`lib/kit.py: to_b`).
- **Camera**: vertical sensor fit, 24 mm sensor height, lens = 12 / tan(19 deg) = 34.85 mm (38 deg vertical FOV).
  Location and a `CameraTarget` empty are keyed on **every frame** from `timeline.json`
  with LINEAR interpolation; a Track To constraint (-Z forward, Y up) aims the camera, so no roll.
  DOF focuses on the target empty at f/4 (light).
- **Locomotive**: parts built from `locomotive.parts` under a `Locomotive` empty whose x is keyed per frame to
  `loco_front_x`; each of the six drive wheels has `wheel_angle_rad` keyed per frame (rotation about the axle).
- **Smoke**: one ico-sphere per puff `k = 0..86`, keyed per frame with the exact spec formulas
  (position, radius = scale, opacity = object alpha). Puffs outside `0 <= age < 6` are hidden.
  The material is a Principled Volume: spherical smoothstep falloff warped by object-space noise, density =
  opacity x 2.5, forward-scattering anisotropy 0.65, plus a faint warm emission standing in for the
  multiple scattering of a back-lit plume. No simulation, no randomness: every frame is deterministic.
- **Light and air**: a sun lamp along `sun.direction_to_sun`, a sky gradient world (`sky.top` -> `sky.horizon`
  with a `sun_glow` halo), and a mist box with a Principled Volume of density
  `fog.density_per_m * exp(-z / fog.height_falloff_m)`, anisotropy 0.7. Tree shadows in this
  volume produce the god rays.
- **Set**: ground and path with noise-mixed palette colours, rails and an Array-modifier sleeper row from
  `rails`, all 170 background trees and both foreground framing pines from `trees` (shared low-poly pine /
  broadleaf meshes, scaled by height and canopy radius, per-object tint), and the 140 ferns.

Code layout: `scene.py` (entry, args, render flow), `lib/kit.py` (spec, conversion, meshes, materials,
keyframe baking), `lib/look.py` (world, sun, mist, camera, grade, engines), `lib/set_dressing.py`
(ground, rails, trees, ferns), `lib/train.py` (locomotive, wheels, smoke).

## Notes / deviations

- `t00.png` is black and `t10.png` is very dark: the spec fades in from 0 at t = 0 and out to 0.083 at frame 239.
- The spec's smoke formula puts no puff on screen before frame 51 (t = 2.125 s; earlier puffs are still left of
  the frame), so the story line "smoke already drifts in from the left edge" at 0-2 s does not show. This build follows
  the formula exactly.
- Preview and stills use EEVEE; the final uses Cycles. Framing and timing are identical; Cycles has softer, more
  physical shafts and darker shadowed areas.
