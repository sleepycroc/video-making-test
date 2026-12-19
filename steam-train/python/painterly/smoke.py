"""Smoke: the spec's deterministic puffs, each painted as a back-lit billow."""

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Final

import numpy as np
from PIL import Image

from painterly import style
from painterly.camera import Camera
from painterly.canvas import Wash, wash_of
from painterly.fields import F32, smoothstep
from painterly.light import Daylight, sun_reach
from painterly.noise import rng_for
from painterly.spec import Palette, Scene, Vec3

# Transcribed from the formula text in scene.json -> smoke (position_at_age_a, radius_at_age, opacity_at_age).
_DRIFT_BACK: Final = 0.6
_SWAY: Final = 0.3
_SWAY_RATE_X: Final = 1.7
_SWAY_RATE_Z: Final = 2.3
_RISE: Final = 1.8
_RISE_SLOWDOWN: Final = 0.35
_TOWARD_CAMERA: Final = 0.35
_BIRTH_RADIUS: Final = 0.35
_GROWTH: Final = 0.55
_FADE_IN: Final = 0.1
_PEAK: Final = 0.85
_DECAY: Final = 2.2

_TURN_PER_PUFF_DEG: Final = 137.5
_TURN_PER_SECOND_DEG: Final = 14.0
_RELIEF_SPAN: Final = 6.0
_CLEAR: Final = (0, 0, 0, 0)


@dataclass(frozen=True, slots=True)
class Puff:
    serial: int
    age: float
    centre: Vec3
    radius: float
    opacity: float


@dataclass(frozen=True, slots=True, eq=False)
class Sprites:
    """Shapes of a puff: lumpy `billows` height maps for young smoke, a soft `veil` alpha for old.

    `u` and `v` are the sprite's own coordinates, spanning -1..1 with v pointing down.
    """

    billows: tuple[Image.Image, ...]
    veil: F32
    u: F32
    v: F32


@dataclass(frozen=True, slots=True, eq=False)
class SmokeKit:
    sprites: Sprites
    palette: Palette
    daylight: Daylight


def puffs_at(seconds: float, scene: Scene) -> list[Puff]:
    """Every puff alive at `seconds`, placed by the spec's formulas."""
    smoke, loco = scene.smoke, scene.locomotive
    start_x = scene.frames[0].loco_front_x
    count = math.floor((smoke.emit_to - smoke.emit_from) / smoke.emit_interval + 1e-9) + 1
    alive: list[Puff] = []
    for serial in range(count):
        emitted = smoke.emit_from + smoke.emit_interval * serial
        age = seconds - emitted
        if not 0.0 <= age < smoke.lifetime:
            continue
        chimney_x = start_x + loco.speed * emitted + loco.chimney.x
        centre = (
            chimney_x - _DRIFT_BACK * age + _SWAY * math.sin(_SWAY_RATE_X * serial),
            loco.chimney.top_height + _RISE * age / (1.0 + _RISE_SLOWDOWN * age),
            _TOWARD_CAMERA * age + _SWAY * math.cos(_SWAY_RATE_Z * serial),
        )
        opacity = min(1.0, age / _FADE_IN) * _PEAK * math.exp(-age / _DECAY)
        alive.append(Puff(serial, age, centre, _BIRTH_RADIUS + _GROWTH * age, opacity))
    return alive


def make_sprites() -> Sprites:
    size = style.SPRITE_PX
    axis = (np.arange(size) + 0.5) / size * 2.0 - 1.0
    u, v = np.meshgrid(axis, axis)
    billows: list[Image.Image] = []
    for variant in range(style.SPRITE_VARIANTS):
        rng = rng_for(style.PUFF_KEY, variant)
        mound = np.zeros((size, size))
        for _ in range(style.SPRITE_LOBES):
            angle = float(rng.uniform(0.0, math.tau))
            reach = 0.48 * math.sqrt(float(rng.random()))
            radius = float(rng.uniform(0.26, 0.44))
            off = ((u - reach * math.cos(angle)) ** 2 + (v - reach * math.sin(angle)) ** 2) / radius**2
            mound = np.maximum(mound, radius * np.sqrt(np.clip(1.0 - off, 0.0, 1.0)))
        billows.append(Image.fromarray((mound / mound.max() * 255.0 + 0.5).astype(np.uint8)))
    rim = smoothstep(1.0, 0.82, np.hypot(u, v).astype(np.float32))
    veil = np.exp(-2.2 * (u * u + v * v)).astype(np.float32) * rim
    return Sprites(tuple(billows), veil, u.astype(np.float32), v.astype(np.float32))


