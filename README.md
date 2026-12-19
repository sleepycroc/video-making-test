# video-making-test

Videos made with code. Each project lives in its own folder with its own README and render commands.

| Project | What | Made with |
|---|---|---|
| [`steam-train/`](steam-train/) | One 10-second scene, a small steam train crossing a misty forest at golden hour, made four times with four free code tools | Python (Pillow + NumPy), Motion Canvas, Three.js, Blender |
| [`motogp-onboard/`](motogp-onboard/) | A first-person MotoGP onboard lap of Mugello: v1 pseudo-3D in 25 minutes, v2 with real track data, a GPU renderer, lap physics and synthesized engine sound | Rust (wgpu) |

![steam-train: Python, Motion Canvas, Three.js and Blender side by side](steam-train/docs/preview.jpg)

![motogp-onboard v2 contact sheet](motogp-onboard/v2-photoreal/output/contact_sheet_v2.jpg)

The final MotoGP video (1920x1080, 60 fps, 122 MB) is attached to the [motogp-onboard-v2.0.0 release](https://github.com/sleepycroc/video-making-test/releases/tag/motogp-onboard-v2.0.0).
