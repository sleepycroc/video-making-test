# steam-train

One 10-second scene, a small steam train crossing a misty forest at golden hour, made four times with four free code tools. All four read the same scene spec, so the camera, timing and layout match and only the look changes. No AI image or video models; every frame is drawn by code.

![Python, Motion Canvas, Three.js and Blender side by side](docs/preview.jpg)

| Tool | How | Render time |
|---|---|---|
| Python (Pillow + NumPy) | Paints each frame as layered watercolor with NumPy arrays and Pillow | ~1 min |
| Motion Canvas | TypeScript 2D scene, rendered frame by frame in headless Chromium | ~1 min |
| Three.js | WebGL 3D scene, captured frame by frame in headless Chromium | ~30 s |
| Blender | Python (bpy) script builds the 3D scene, path-traced with Cycles | ~2 h 45 min |

1920x1080, 24 fps, 240 frames each, rendered on an Apple M3 Max and encoded with ffmpeg.

## Structure

```
shared/          scene spec: layout, camera and train per frame, smoke, colors
python/          Pillow + NumPy renderer
motion-canvas/   Motion Canvas project and render script
threejs/         Three.js scene and render script
blender/         Blender scene script
compare/         stacks the four videos into a labeled 2x2 video
```

Each folder's README has its render command; run them from this `steam-train/` folder.
