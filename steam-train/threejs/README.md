# Three.js stack - real-time 3D, cinematic

The shared scene ([../shared/SCENE.md](../shared/SCENE.md)) rendered with three.js r187 (WebGL2), driven frame by frame in
headless Chromium and encoded with ffmpeg.

## Install

Requirements: Node 20+ (tested on Node 26), ffmpeg on PATH.

```sh
cd threejs
npm install
```

`playwright` is pinned to 1.63.0 because it uses Chromium build 1243, which is already in `~/Library/Caches/ms-playwright`.
On a machine without that build, run `npx playwright install chromium` once.

## Commands

| Command | Output | Time (M3 Max, ANGLE Metal) |
|---|---|---|
| `npm run render` | `out/threejs.mp4`: final 1920x1080, 240 frames, 24 fps, H.264 yuv420p, CRF 17 | not measured; roughly 1-2 min (dominated by 1080p PNG transfer) |
| `npm run preview` | `out/preview.mp4` (480x270, 240 frames) + `out/stills/t00 t02 t05 t08 t10.png` (1920x1080, frames 0/48/120/192/239) | about 4 s total |
| `npm run stills` | only the five stills (fast look iteration) | about 3 s |

## How it works

- `render.mjs` serves this folder (and `../shared` as `/shared/`) on an ephemeral `127.0.0.1` port and launches headless
  Chromium with `--use-angle=metal`. For each frame it calls `window.renderFrame(f)`, which sets the whole scene state for
  frame `f` from `shared/timeline.json` and renders. It then takes the canvas PNG and pipes it into ffmpeg. The browser and server shut down
  in a `finally`. Nothing reads the wall clock or `requestAnimationFrame`, and every random-looking value comes from a fixed hash,
  so the same frame always gives the same image (re-rendered stills are byte-identical).
- Camera: `PerspectiveCamera(fov 38)`. Position and look-at come straight from the per-frame table.
- `src/locomotive.js`: the locomotive built from primitives per `scene.json` (boiler, smokebox door, flared chimney, brass dome,
  cab with glowing windows, red footplate, cowcatcher wedge, headlamp). The 3+3 spoked drive wheels turn by `wheel_angle_rad`,
  with quartered coupling rods.
- `src/forest.js`: instanced pines (6 cone tiers) and broadleaf trees (lumpy blobs) from the exact tree lists,
  plus the two foreground framing trunks and the ferns. Tints come from each entry's `tint`.
- `src/environment.js`: gradient sky dome with sun glow, undulating ground with moss variation, a dirt path with soft edges,
  rails, and instanced sleepers. The golden directional sun uses `direction_to_sun` with 4096 px shadows, plus hemisphere and fill lights.
- `src/fog.js`: replaces three's fog chunks with exponential height fog (density 0.035/m, falloff 6 m). Its brightness follows a
  forward-scattering phase toward the sun, so the shade stays deep and the haze glows where it is back-lit.
- `src/smoke.js`: the 87 deterministic puffs from the spec formula (positions, radii, opacity, lifetime) as camera-facing
  soft fbm billboards, lit with a fake sphere normal and back-light transmission (warm glowing edges), and fogged.
- `src/shafts.js`: volumetric-looking light shafts, which are additive quads laid along the sun direction and billboarded around their axis.
- `src/post.js`: `EffectComposer` running RenderPass, a screen-space god-ray pass (radial march toward the off-screen
  sun over a sky/silhouette mask), UnrealBloom, OutputPass (ACES filmic + sRGB), and a grade pass (warm split-tone, contrast,
  vignette 0.35, light grain, fade in 0-0.6 s and fade out 9.5-10 s).

## Notes

- Following the grade spec, frame 0 (`t00.png`) is fully black and frame 239 (`t10.png`) is about 8% faded in.
- The pines are stylized low-poly cones rather than detailed needles, which suits real-time rendering.
