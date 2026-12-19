# Steam train on a forest path - Motion Canvas

The flat vector cartoon version of the shared scene ([../shared/SCENE.md](../shared/SCENE.md)):
1920x1080, 24 fps, 240 frames, written in TypeScript with [Motion Canvas](https://motioncanvas.io/) 3.17.

## Requirements

- Node 24 or newer and npm. The render script is TypeScript run directly by Node's type stripping.
  Developed and tested on Node 26.13.1 only.
- `ffmpeg` on the PATH (developed with 8.1.2).
- Chromium for Playwright 1.63.0 (browser revision 1243). If it is not in the Playwright cache yet:
  `npx playwright install chromium`.

## Commands

Run them inside `motion-canvas/`.

```sh
npm install

# Final: out/motion-canvas.mp4 (1920x1080, 240 frames, 24 fps, H.264 yuv420p)
npm run render

# Preview: out/preview.mp4 (480x270, 240 frames, 24 fps, H.264 yuv420p)
# plus out/stills/t00.png t02.png t05.png t08.png t10.png
# (1920x1080 stills of frames 0, 48, 120, 192, 239)
npm run preview
```

Extras:

```sh
node scripts/render.mts stills 15 120   # any frames at full size -> out/debug/f015.png, f120.png
npm run typecheck                       # tsc over the scene code and the render scripts
npm start                               # the interactive Motion Canvas editor
```

## Rough timing (Apple M3 Max)

| Command | Time | Basis |
|---|---|---|
| `npm run preview` | about 30 s | measured: 240 quarter-size frames in 12.5 s, five full-size stills at about 3 s each, encode under 1 s |
| `npm run render` | about 1 to 2 min | estimate: the first 72 full-size frames took about 13 s; the full render and its encode were never run to the end |

## How it renders without clicking

Motion Canvas has no command-line renderer; it normally renders when you press RENDER in its editor.
`scripts/render.mts` does the same work with no interaction:

1. It starts the Vite dev server in-process with the Motion Canvas plugin, bound to 127.0.0.1
   (port 9000, or the next free port).
2. Headless Chromium (Playwright) opens `headless.html`, which loads `src/headless.ts`.
3. That page builds the project and calls Motion Canvas's own `Renderer.render(settings)`, the
   same call the editor's RENDER button makes, with the built-in image-sequence exporter. Frames
   arrive in `out/frames/<job>/000000.png ...` through the plugin's export channel.
4. The script checks that every expected frame exists, closes Chromium and Vite, encodes with
   ffmpeg (libx264, yuv420p, BT.709 tagged), and deletes `out/frames`.

Ctrl-C or SIGTERM is handled as an abort: the script is written to close the browser and the
server, stop ffmpeg and exit with code 130 (this path has not been exercised yet). A run that is
killed outright can leave `out/frames` behind; the next run deletes it before it starts.

The render writes only inside this folder. The headless page uses in-memory meta files, so it
never touches `~/.motion-canvas/settings.json`. The interactive editor (`npm start`) does create
that file; that is Motion Canvas's normal behaviour.

## How the scene is built

- **Spec.** `src/spec.ts` parses `../shared/scene.json` and `../shared/timeline.json` once.
- **Timing.** The scene's generator yields exactly once per frame and sets a frame signal. Every
  node property is a function of that frame's timeline row (camera, locomotive position, wheel
  angle), so frame N always draws row N.
- **Camera.** Motion Canvas is 2D, so `src/world/camera.ts` is the spec's pinhole camera
  (vertical FOV 38 degrees, look-at from `cam_pos` to `cam_target`, up = +Y). Flat geometry is
  clipped against the near plane and projected vertex by vertex: path, sleepers, rails,
  locomotive faces, cast shadows, light pools, mist. Upright things are cards placed and scaled
  by their depth: trees, ferns, smoke puffs, the lamp halo.
- **Layers, back to front.** Sky and sun glow; ground; path, ballast and sleepers; cast shadows;
  light pools; then everything that stands in the world sorted by its z (trees, mist curtains,
  ferns, rails, locomotive, smoke, light shafts); finally the grade (bloom, vignette, fade).
- **Locomotive.** Parts, sizes and colours come from `scene.json`. Each face is drawn only when
  it faces the camera, so the smokebox door shows while the camera is ahead of the engine and the
  cab's rear wall once it is behind. Wheels turn by `wheel_angle_rad`; coupling rods ride on the
  crank pins.
- **Smoke.** The spec's 87 puffs with the same emit times, positions, radii and opacity. Each
  puff is a lobed cartoon cloud; its outline and shaded underside fade with age so old puffs
  merge into one soft plume.
- **Light.** Shafts are beams in world space along the spec's sun direction, cut at z planes so
  nearer trees stand in front of them. Cast shadows are sheared along the same direction.
- **Style.** `src/style/tokens.ts` holds the palette (spec colours plus this stack's own ink,
  foliage and bark colours), outline widths in metres, and the haze curve.

## Notes on the spec

- Frame 0 is black and frame 239 is at about 8% brightness. That is the spec's fade (0 to 0.6 s
  in, 9.5 to 10 s out), so the stills `t00` and `t10` are dark by design.
- The story table says smoke drifts in before the locomotive. With the spec's smoke formulas the
  first puff enters the frame at frame 51 (2.13 s), just behind the chimney. The formulas win.
- Of the two foreground framing trees, `fg0` never enters the frame with the spec camera. `fg1`
  starts at the right edge and wipes across the locomotive until about 3.6 s.
- Haze uses the spec's fog density, with the first 9 m in front of the lens kept clear so the
  locomotive keeps its blacks. That is a style choice of this stack.