def _billow(puff: Puff, kit: SmokeKit, sunward: tuple[float, float], reach: float) -> Image.Image:
    """One puff as an RGBA tile: shadow colour in its dense heart, lit colour and a warm glow where it is thin.

    The slope of the height map toward the sun stands in for a surface normal, which rounds each lobe;
    as a puff ages its lobes melt into the soft veil and it takes on more of the surrounding light.
    """
    sprites, palette = kit.sprites, kit.palette
    turn = _TURN_PER_PUFF_DEG * puff.serial + _TURN_PER_SECOND_DEG * puff.age * (1.0 if puff.serial % 2 else -1.0)
    turned = sprites.billows[puff.serial % len(sprites.billows)].rotate(turn, resample=Image.Resampling.BILINEAR)
    mound = np.asarray(turned, dtype=np.float32) * np.float32(1.0 / 255.0)
    wisp = min(1.0, max(0.0, (puff.age - style.WISP_AGE[0]) / (style.WISP_AGE[1] - style.WISP_AGE[0])))
    shape = smoothstep(0.0, style.SMOKE_SOFT_EDGE, mound) * np.float32(1.0 - wisp) + sprites.veil * np.float32(wisp)
    thin = (1.0 - shape * np.float32(1.0 - style.SMOKE_AGE_THINNING * wisp)) ** 2
    side = 0.5 + 0.5 * (sprites.u * sunward[0] + sprites.v * sunward[1])
    down, across = np.gradient(mound)
    steep = (1.0 - wisp) * mound.shape[0] / _RELIEF_SPAN
    relief = np.clip(-(across * sunward[0] + down * sunward[1]) * steep, -1.0, 1.0)
    light = np.clip(
        style.SMOKE_BASE_LIGHT
        + style.SMOKE_SIDE_LIGHT * side
        + style.SMOKE_EDGE_LIGHT * thin
        + style.SMOKE_RELIEF * relief
        + style.SMOKE_AGE_LIGHT * wisp
        + style.SMOKE_BEAM_LIGHT * reach,
        0.0,
        1.0,
    )
    shadow = np.asarray(palette.smoke_shadow, dtype=np.float32)
    color = shadow + (np.asarray(palette.smoke_lit, dtype=np.float32) - shadow) * light[..., None]
    color += np.asarray(palette.sun, dtype=np.float32) * (style.SMOKE_RIM_GLOW * (0.5 + 0.5 * reach) * thin)[..., None]
    tile = np.empty((*shape.shape, 4), dtype=np.uint8)
    tile[..., :3] = np.clip(color * 255.0 + 0.5, 0.0, 255.0)
    tile[..., 3] = np.clip(shape * (puff.opacity * 255.0) + 0.5, 0.0, 255.0)
    return Image.fromarray(tile)


def _stamp(sheet: Image.Image, tile: Image.Image, centre: tuple[float, float], half: float) -> None:
    """Composite `tile`, scaled to `half` output pixels around `centre`, resampling only its visible part."""
    left, top = centre[0] - half, centre[1] - half
    x0, y0 = max(0, math.ceil(left)), max(0, math.ceil(top))
    x1, y1 = min(sheet.width, math.floor(left + 2.0 * half)), min(sheet.height, math.floor(top + 2.0 * half))
    if x1 <= x0 or y1 <= y0:
        return
    texels = tile.width / (2.0 * half)
    source = ((x0 - left) * texels, (y0 - top) * texels, (x1 - left) * texels, (y1 - top) * texels)
    patch = tile.resize((x1 - x0, y1 - y0), Image.Resampling.BICUBIC, box=source)
    sheet.alpha_composite(patch, dest=(x0, y0))


def paint_smoke(camera: Camera, kit: SmokeKit, puffs: Sequence[Puff]) -> Wash | None:
    if not puffs:
        return None
    sheet = Image.new("RGBA", (camera.width, camera.height), _CLEAR)
    centres = np.array([puff.centre for puff in puffs])
    screen, depth = camera.project(centres)
    reach = sun_reach(kit.daylight, centres)
    vanish = camera.vanishing_point(kit.daylight.sun.toward)
    away = (vanish[0] - camera.width / 2.0, vanish[1] - camera.height / 2.0)
    span = math.hypot(*away)
    sunward = (away[0] / span, away[1] / span)
    for index in np.argsort(-depth).tolist():
        distance = float(depth[index])
        if distance <= camera.near:
            continue
        puff = puffs[index]
        half = style.PUFF_HALO * puff.radius * camera.focal / distance
        tile = _billow(puff, kit, sunward, float(reach[index]))
        _stamp(sheet, tile, (float(screen[index, 0]), float(screen[index, 1])), half)
    return wash_of(sheet)
