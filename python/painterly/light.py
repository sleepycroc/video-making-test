"""Sunlight: the beams that break through the canopy, where they land, and what stands in their way."""

import math
from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from typing import Final

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from painterly import style
from painterly.camera import Camera
from painterly.fields import F32, F64
from painterly.solids import Cuboid
from painterly.spec import Scene, Vec3

type Point = tuple[float, float]

_RING_CORNERS: Final = 20
_HULL_MIN: Final = 2
_WHITE: Final = 255


@dataclass(frozen=True, slots=True)
class Beam:
    """A shaft of sunlight landing on the ground at (x, z); `radius` is its cross-section in metres."""

    x: float
    z: float
    radius: float
    strength: float


@dataclass(frozen=True, slots=True, eq=False)
class Sun:
    """`toward` is the unit vector to the sun; `cast` the ground offset (dx, dz) of a shadow per metre of height."""

    toward: F64
    cast: F64

    @staticmethod
    def of(direction: Vec3) -> "Sun":
        toward = np.array(direction, dtype=np.float64)
        toward /= np.linalg.norm(toward)
        return Sun(toward, np.array([-toward[0] / toward[1], -toward[2] / toward[1]]))


@dataclass(frozen=True, slots=True, eq=False)
class Casters:
    """Trunk shadows as ground quads (N, 4, 2 in x, z); feet of trunks and ferns as rows of x, z, radius."""

    shadows: F64
    feet: F64


@dataclass(frozen=True, slots=True, eq=False)
class Daylight:
    """The fixed sunlight of the scene: where the sun is, its beams, and the trunks that cast shadows."""

    sun: Sun
    beams: tuple[Beam, ...]
    casters: Casters


@dataclass(frozen=True, slots=True, eq=False)
class GroundLight:
    """Full-frame 0..1 masks: where a beam lands, where something blocks it, where things touch the ground."""

    sunlit: F32
    shadow: F32
    contact: F32


def beam_axis(beam: Beam, sun: Sun, height: float) -> F64:
    return np.array([beam.x - sun.cast[0] * height, height, beam.z - sun.cast[1] * height])


def sun_reach(daylight: Daylight, points: F64) -> F64:
    """Direct sunlight (0..1) reaching each world point (N, 3)."""
    sun = daylight.sun
    best = np.zeros(len(points))
    for beam in daylight.beams:
        rel = points - np.array([beam.x, 0.0, beam.z])
        off = rel - np.outer(rel @ sun.toward, sun.toward)
        falloff = np.exp(-style.BEAM_EDGE * (off * off).sum(axis=1) / beam.radius**2)
        best = np.maximum(best, beam.strength * falloff)
    return best


def _casters(scene: Scene, sun: Sun) -> Casters:
    along = sun.cast / np.linalg.norm(sun.cast)
    across = np.array([-along[1], along[0]])
    stretch = float(np.linalg.norm(sun.cast))
    near = [tree for tree in scene.trees if tree.z >= style.SHADOW_CASTER_Z]
    quads = []
    for tree in near:
        foot = np.array([tree.x, tree.z])
        wide = tree.trunk_radius * across
        tip = foot + along * (style.TRUNK_SHADOW_SHARE * tree.height * stretch)
        quads.append([foot - 1.2 * wide, foot + 1.2 * wide, tip + 0.7 * wide, tip - 0.7 * wide])
    feet = [[tree.x, tree.z, tree.trunk_radius * style.TRUNK_FOOT] for tree in near]
    feet += [[fern.x, fern.z, fern.size * style.FERN_FOOT] for fern in scene.ferns]
    return Casters(np.array(quads), np.array(feet))


def daylight_of(scene: Scene) -> Daylight:
    sun = Sun.of(scene.sun_direction)
    return Daylight(sun, tuple(Beam(*row) for row in style.BEAMS), _casters(scene, sun))


def _ring(centre: F64, major: F64, minor: F64) -> F64:
    turn = np.linspace(0.0, math.tau, _RING_CORNERS, endpoint=False)
    return centre + np.outer(np.cos(turn), major) + np.outer(np.sin(turn), minor)


def _turn(a: Point, b: Point, c: Point) -> float:
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def _chain(points: Iterable[Point]) -> list[Point]:
    kept: list[Point] = []
    for point in points:
        while len(kept) >= _HULL_MIN and _turn(kept[-2], kept[-1], point) <= 0.0:
            _ = kept.pop()
        kept.append(point)
    return kept


def _shadow_of(cuboid: Cuboid, sun: Sun) -> F64:
    """Convex outline (x, z) of the shadow a box throws on the ground."""
    xs, ys, zs = cuboid
    corners = sorted((float(x + sun.cast[0] * y), float(z + sun.cast[1] * y)) for x in xs for y in ys for z in zs)
    return np.array(_chain(corners)[:-1] + _chain(reversed(corners))[:-1])


def _fill(pen: ImageDraw.ImageDraw, camera: Camera, ground: F64, value: int) -> None:
    outline = camera.outline(np.insert(ground, 1, 0.0, axis=1), style.GROUND_CLIP_M)
    if outline is not None:
        pen.polygon(outline.ravel().tolist(), fill=value)


def _soft(mask: Image.Image, radius: float) -> F32:
    return np.asarray(mask.filter(ImageFilter.GaussianBlur(radius)), dtype=np.float32) / np.float32(_WHITE)


def ground_light(camera: Camera, daylight: Daylight, engine: Sequence[Cuboid]) -> GroundLight:
    """Project beams, trunk shadows and the locomotive's shadow (`engine` boxes) onto the ground."""
    sun, fixed = daylight.sun, daylight.casters
    size = (camera.width, camera.height)
    along = sun.cast / np.linalg.norm(sun.cast)
    across = np.array([-along[1], along[0]])
    sunlit, shadow, contact = (Image.new("L", size, 0) for _ in range(3))
    pen = ImageDraw.Draw(sunlit)
    for beam in daylight.beams:
        ring = _ring(np.array([beam.x, beam.z]), along * (beam.radius / sun.toward[1]), across * beam.radius)
        _fill(pen, camera, ring, round(_WHITE * beam.strength))
    pen = ImageDraw.Draw(shadow)
    for quad in fixed.shadows:
        _fill(pen, camera, quad, _WHITE)
    for cuboid in engine:
        _fill(pen, camera, _shadow_of(cuboid, sun), _WHITE)
    pen = ImageDraw.Draw(contact)
    for x, z, radius in fixed.feet.tolist():
        _fill(pen, camera, _ring(np.array([x, z]), np.array([radius, 0.0]), np.array([0.0, radius])), _WHITE)
    if engine:
        left = min(cuboid[0][0] for cuboid in engine)
        right = max(cuboid[0][1] for cuboid in engine)
        half = style.LOCO_FOOTPRINT_M
        _fill(pen, camera, np.array([[left, -half], [right, -half], [right, half], [left, half]]), _WHITE)
    scale = camera.width / style.REFERENCE_WIDTH
    return GroundLight(
        _soft(sunlit, style.PATCH_BLUR_PX * scale),
        _soft(shadow, style.SHADOW_BLUR_PX * scale),
        _soft(contact, style.CONTACT_BLUR_PX * scale),
    )
