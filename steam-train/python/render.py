"""Render the painterly steam-train film.

python/.venv/bin/python python/render.py            final 1920x1080 film -> python/out/python.mp4
python/.venv/bin/python python/render.py --preview  480x270 preview film + five 1920x1080 stills
"""

import argparse
import multiprocessing
import os
import shutil
import subprocess
import sys
import time
from collections.abc import Sequence
from concurrent.futures import Executor, ProcessPoolExecutor
from dataclasses import dataclass
from pathlib import Path
from typing import Final, final

from painterly.jobs import FrameJob, StillJob, frame_bytes, save_still
from painterly.loader import load_scene

OUT_DIR: Final = Path(__file__).resolve().parent / "out"
STILL_FRAMES: Final = {"t00": 0, "t02": 48, "t05": 120, "t08": 192, "t10": 239}
_RENDER_TIMEOUT_S: Final = 3600.0
_PROGRESS_EVERY: Final = 24
_SPARE_CORES: Final = 2


@final
class FfmpegMissingError(Exception):
    def __init__(self) -> None:
        super().__init__("ffmpeg is not on PATH; it is needed to encode the film")


@final
class EncodeError(Exception):
    def __init__(self, target: Path, exit_code: int) -> None:
        super().__init__(f"ffmpeg exited with status {exit_code} while writing {target}")
        self.target = target
        self.exit_code = exit_code


@dataclass(frozen=True, slots=True)
class Options:
    preview: bool
    workers: int


def _options(argv: Sequence[str] | None) -> Options:
    parser = argparse.ArgumentParser(description="Render the painterly steam-train film.")
    _ = parser.add_argument(
        "--preview", action="store_true", help="write the 480x270 preview and five 1920x1080 stills instead"
    )
    spare = max(1, (os.cpu_count() or 1) - _SPARE_CORES)
    _ = parser.add_argument("--workers", type=int, default=spare, help=f"render processes (default {spare})")
    parsed = parser.parse_args(argv)
    return Options(preview=bool(parsed.preview), workers=int(parsed.workers))


def encode(pool: Executor, jobs: Sequence[FrameJob], fps: int, target: Path) -> None:
    """Render `jobs` in order through the pool and pipe the frames into an H.264 yuv420p file.

    The film is written beside `target` as `<name>.partial.mp4` and renamed once ffmpeg has finished
    cleanly, so an interrupted run never leaves a truncated file under the final name.
    """
    ffmpeg = shutil.which("ffmpeg")
    if ffmpeg is None:
        raise FfmpegMissingError
    size = f"{jobs[0].width}x{jobs[0].height}"
    source = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", size, "-r", str(fps), "-i", "-"]
    colour = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]
    video = ["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-crf", "17"]
    command = [ffmpeg, "-y", "-loglevel", "error", *source, "-an", *video, *colour, "-movflags", "+faststart"]
    partial = target.with_name(f"{target.stem}.partial{target.suffix}")
    read_end, write_end = os.pipe()
    with subprocess.Popen([*command, str(partial)], stdin=read_end) as encoder:
        os.close(read_end)
        try:
            with os.fdopen(write_end, "wb") as pipe:
                frames = pool.map(frame_bytes, jobs, timeout=_RENDER_TIMEOUT_S)
                for done, pixels in enumerate(frames, start=1):
                    _ = pipe.write(pixels)
                    if done % _PROGRESS_EVERY == 0:
                        print(f"  {target.name}: frame {done}/{len(jobs)}", flush=True)
        except BrokenPipeError:
            raise EncodeError(target, encoder.wait()) from None
        status = encoder.wait()
    if status != 0:
        raise EncodeError(target, status)
    _ = partial.replace(target)


def main(argv: Sequence[str] | None = None) -> int:
    options = _options(argv)
    output = load_scene().output
    started = time.perf_counter()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    spawn = multiprocessing.get_context("spawn")
    with ProcessPoolExecutor(max_workers=options.workers, mp_context=spawn) as pool:
        if options.preview:
            stills = [
                pool.submit(
                    save_still,
                    StillJob(
                        FrameJob(index, output.width, output.height, faded=False), OUT_DIR / "stills" / f"{name}.png"
                    ),
                )
                for name, index in STILL_FRAMES.items()
            ]
            film = OUT_DIR / "preview.mp4"
            size = (output.preview_width, output.preview_height)
            encode(pool, [FrameJob(index, *size, faded=True) for index in range(output.frames)], output.fps, film)
            for still in stills:
                print(f"wrote {still.result(timeout=_RENDER_TIMEOUT_S)}")
        else:
            film = OUT_DIR / "python.mp4"
            size = (output.width, output.height)
            encode(pool, [FrameJob(index, *size, faded=True) for index in range(output.frames)], output.fps, film)
    print(f"wrote {film}")
    print(f"done in {time.perf_counter() - started:.1f} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
