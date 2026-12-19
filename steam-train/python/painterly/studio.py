"""One frame of the film: every layer, laid back to front."""

import functools
from dataclasses import dataclass

import numpy as np

from painterly import style
from painterly.atmosphere import Air, Sheet, fog_wall, mist, observe, paint_sky, shafts, wash_variation
from painterly.camera import Camera
from painterly.canvas import Surface, VectorLayer, Wash, halo, lay, mist_over, pool, shine, tint, veil
from painterly.fields import F32, U8
from painterly.forest import Forest, Planting, paint, plant
from painterly.gouache import Brush, Lighting
from painterly.grade import Stock, fade_at, finish, make_stock
from painterly.ground import GroundCover, paint_ground
from painterly.light import Daylight, daylight_of, ground_light, sun_reach
from painterly.loader import load_scene
from painterly.locomotive import lamps, paint_locomotive, shadow_boxes
from painterly.noise import Tiles, make_tiles
from painterly.smoke import SmokeKit, make_sprites, paint_smoke, puffs_at
from painterly.spec import FrameState, Scene
from painterly.track import paint_track


@dataclass(frozen=True, slots=True, eq=False)
class Studio:
    """Everything that stays fixed across the frames of one output size."""

    scene: Scene
    surface: Surface
    forest: Forest
    sheets: tuple[Sheet, ...]
    front_sheet: Sheet
    daylight: Daylight
    tiles: Tiles
    smoke: SmokeKit
    stock: Stock


@dataclass(frozen=True, slots=True, eq=False)
class Shot:
    """One frame while it is being painted."""

    studio: Studio
    state: FrameState
    seconds: float
    camera: Camera
    air: Air


@functools.cache
def open_studio(width: int, height: int) -> Studio:
    scene = load_scene()
    large = width >= style.LARGE_FRAME_WIDTH
    daylight = daylight_of(scene)
    edges = (*style.BAND_EDGES_Z, style.TRACKSIDE_Z)
    return Studio(
        scene=scene,
        surface=Surface(width, height, style.SUPERSAMPLE_LARGE if large else style.SUPERSAMPLE_SMALL),
        forest=plant(scene),
        sheets=tuple(Sheet(z, *row) for z, row in zip(edges, style.MIST_SHEETS, strict=True)),
        front_sheet=Sheet(*style.FRONT_SHEET),
        daylight=daylight,
        tiles=make_tiles(),
        smoke=SmokeKit(make_sprites(), scene.palette, daylight),
        stock=make_stock(width, height, scene.grade.vignette),
    )


def _camera(studio: Studio, index: int) -> Camera:
    scene, surface = studio.scene, studio.surface
    state = scene.frames[index]
    return Camera.look_at(
        state.cam_pos, state.cam_target, scene.vertical_fov_deg, (surface.width, surface.height), scene.near
    )


def _settle(shot: Shot, wash: Wash, z: float, fog: float = 1.0) -> Wash:
    """Give a freshly painted layer its pooled watercolour edge and the fog of world depth `z`."""
    pooled = pool(wash, style.POOL_PX * shot.studio.surface.scale, style.POOL)
    return veil(pooled, shot.air.haze, fog_wall(shot.air, shot.studio.scene.fog, z) * np.float32(fog))


def _plants(frame: F32, shot: Shot, planting: Planting, z: float) -> None:
    layer = VectorLayer(shot.studio.surface)
    paint(layer, shot.camera, planting)
    wash = layer.wash()
    if wash is not None:
        lay(frame, _settle(shot, wash, z))


def _shafts(frame: F32, shot: Shot, slab: tuple[float, float], gain: float = 1.0) -> None:
    light = shafts(shot.air, shot.studio.daylight, slab)
    if light is not None:
        shine(frame, light * np.float32(gain), shot.studio.scene.palette.sun)


def _ground(frame: F32, shot: Shot) -> None:
    studio = shot.studio
    engine = shadow_boxes(studio.scene.locomotive, shot.state.loco_front_x)
    light = ground_light(shot.camera, studio.daylight, engine)
    rails = VectorLayer(studio.surface)
    paint_track(rails, shot.camera, studio.scene)
    paint_ground(frame, shot.air, studio.scene, studio.tiles, GroundCover(light, rails.wash()))


