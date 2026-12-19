"""The final grade: bloom, a warm tone curve, vignette, paper tooth and the fades."""

import math
from dataclasses import dataclass
from typing import Final

import numpy as np
from PIL import Image, ImageFilter

from painterly import style
from painterly.fields import F32, U8, smoothstep
from painterly.noise import paper_grain
from painterly.spec import Grade

_LUMA: Final = (0.2126, 0.7152, 0.0722)


@dataclass(frozen=True, slots=True, eq=False)
class Stock:
    """What a finished frame is printed on: zero-mean paper grain, a vignette multiplier, the output scale."""

    paper: F32
    vignette: F32
    scale: float


def make_stock(width: int, height: int, vignette: float) -> Stock:
    x = (np.arange(width) + 0.5) / width * 2.0 - 1.0
    y = (np.arange(height) + 0.5) / height * 2.0 - 1.0
    corner = (np.hypot(x[None, :], y[:, None]) / math.sqrt(2.0)).astype(np.float32)
    mask = 1.0 - vignette * smoothstep(style.VIGNETTE_START, 1.0, corner)
    scale = width / style.REFERENCE_WIDTH
    return Stock(paper_grain(width, height, scale), mask, scale)


def fade_at(seconds: float, grade: Grade) -> float:
    """Brightness multiplier of the fade in and fade out at time `seconds`."""
    rise = (seconds - grade.fade_in[0]) / (grade.fade_in[1] - grade.fade_in[0])
    fall = (grade.fade_out[1] - seconds) / (grade.fade_out[1] - grade.fade_out[0])
    return min(1.0, max(0.0, min(rise, fall)))


def _to_bytes(frame: F32) -> U8:
    return (np.clip(frame, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)


def _bloom(frame: F32, scale: float) -> None:
    height, width = frame.shape[:2]
    small = np.asarray(Image.fromarray(_to_bytes(frame)).reduce(style.BLOOM_SHRINK), dtype=np.float32) / 255.0
    bright = np.clip((small - style.BLOOM_THRESHOLD) / (1.0 - style.BLOOM_THRESHOLD), 0.0, 1.0)
    radius = style.BLOOM_RADIUS_PX * scale / style.BLOOM_SHRINK
    halo = Image.fromarray(_to_bytes(bright)).filter(ImageFilter.GaussianBlur(radius))
    spread = np.asarray(halo.resize((width, height), Image.Resampling.BILINEAR), dtype=np.float32)
    frame += (1.0 - frame) * (spread * np.float32(style.BLOOM / 255.0))


def finish(frame: F32, stock: Stock, fade: float) -> U8:
    """Grade the painted frame in place and return it as 8-bit RGB."""
    _ = np.clip(frame, 0.0, 1.0, out=frame)
    _bloom(frame, stock.scale)
    frame *= np.asarray(style.WARM_BALANCE, dtype=np.float32)
    _ = np.clip(frame, 0.0, 1.0, out=frame)
    frame += style.CONTRAST * (frame * frame * (3.0 - 2.0 * frame) - frame)
    darkness = 1.0 - frame @ np.asarray(_LUMA, dtype=np.float32)
    tooth = 1.0 + style.PAPER * stock.paper * (style.PAPER_ON_LIGHTS + darkness)
    frame *= (stock.vignette * tooth)[..., None]
    frame *= 1.0 - style.BLACK_POINT
    frame += style.BLACK_POINT
    frame *= fade
    return _to_bytes(frame)
