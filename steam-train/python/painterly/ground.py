"""The forest floor and the dirt path, painted in world space so the brushwork stays put under the pan."""

import math
from dataclasses import dataclass

import numpy as np

from painterly import style
from painterly.atmosphere import Air, optical_depth
from painterly.camera import Camera
from painterly.canvas import Wash, lay
from painterly.fields import F32, smoothstep
from painterly.light import GroundLight
from painterly.noise import Tiles, sample
from painterly.spec import Rgb, Scene


@dataclass(frozen=True, slots=True, eq=False)
class GroundCover:
    """What lies on the soil in one frame: light and shadow masks, and the painted rails."""

    light: GroundLight
    track: Wash | None


@dataclass(frozen=True, slots=True, eq=False)
class _Landing:
    """Where each ground pixel's ray lands: world x and z, distance, and metres of ground one pixel row covers."""

    x: F32
    z: F32
    distance: F32
    footprint: F32


def horizon_row(camera: Camera) -> int:
    """First pixel row whose rays land on the ground within `style.MAX_GROUND_M`."""
    steepest = -camera.position[1] / style.MAX_GROUND_M
    row = camera.height / 2.0 + camera.focal * (camera.forward[1] - steepest) / camera.up[1] - 0.5
    return min(camera.height, max(0, math.ceil(row)))


def _mix(a: Rgb, b: Rgb, share: F32) -> F32:
    start = np.asarray(a, dtype=np.float32)
    return np.asarray(start + (np.asarray(b, dtype=np.float32) - start) * share[..., None], dtype=np.float32)


def _grain(tile: F32, landing: _Landing, period: tuple[float, float]) -> F32:
    """Noise with repeat lengths `period` (along x, along z), flattened to 0.5 where a pixel is too coarse for it."""
    texels = float(tile.shape[0])
    noise = sample(tile, landing.x * (texels / period[0]), landing.z * (texels / period[1]))
    sharp = np.clip(1.0 - landing.footprint / (style.FINEST_DETAIL * period[1]), 0.0, 1.0)
    return np.asarray(0.5 + (noise - 0.5) * sharp, dtype=np.float32)


def _soil(landing: _Landing, scene: Scene, tiles: Tiles) -> F32:
    """Unlit colour of the ground: mossy, speckled floor with the streaked dirt path over it."""
    palette, track = scene.palette, scene.track
    x, z = landing.x, landing.z
    texels = float(tiles.cloud.shape[0])
    moss_noise = _grain(tiles.cloud, landing, (style.FLOOR_PERIOD_M, style.FLOOR_PERIOD_M))
    litter = _grain(tiles.fiber, landing, (style.LITTER_PERIOD_M, style.LITTER_PERIOD_M))
    speckle = _grain(tiles.fiber, landing, (style.SPECKLE_PERIOD_M, style.SPECKLE_PERIOD_M))
    floor = _mix(palette.forest_floor, palette.moss, smoothstep(style.MOSS_BAND[0], style.MOSS_BAND[1], moss_noise))
    floor *= (style.LITTER_TONE[0] + style.LITTER_TONE[1] * litter + style.SPECKLE * (speckle - 0.5))[..., None]
    wander = sample(tiles.cloud, x * (texels / style.PATH_WANDER_PERIOD_M), np.zeros_like(x)) - 0.5
    edge = track.path_half_width
    offset = np.abs(z - style.PATH_WANDER_M * wander)
    on_path = 1.0 - smoothstep(edge - style.PATH_SOFT_M, edge + style.PATH_SOFT_M, offset)
    streak = _grain(tiles.fiber, landing, style.PATH_STREAK_PERIOD_M)
    bed = 1.0 - smoothstep(style.BED_HALF_M, style.BED_HALF_M + style.PATH_SOFT_M, np.abs(z))
    tone = (style.PATH_TONE[0] + style.PATH_TONE[1] * streak) * (1.0 - style.BED_DARKEN * bed)
    dirt = np.asarray(palette.path, dtype=np.float32) * tone[..., None]
    return np.asarray(floor + (dirt - floor) * on_path[..., None], dtype=np.float32)


def _daylight(landing: _Landing, scene: Scene, tiles: Tiles, light: GroundLight) -> F32:
    """Per-pixel multiplier: cool shade, warm sun where a beam lands, darker where things touch the ground."""
    cast = np.array([-scene.sun_direction[0], -scene.sun_direction[2]])
    along = cast / np.linalg.norm(cast)
    texels = float(tiles.cloud.shape[0])
    lengthwise = (landing.x * along[0] + landing.z * along[1]) * (texels / style.DAPPLE_PERIOD_M[0])
    crosswise = (landing.z * along[0] - landing.x * along[1]) * (texels / style.DAPPLE_PERIOD_M[1])
    flecks = smoothstep(style.DAPPLE_BAND[0], style.DAPPLE_BAND[1], sample(tiles.cloud, lengthwise, crosswise))
    sun = np.asarray(np.clip(light.sunlit + style.DAPPLE * flecks, 0.0, 1.0) * (1.0 - light.shadow), dtype=np.float32)
    lit = _mix(style.GROUND_SHADE, style.GROUND_SUN, sun)
    return np.asarray(lit * (1.0 - style.CONTACT * light.contact)[..., None], dtype=np.float32)


def paint_ground(frame: F32, air: Air, scene: Scene, tiles: Tiles, cover: GroundCover) -> None:
    """Paint everything below the horizon: soil, then the rails, then light, shadow and distance haze."""
    camera, haze = air.camera, air.haze
    top = horizon_row(camera)
    if top >= camera.height:
        return
    columns = np.arange(camera.width, dtype=np.float64) + 0.5
    rows = np.arange(top, camera.height, dtype=np.float64) + 0.5
    rays = camera.rays(columns, rows)
    x, z, distance = camera.meet_ground(rays)
    footprint = distance * distance / np.float32(camera.focal * camera.position[1])
    landing = _Landing(x, z, distance, footprint)
    region = frame[top:]
    region[...] = _soil(landing, scene, tiles)
    if cover.track is not None:
        lay(frame, cover.track)
    light = cover.light
    region *= _daylight(landing, scene, tiles, GroundLight(light.sunlit[top:], light.shadow[top:], light.contact[top:]))
    depth = optical_depth(scene.fog, float(camera.position[1]), np.zeros_like(distance), distance)
    far = smoothstep(style.FAR_HAZE_M[0], style.FAR_HAZE_M[1], distance)
    horizon = np.asarray(scene.palette.sky_horizon, dtype=np.float32)
    veil = haze[top:] + (horizon - haze[top:]) * far[..., None]
    region += (veil - region) * (1.0 - np.exp(-depth))[..., None]
