"""Steam train on a forest path, built from shared/scene.json + shared/timeline.json.

  Blender -b -P blender/scene.py -- --preview   # EEVEE 480x270 preview.mp4 + 1920x1080 stills
  Blender -b -P blender/scene.py                # Cycles 1920x1080 blender.mp4
"""
import argparse
import shutil
import subprocess
import sys
import time
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))

from kit import load_spec  # noqa: E402
from look import (build_camera, build_grade, build_mist, build_world,  # noqa: E402
                  configure_cycles, configure_eevee, configure_output)
from set_dressing import build_ferns, build_ground, build_rails, build_trees  # noqa: E402
from train import build_locomotive, build_smoke  # noqa: E402

OUT = HERE / "out"
STILLS = {"t00": 0, "t02": 48, "t05": 120, "t08": 192, "t10": 239}
SMOKE_DENSITY = 2.5


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(prog="scene.py")
    ap.add_argument("--preview", action="store_true", help="480x270 EEVEE preview.mp4 + 1920x1080 stills")
    ap.add_argument("--engine", choices=["eevee", "cycles"], help="override the mode's engine")
    ap.add_argument("--samples", type=int, help="override render samples")
    ap.add_argument("--stills-only", action="store_true", help="render only the five stills")
    ap.add_argument("--frame", type=int, help="render one 1920x1080 test frame to out/test_<frame>.png")
    return ap.parse_args(argv)


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    spec, frames = load_spec()
    scene = bpy.context.scene
    scene.render.fps = spec["output"]["fps"]
    scene.frame_start, scene.frame_end = 0, spec["output"]["frames"] - 1
    build_world(spec)
    build_mist(spec)
    build_ground(spec)
    build_rails(spec)
    build_trees(spec)
    build_ferns(spec)
    build_locomotive(spec, frames)
    build_smoke(spec, frames, SMOKE_DENSITY)
    build_camera(spec, frames)
    build_grade(spec, frames)
    return spec


def use_engine(name, samples):
    if name == "cycles":
        configure_cycles(samples or 160)
    else:
        configure_eevee(samples or 64)


def render_still(path, frame):
    scene = bpy.context.scene
    scene.frame_set(frame)
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def render_video(width, height, frames_dir, mp4, fps):
    configure_output(width, height)
    shutil.rmtree(frames_dir, ignore_errors=True)
    frames_dir.mkdir(parents=True)
    scene = bpy.context.scene
    scene.render.filepath = str(frames_dir / "f_")
    bpy.ops.render.render(animation=True)
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", str(fps), "-start_number", "0",
                    "-i", str(frames_dir / "f_%04d.png"), "-c:v", "libx264", "-preset", "slow", "-crf", "17",
                    "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(mp4)], check=True)


def main():
    args = parse_args()
    spec = build()
    fps, out = spec["output"]["fps"], spec["output"]
    OUT.mkdir(parents=True, exist_ok=True)

    use_engine("cycles", None)
    configure_output(out["width"], out["height"])
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "scene.blend"))

    use_engine(args.engine or ("eevee" if args.preview else "cycles"), args.samples)
    started = time.monotonic()
    if args.frame is not None:
        configure_output(out["width"], out["height"])
        render_still(OUT / f"test_{args.frame:03d}.png", args.frame)
    elif args.preview:
        if not args.stills_only:
            prev = out["preview"]
            render_video(prev["width"], prev["height"], OUT / "frames_preview", OUT / "preview.mp4", fps)
            print(f"TIMING preview video {time.monotonic() - started:.1f}s")
        configure_output(out["width"], out["height"])
        for name, frame in STILLS.items():
            render_still(OUT / "stills" / f"{name}.png", frame)
    else:
        render_video(out["width"], out["height"], OUT / "frames_final", OUT / "blender.mp4", fps)
    print(f"TIMING total render {time.monotonic() - started:.1f}s")


main()
