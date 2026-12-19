"""The air between the layers: sky, sunlit haze, fog on a wall of trees, drifting mist and light shafts."""

import math
from dataclasses import dataclass
from typing import Final

import numpy as np

from painterly import style
from painterly.camera import Camera, Rays
from painterly.fields import F32, Grid, resize, resize_rgb, smoothstep
from painterly.light import Daylight, Sun, beam_axis
from painterly.noise import sample
from painterly.spec import Fog, Palette

_UP: Final = (0.0, 1.0, 0.0)
_MIN_SPAN: Final = 1e-4
_MIN_WIDTH: Final = 1e-4


@dataclass(frozen=True, slots=True)
class Sheet:
    """A vertical sheet of ground mist at world depth `z`; `period` is the repeat of its wisps in metres."""

    z: float
    density: float
    height: float
    drift: float
    period: float


@dataclass(frozen=True, slots=True, eq=False)
class Air:
    """One frame's air, sampled on a coarse lattice of rays.

    `nearness` is 0..1 closeness of each ray to the sun, `haze` the full-frame (H, W, 3) colour of
    sunlit mist, `theta` and `radius` the lattice's polar coordinates around the point where sun
    rays converge on screen (radius in output pixels).
    """

    camera: Camera
    rays: Rays
    nearness: F32
    haze: F32
    theta: F32
    radius: F32


def observe(camera: Camera, palette: Palette, sun: Sun) -> Air:
    large = camera.width >= style.LARGE_FRAME_WIDTH
    grid = Grid.over(camera.width, camera.height, style.FIELD_STEP_LARGE if large else style.FIELD_STEP_SMALL)
    rays = camera.rays(grid.xs, grid.ys)
    toward = sun.toward
    cosine = (rays.dx * toward[0] + rays.dy * toward[1] + rays.dz * toward[2]) / rays.length
    angle = np.degrees(np.arccos(np.clip(cosine, -1.0, 1.0)))
    tight = np.exp(-((angle / style.GLOW_TIGHT_DEG) ** 2))
    broad = np.exp(-((angle / style.GLOW_BROAD_DEG) ** 2))
    nearness = (style.GLOW_TIGHT_SHARE * tight + (1.0 - style.GLOW_TIGHT_SHARE) * broad).astype(np.float32)
    fog = np.asarray(palette.fog, dtype=np.float32)
    lit = fog + (np.asarray(palette.sun_glow, dtype=np.float32) - fog) * (style.HAZE_GLOW * nearness)[..., None]
    vanish = camera.vanishing_point(toward)
    dx = np.broadcast_to((grid.xs - vanish[0])[None, :], nearness.shape)
    dy = np.broadcast_to((grid.ys - vanish[1])[:, None], nearness.shape)
    return Air(
        camera=camera,
        rays=rays,
        nearness=nearness,
        haze=resize_rgb(lit.astype(np.float32), camera.width, camera.height),
        theta=np.arctan2(dy, dx).astype(np.float32),
        radius=np.hypot(dx, dy).astype(np.float32),
    )


def paint_sky(air: Air, palette: Palette) -> F32:
    elevation = np.degrees(np.arcsin(np.clip(air.rays.dy / air.rays.length, -1.0, 1.0)))
    climb = smoothstep(0.0, style.SKY_TOP_DEG, elevation)
    horizon = np.asarray(palette.sky_horizon, dtype=np.float32)
    sky = horizon + (np.asarray(palette.sky_top, dtype=np.float32) - horizon) * climb[..., None]
    glare = (air.nearness**style.SKY_GLOW_POWER)[..., None]
    sky += (np.asarray(palette.sun_glow, dtype=np.float32) - sky) * glare
    return resize_rgb(sky.astype(np.float32), air.camera.width, air.camera.height)


def optical_depth(fog: Fog, eye: float, height: F32, distance: F32) -> F32:
    """Fog thickness along rays from eye height to `height`, for density thinning as exp(-y / falloff)."""
    span = (height - eye) / fog.height_falloff
    level = np.abs(span) < _MIN_SPAN
    thinning = np.where(level, 1.0, -np.expm1(-span) / np.where(level, 1.0, span))
    return (fog.density * math.exp(-eye / fog.height_falloff) * distance * thinning).astype(np.float32)


