# Scene: steam train on a forest path (shared spec)

Every stack (python/, motion-canvas/, threejs/, blender/) renders THIS scene. Numbers live in `scene.json` and the per-frame
`timeline.json`; this file is the story and the rules.

## Format
1920x1080, 16:9, 24 fps, 10.0 s = 240 frames (frame f is at t = f/24). Preview: 480x270, same 240 frames.

## Story beats (cinematic, golden morning)
| t (s) | What the viewer sees |
|---|---|
| 0.0-2.0 | Fade in (0-0.6 s). Establishing shot: tall pines in warm mist, low sun behind the trees throwing light shafts toward the camera, dirt path with narrow-gauge rails running left to right. The train is still off-screen; by the smoke formula its first puffs reach the frame at about 2.1 s, so 0-2 s is forest, light and mist only. |
| 2.0-5.0 | The small black-and-red steam locomotive enters from the LEFT edge (front at screen x ~160 px at 2 s) and the camera pans right to follow. |
| 5.0-8.0 | Locomotive center-right (front ~1090 px at 5 s, ~1790 px at 8 s), wheels turning, smoke billowing up and back, back-lit by the sun. |
| 8.0-10.0 | Camera slows; the locomotive leaves frame on the RIGHT (gone by ~9.95 s). Smoke lingers in the light shafts. Fade out 9.5-10.0 s. |

## Rules for every stack
1. World: meters, Y up, right-handed (Three.js convention). Blender converts: x_b = x, y_b = -z, z_b = y.
2. Camera: vertical FOV 38 deg, look-at from `cam_pos` to `cam_target` per frame from `timeline.json`, up = +Y. 2D stacks project with the same pinhole math.
3. Locomotive: front at `loco_front_x` (= -26 + 4.6 t), on the rails at z = 0; parts and colors in `scene.json` -> `locomotive.parts`. Wheels rotate by `wheel_angle_rad`.
4. Smoke: deterministic puffs from `scene.json` -> `smoke` (same emit times, positions, radii, opacity). No random numbers that change per run.
5. Trees, foreground framing trunks and ferns: use the exact lists in `scene.json` -> `trees`.
6. Light, sky, fog, palette: `sun`, `sky`, `fog`, `ground`, `grade`. Each stack may render in its own native style (painterly, flat cartoon, real-time 3D, path-traced), but composition and timing must match.
7. Deterministic: the same frame index always produces the same image.
8. Output: `<stack>/out/<stack>.mp4` (final, H.264, yuv420p) and `<stack>/out/preview.mp4` + `<stack>/out/stills/t00.png t02.png t05.png t08.png t10.png` (1920x1080 stills at frames 0, 48, 120, 192, 239).