def _forest(frame: F32, shot: Shot) -> None:
    """Each depth band of trees, then the mist sheet and the light shafts that stand in front of it."""
    studio, air = shot.studio, shot.air
    bands = studio.forest.bands
    far = style.FAR_Z
    for depth, (band, sheet) in enumerate(zip(bands, studio.sheets, strict=True)):
        layer = VectorLayer(studio.surface)
        paint(layer, shot.camera, band)
        soften = studio.surface.scale * float(np.interp(depth, (0, len(bands) - 1), style.BAND_BLUR_PX))
        wash = layer.wash((soften, soften))
        if wash is not None:
            middle = float(band.zs.mean())
            lay(frame, _settle(shot, tint(wash, wash_variation(air, studio.tiles.cloud, middle)), middle))
        mist_over(frame, air.haze, mist(air, sheet, shot.seconds, studio.tiles.cloud))
        _shafts(frame, shot, (far, sheet.z))
        far = sheet.z


def _locomotive(frame: F32, shot: Shot) -> None:
    studio, camera = shot.studio, shot.camera
    scene, front = studio.scene, shot.state.loco_front_x
    loco, palette = scene.locomotive, scene.palette
    roofline = np.array(
        [
            [front + loco.boiler.x_from, loco.chimney.base_height, 0.0],
            [front + loco.dome.x, loco.chimney.base_height, 0.0],
            [front + loco.cab.body.x_to, loco.cab.body.y_to, 0.0],
        ]
    )
    reach = float(sun_reach(studio.daylight, roofline).mean())
    layer = VectorLayer(studio.surface)
    light = Lighting(studio.daylight.sun.toward, palette.sun, palette.sky_top, reach)
    paint_locomotive(Brush(layer, camera, light), loco, shot.state)
    wash = layer.wash()
    if wash is not None:
        dapple = wash_variation(shot.air, studio.tiles.cloud, style.NEAR_RAIL_Z, style.LOCO_DAPPLE)
        lay(frame, _settle(shot, tint(wash, dapple), style.NEAR_RAIL_Z, style.SUBJECT_FOG))
    for lamp in lamps(camera, loco, front):
        halo(frame, lamp)


def _trackside(frame: F32, shot: Shot) -> None:
    """Everything between the last trees and the camera-side verge: ferns, locomotive, ground mist, smoke."""
    studio, air = shot.studio, shot.air
    _plants(frame, shot, studio.forest.far_ferns, style.TRACKSIDE_Z)
    _shafts(frame, shot, (style.TRACKSIDE_Z, style.NEAR_RAIL_Z))
    _locomotive(frame, shot)
    mist_over(frame, air.haze, mist(air, studio.front_sheet, shot.seconds, studio.tiles.cloud))
    smoke = paint_smoke(shot.camera, studio.smoke, puffs_at(shot.seconds, studio.scene))
    if smoke is not None:
        lay(frame, smoke)
    _plants(frame, shot, studio.forest.near_ferns, style.NEAR_FERN_Z)


def _drift(studio: Studio, index: int, trunk: Planting) -> float:
    """Screen-x travel per frame of a framing trunk around frame `index`, for its motion blur."""
    last = len(studio.scene.frames) - 1
    before, after = max(index - 1, 0), min(index + 1, last)
    travel: list[float] = []
    for neighbour in (before, after):
        camera = _camera(studio, neighbour)
        screen, depth = camera.project(np.array([[trunk.xs[0], camera.position[1], trunk.zs[0]]]))
        if float(depth[0]) < style.NEAREST_BILLBOARD_M:
            return 0.0
        travel.append(float(screen[0, 0]))
    return (travel[1] - travel[0]) / max(1, after - before)


def _foreground(frame: F32, shot: Shot, index: int) -> None:
    studio = shot.studio
    _shafts(frame, shot, (style.NEAR_RAIL_Z, style.FRONT_Z), style.FRONT_SHAFT_GAIN)
    focus = style.DOF_BLUR_PX * studio.surface.scale
    for trunk in studio.forest.framing:
        layer = VectorLayer(studio.surface)
        paint(layer, shot.camera, trunk)
        wash = layer.wash((focus + style.MOTION_BLUR * abs(_drift(studio, index, trunk)), focus))
        if wash is not None:
            lay(frame, wash)


def render(studio: Studio, index: int, *, faded: bool) -> U8:
    """Paint frame `index` as (H, W, 3) 8-bit RGB; `faded` applies the spec's fade in and fade out."""
    scene = studio.scene
    camera = _camera(studio, index)
    air = observe(camera, scene.palette, studio.daylight.sun)
    shot = Shot(studio, scene.frames[index], index / scene.output.fps, camera, air)
    frame = paint_sky(air, scene.palette)
    _ground(frame, shot)
    _forest(frame, shot)
    _trackside(frame, shot)
    _foreground(frame, shot, index)
    fade = fade_at(shot.seconds, scene.grade) if faded else 1.0
    return finish(frame, studio.stock, fade)
