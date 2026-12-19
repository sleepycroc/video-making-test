"""Deterministic noise: every generator is keyed by fixed integers, never by time or process state."""

from dataclasses import dataclass
from typing import Final

import numpy as np

from painterly import style
from painterly.fields import F32, resize

_MIN_CELLS: Final = 2


def rng_for(*key: int) -> np.random.Generator:
    return np.random.default_rng((style.MASTER_SEED, *key))


def cloud_tile(key: int, roughness: float) -> F32:
    """Tileable 1/f noise in 0..1; a higher `roughness` gives larger, softer shapes."""
    size = style.TILE_SIZE
    white = rng_for(key).standard_normal((size, size))
    frequency = np.hypot(np.fft.fftfreq(size)[:, None], np.fft.rfftfreq(size)[None, :])
    frequency[0, 0] = 1.0
    spectrum = np.fft.rfft2(white) / frequency**roughness
    spectrum[0, 0] = 0.0
    field = np.fft.irfft2(spectrum, s=(size, size))
    field /= field.std()
    return (0.5 + 0.5 * np.tanh(field)).astype(np.float32)


def sample(tile: F32, u: F32, v: F32) -> F32:
    """Bilinear wrap-around lookup; `u`, `v` are in texels and the tile side is a power of two."""
    wrap = tile.shape[0] - 1
    u0 = np.floor(u)
    v0 = np.floor(v)
    fu = (u - u0).astype(np.float32)
    fv = (v - v0).astype(np.float32)
    left = u0.astype(np.intp) & wrap
    top = v0.astype(np.intp) & wrap
    right = (left + 1) & wrap
    bottom = (top + 1) & wrap
    upper = tile[top, left] * (1.0 - fu) + tile[top, right] * fu
    lower = tile[bottom, left] * (1.0 - fu) + tile[bottom, right] * fu
    return np.asarray(upper * (1.0 - fv) + lower * fv, dtype=np.float32)


@dataclass(frozen=True, slots=True, eq=False)
class Tiles:
    cloud: F32
    fiber: F32


def make_tiles() -> Tiles:
    return Tiles(cloud_tile(style.CLOUD_KEY, style.CLOUD_ROUGHNESS), cloud_tile(style.FIBER_KEY, style.FIBER_ROUGHNESS))


def _speckle(rng: np.random.Generator, width: int, height: int, cell: float) -> F32:
    cols = max(_MIN_CELLS, round(width / cell))
    rows = max(_MIN_CELLS, round(height / cell))
    return resize(rng.standard_normal((rows, cols)).astype(np.float32), width, height)


def paper_grain(width: int, height: int, scale: float) -> F32:
    """Static paper tooth, zero-mean with unit spread; `scale` is output pixels per reference pixel."""
    rng = rng_for(style.PAPER_KEY)
    tooth = _speckle(rng, width, height, max(1.0, style.PAPER_TOOTH_PX * scale))
    bumps = _speckle(rng, width, height, max(2.0, style.PAPER_BUMP_PX * scale))
    grain = style.PAPER_TOOTH_SHARE * tooth + (1.0 - style.PAPER_TOOTH_SHARE) * bumps
    return (grain / grain.std()).astype(np.float32)
