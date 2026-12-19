# Python stack: Pillow + NumPy, painterly

The shared steam-train scene painted as a gouache-and-watercolour film. Camera, timing, object
positions and palette come from `shared/scene.json` and `shared/timeline.json`; only the look is
this stack's own.

## Render

Run both commands from the repository root. ffmpeg must be on `PATH`.

Final film (1920x1080, 240 frames, 24 fps, H.264 yuv420p) to `python/out/python.mp4`:

    python/.venv/bin/python python/render.py

Preview (480x270, same 240 frames) to `python/out/preview.mp4`, plus five 1920x1080 stills
`python/out/stills/t00.png t02.png t05.png t08.png t10.png` at frames 0, 48, 120, 192, 239:

    python/.venv/bin/python python/render.py --preview

`--workers N` sets the number of render processes (default: CPU count minus two). A film is
written as `<name>.partial.mp4` and renamed when ffmpeg finishes cleanly, so an interrupted run
never leaves a truncated file under the final name.

## Render time

Not measured end to end. In single-frame tests on an Apple M3 Max, one 1920x1080 frame took about
1.6 s on one core and one 480x270 frame about 0.2 s. With 12 render processes that suggests roughly
one minute for the final film and under half a minute for the preview with its stills.

## Approach

- Every frame is laid back to front on a float canvas: sky wash, ground, eight depth bands of trees,
  ferns, locomotive, smoke, the close framing trunk, then the grade (bloom, warm curve, vignette,
  paper tooth, fades).
- The ground is shaded per pixel in world space, so its brushwork stays put under the camera pan.
- Trees and ferns are painted once as small leaf-shaped dabs in their own metre space, seeded by
  tree id, and stamped through the shared pinhole camera each frame. Pillow draws them supersampled;
  NumPy lays them down as premultiplied washes with darker, pooled edges.
- Between tree bands sits a mist sheet: a NumPy alpha field on a world-anchored vertical plane that
  drifts slowly, on top of height-dependent fog computed from the spec's density and falloff.
- Sunbeams are world-space cylinders along the spec's sun direction. They give the light shafts
  their parallax, light the ground where they land, and brighten the locomotive and any smoke puff
  that passes through them.
- The locomotive is the spec's parts as flat-shaded solids in a fixed draw order; the smoke is the
  spec's puffs at their exact positions, radii and opacity, each drawn as a lumpy sprite lit from
  the sun side.
- Deterministic: all randomness comes from generators keyed by fixed integers (`painterly/noise.py`).

## Status

Single frames were rendered and inspected during development (frames 0, 48, 120, 192 and 239).
Rendering was then handed over, so the code changed after the last test frame without being run
again: the last round of look changes (smoke shading, path and shade colours, locomotive rim light
and dappling, shaft strength) and mechanical lint and type clean-ups. `render.py` itself (the
process pool and the ffmpeg pipe) has never been executed. Every module compiles and imports, and
the code passes `ruff` and `basedpyright` with no errors (settings in `pyproject.toml`).

## Deviations from the shared spec

- The stills are written without the fade, so `t00.png` and `t10.png` show the picture. Frames 0 and
  239 of the film are faded as the spec says (frame 0 is black).
- The locomotive takes half the fog its depth would give, so it keeps its darks.
- Details the spec leaves open are filled in: spokes, counterweights and a coupling rod on the drive
  wheels, cab windows, a roof overhang, a lamp housing; wheel centres sit one radius above the ground.
- By the spec's formulas no smoke puff reaches the frame before about 1.9 s, although its story table
  says smoke drifts in during 0-2 s. The formulas were followed.
- Foliage, bark and fern pigments are this stack's additions; the spec defines none.
