"""Paint surfaces: a supersampled vector sheet for brush shapes, and float washes laid onto the frame."""

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Final, final

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from painterly import style
from painterly.fields import F32, F64, blur
from painterly.spec import Rgb

type Ink = tuple[int, int, int, int]

_CLEAR: Final[Ink] = (0, 0, 0, 0)
_BLUR_REACH: Final = 3.0
_UNIT: Final = np.float32(1.0 / 255.0)


def ink(color: Rgb) -> Ink:
    red, green, blue = (min(255, max(0, round(channel * 255.0))) for channel in color)
    return (red, green, blue, 255)


@dataclass(frozen=True, slots=True)
class Surface:
    width: int
    height: int
    supersample: int

    @property
    def scale(self) -> float:
        """Output pixels per reference pixel."""
        return self.width / style.REFERENCE_WIDTH


@dataclass(frozen=True, slots=True, eq=False)
class Wash:
    """A float layer premultiplied by its alpha, covering `box` (left, top, right, bottom) of the frame."""

    color: F32
    alpha: F32
    box: tuple[int, int, int, int]

    def window(self, field: F32) -> F32:
        left, top, right, bottom = self.box
        return field[top:bottom, left:right]


@dataclass(frozen=True, slots=True)
class Lamp:
    """A soft round light at screen point `centre`, `radius` output pixels wide."""

    centre: tuple[float, float]
    radius: float
    color: Rgb
    strength: float


def wash_of(sheet: Image.Image, soften: tuple[float, float] = (0.0, 0.0)) -> Wash | None:
    """Painted part of an output-size RGBA sheet, blurred by `soften` (x, y) pixels; None if it is blank."""
    painted = sheet.getbbox()
    if painted is None:
        return None
    pad = math.ceil(_BLUR_REACH * max(soften)) + 1
    box = (
        max(0, painted[0] - pad),
        max(0, painted[1] - pad),
        min(sheet.width, painted[2] + pad),
        min(sheet.height, painted[3] + pad),
    )
    tile = sheet.crop(box).convert("RGBa")
    if max(soften) >= style.MIN_BLUR_PX:
        tile = tile.filter(ImageFilter.GaussianBlur(soften))
    data = np.asarray(tile, dtype=np.float32) * _UNIT
    return Wash(data[..., :3], data[..., 3], box)


@final
class VectorLayer:
    """A transparent sheet drawn at supersampled size; callers pass output-pixel coordinates."""

    def __init__(self, surface: Surface) -> None:
        self.surface = surface
        size = (surface.width * surface.supersample, surface.height * surface.supersample)
        self._image = Image.new("RGBA", size, _CLEAR)
        self._draw = ImageDraw.Draw(self._image)

    def fill(self, flat: Sequence[float], color: Ink) -> None:
        """Fill a polygon given as x0, y0, x1, y1, ... already in supersampled pixels."""
        self._draw.polygon(flat, fill=color)

    def polygon(self, outline: F64, color: Rgb) -> None:
        self.fill((outline * self.surface.supersample).ravel().tolist(), ink(color))

    def stroke(self, points: F64, color: Rgb, width_px: float) -> None:
        zoom = self.surface.supersample
        width = max(1, round(width_px * self.surface.scale * zoom))
        self._draw.line((points * zoom).ravel().tolist(), fill=ink(color), width=width, joint="curve")

    def wash(self, soften: tuple[float, float] = (0.0, 0.0)) -> Wash | None:
        zoom = self.surface.supersample
        return wash_of(self._image.reduce(zoom) if zoom > 1 else self._image, soften)


def pool(wash: Wash, radius: float, strength: float) -> Wash:
    """Darken the inside of every edge, the way pigment pools at the rim of a wet wash."""
    rim = np.clip(wash.alpha - blur(wash.alpha, radius), 0.0, 1.0) * np.float32(strength)
    return Wash(np.asarray(wash.color * (1.0 - rim)[..., None], dtype=np.float32), wash.alpha, wash.box)


def tint(wash: Wash, factor: F32) -> Wash:
    """Multiply the pigment by a full-frame field."""
    return Wash(wash.color * wash.window(factor)[..., None], wash.alpha, wash.box)


def veil(wash: Wash, haze: F32, amount: F32) -> Wash:
    """Fade the pigment toward the full-frame `haze` colour by the full-frame `amount`."""
    share = wash.window(amount)[..., None]
    color = wash.color * (1.0 - share) + wash.window(haze) * (wash.alpha[..., None] * share)
    return Wash(np.asarray(color, dtype=np.float32), wash.alpha, wash.box)


def lay(frame: F32, wash: Wash) -> None:
    region = wash.window(frame)
    region *= (1.0 - wash.alpha)[..., None]
    region += wash.color


def mist_over(frame: F32, haze: F32, amount: F32) -> None:
    frame += (haze - frame) * amount[..., None]


def shine(frame: F32, light: F32, color: Rgb) -> None:
    """Screen-blend coloured light into the frame, so it brightens without clipping."""
    frame += (1.0 - frame) * np.clip(light[..., None] * np.asarray(color, dtype=np.float32), 0.0, 1.0)


def halo(frame: F32, lamp: Lamp) -> None:
    centre, radius = lamp.centre, lamp.radius
    height, width = frame.shape[:2]
    left, right = max(0, math.floor(centre[0] - radius)), min(width, math.ceil(centre[0] + radius))
    top, bottom = max(0, math.floor(centre[1] - radius)), min(height, math.ceil(centre[1] + radius))
    if left >= right or top >= bottom:
        return
    dx = (np.arange(left, right) + 0.5 - centre[0]) / radius
    dy = (np.arange(top, bottom) + 0.5 - centre[1]) / radius
    falloff = np.clip(1.0 - (dx[None, :] ** 2 + dy[:, None] ** 2), 0.0, 1.0) ** 2 * lamp.strength
    shine(frame[top:bottom, left:right], falloff.astype(np.float32), lamp.color)