def fog_wall(air: Air, fog: Fog, z: float) -> F32:
    """Full-frame share (0..1) of light that fog replaces for things standing at world depth `z`."""
    camera = air.camera
    _, height, distance = camera.meet_wall(air.rays, z)
    depth = optical_depth(fog, float(camera.position[1]), np.clip(height, 0.0, style.FOG_CEILING_M), distance)
    return np.clip(resize(1.0 - np.exp(-depth), camera.width, camera.height), 0.0, 1.0)


def wash_variation(air: Air, tile: F32, z: float, wash: tuple[float, float] = style.TREE_WASH) -> F32:
    """Full-frame pigment multiplier that stays put on the wall at world depth `z`.

    `wash` is (repeat length in metres, strength of the unevenness).
    """
    camera = air.camera
    period, strength = wash
    x, height, _ = camera.meet_wall(air.rays, z)
    texels = tile.shape[0] / period
    uneven = sample(tile, x * texels, (height + z) * texels)
    return resize(1.0 + strength * (uneven - 0.5), camera.width, camera.height)


def mist(air: Air, sheet: Sheet, seconds: float, tile: F32) -> F32:
    """Full-frame alpha of one mist sheet at time `seconds`."""
    camera = air.camera
    x, height, _ = camera.meet_wall(air.rays, sheet.z)
    texels = tile.shape[0] / sheet.period
    wisps = sample(tile, (x + sheet.drift * seconds) * texels, (height * style.MIST_SQUASH + sheet.z) * texels)
    body = smoothstep(style.MIST_FOOT_M[0], style.MIST_FOOT_M[1], height) * np.exp(
        -np.maximum(height, 0.0) / sheet.height
    )
    alpha = sheet.density * body * (style.MIST_FLOOR + (1.0 - style.MIST_FLOOR) * wisps)
    return np.clip(resize(alpha.astype(np.float32), camera.width, camera.height), 0.0, 1.0)


def shafts(air: Air, daylight: Daylight, slab: tuple[float, float]) -> F32 | None:
    """Full-frame light of the beam segments whose world z lies in `slab` (far, near); None if there are none.

    Parallel sun rays converge at one screen point, so each beam is a wedge around it: an angular
    profile across the beam times a radial window along it.
    """
    camera, sun = air.camera, daylight.sun
    far, near = slab
    soft = style.SHAFT_SOFT_PX * camera.width / style.REFERENCE_WIDTH
    vanish = np.array(camera.vanishing_point(sun.toward))
    side = np.cross(sun.toward, np.array(_UP))
    side /= np.linalg.norm(side)
    lift = np.cross(sun.toward, side)
    total = np.zeros_like(air.theta)
    lit = False
    for beam in daylight.beams:
        low = max(0.0, (beam.z - near) / sun.cast[1])
        high = min(style.CANOPY_M, (beam.z - far) / sun.cast[1])
        if high <= low:
            continue
        foot = beam_axis(beam, sun, low)
        corners = np.array([foot, beam_axis(beam, sun, high), foot + beam.radius * side, foot + beam.radius * lift])
        screen, depth = camera.project(corners)
        if float(depth.min()) < style.GROUND_CLIP_M:
            continue
        rel = screen - vanish
        angles = np.arctan2(rel[:, 1], rel[:, 0])
        width = max(float(np.hypot(angles[2] - angles[0], angles[3] - angles[0])), _MIN_WIDTH)
        reach = np.hypot(rel[:2, 0], rel[:2, 1])
        offset = (air.theta - angles[0]) / width
        along = smoothstep(reach[1] - soft, reach[1] + soft, air.radius) * (
            1.0 - smoothstep(reach[0] - soft, reach[0] + soft, air.radius)
        )
        middle = 0.5 * (low + high) / style.CANOPY_M
        fade = 1.0 - min(1.0, max(0.0, (middle - style.SHAFT_FADE_FROM) / (1.0 - style.SHAFT_FADE_FROM)))
        total += (beam.strength * style.SHAFT_GAIN * fade) * np.exp(-style.BEAM_EDGE * offset * offset) * along
        lit = True
    if not lit:
        return None
    return np.clip(resize(total, camera.width, camera.height), 0.0, 1.0)
