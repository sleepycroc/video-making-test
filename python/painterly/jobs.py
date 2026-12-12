"""Units of work for the process pool; module-level so that `spawn` workers can import them."""

from dataclasses import dataclass
from pathlib import Path

from PIL import Image

from painterly.studio import open_studio, render


@dataclass(frozen=True, slots=True)
class FrameJob:
    index: int
    width: int
    height: int
    faded: bool


@dataclass(frozen=True, slots=True)
class StillJob:
    frame: FrameJob
    path: Path


def frame_bytes(job: FrameJob) -> bytes:
    """Raw RGB24 bytes of one frame."""
    return render(open_studio(job.width, job.height), job.index, faded=job.faded).tobytes()


def save_still(job: StillJob) -> Path:
    frame = job.frame
    pixels = render(open_studio(frame.width, frame.height), frame.index, faded=frame.faded)
    job.path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(pixels).save(job.path)
    return job.path
