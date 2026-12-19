"""Small array helpers shared by every painting module."""

import math
from dataclasses import dataclass

import numpy as np
import numpy.typing as npt
from PIL import Image, ImageFilter

type F32 = npt.NDArray[np.float32]
type F64 = npt.NDArray[np.float64]
type U8 = npt.NDArray[np.uint8]

_MIN_LATTICE = 2


def smoothstep(edge0: float, edge1: float, x: F32) -> F32:
    """Hermite ramp from 0 at `edge0` to 1 at `edge1`; the edges may be reversed."""
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return (t * t * (3.0 - 2.0 * t)).astype(np.float32)


def blur(field: F32, radius: float) -> F32:
    """Gaussian blur of a 0..1 field (Pillow blurs 8-bit images, not float ones)."""
    image = Image.fromarray((np.clip(field, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8))
    soft = image.filter(ImageFilter.GaussianBlur(radius))
    return np.asarray(soft, dtype=np.float32) / np.float32(255.0)


def resize(field: F32 | F64, width: int, height: int) -> F32:
    image = Image.fromarray(np.ascontiguousarray(field, dtype=np.float32))
    return np.array(image.resize((width, height), Image.Resampling.BICUBIC), dtype=np.float32)


def resize_rgb(field: F32 | F64, width: int, height: int) -> F32:
    return np.stack([resize(field[..., channel], width, height) for channel in range(3)], axis=-1)


@dataclass(frozen=True, slots=True, eq=False)
class Grid:
    """Pixel-centre coordinates of a coarse lattice stretched over the full frame."""

    xs: F64
    ys: F64

    @staticmethod
    def over(width: int, height: int, step: int) -> "Grid":
        """Lattice with one sample every `step` output pixels."""
        cols = max(_MIN_LATTICE, math.ceil(width / step))
        rows = max(_MIN_LATTICE, math.ceil(height / step))
        xs = (np.arange(cols, dtype=np.float64) + 0.5) * (width / cols)
        ys = (np.arange(rows, dtype=np.float64) + 0.5) * (height / rows)
        return Grid(xs, ys)
