"""Drive wheels and coupling rod; spokes are smeared along their rotation so the turning reads at 24 fps."""

import math
from dataclasses import dataclass
from typing import Final

import numpy as np

from painterly import style
from painterly.camera import clip_halfspace
from painterly.fields import F64
from painterly.gouache import Brush, shade
from painterly.solids import Span, arc_z, disc_z
from painterly.spec import Rgb, Wheels

_UP: Final = np.array([0.0, 1.0, 0.0])
_TOWARD_CAMERA: Final = np.array([0.0, 0.0, 1.0])
_MIN_CORNERS: Final = 3
_WEIGHT_HALF_ARC: Final = 0.6
_WEIGHT_INNER: Final = 0.5
_ROD_OVERHANG_M: Final = 0.1
_PIN_M: Final = 0.07


@dataclass(frozen=True, slots=True)
class WheelPose:
    """One wheel to paint: hub at (x, z), turned by `spin`; `above` keeps only the part higher than that y."""

    hub: Span
    spin: float
    tone: float = 1.0
    above: float | None = None


def _spoke(centre: Span, z: float, radius: float, angle: float) -> F64:
    along = np.array([math.cos(angle), math.sin(angle)])
    across = np.array([-along[1], along[0]]) * style.SPOKE_HALF_M
    inner = along * (radius * style.HUB * 0.8)
    outer = along * (radius * style.WHEEL_WELL)
    corners = np.array([inner - across, outer - 0.7 * across, outer + 0.7 * across, inner + across]) + centre
    return np.insert(corners, 2, z, axis=1)


def paint_wheel(brush: Brush, wheels: Wheels, pose: WheelPose) -> None:
    x, z = pose.hub
    radius = wheels.radius
    centre = (x, radius)

    def put(points: F64, base: Rgb, value: float = 1.0) -> None:
        kept = points if pose.above is None else clip_halfspace(points, _UP, pose.above)
        if len(kept) >= _MIN_CORNERS:
            brush.flat(kept, shade(base, _TOWARD_CAMERA, brush.light, pose.tone * value))

    put(disc_z(centre, z, radius, 28), wheels.rim)
    put(disc_z(centre, z, radius * style.WHEEL_WELL, 24), wheels.color, style.WHEEL_WELL_TONE)
    for trail, value in style.SPOKE_SMEAR:
        for spoke in range(style.SPOKES):
            angle = pose.spin + trail + math.tau * spoke / style.SPOKES
            put(_spoke(centre, z, radius, angle), wheels.color, value)
    opposite = pose.spin + math.pi
    outer = arc_z(centre, z, radius * style.WHEEL_WELL, (opposite - _WEIGHT_HALF_ARC, opposite + _WEIGHT_HALF_ARC), 8)
    inner = arc_z(centre, z, radius * _WEIGHT_INNER, (opposite + _WEIGHT_HALF_ARC, opposite - _WEIGHT_HALF_ARC), 6)
    put(np.concatenate([outer, inner]), wheels.color, 0.8)
    put(disc_z(centre, z, radius * style.HUB, 14), wheels.color)
    put(disc_z(centre, z, radius * 0.08, 8), wheels.rim)


def paint_rod(brush: Brush, wheels: Wheels, hubs: tuple[Span, float], spin: float) -> None:
    """Coupling rod on the crank pins; `hubs` is (first and last hub x, wheel plane z)."""
    (first, last), z = hubs
    throw = wheels.radius * style.CRANK_THROW
    dx, dy = throw * math.cos(spin), throw * math.sin(spin)
    y = wheels.radius + dy
    at = z + style.ROD_STANDOFF_M
    left, right = first + dx - _ROD_OVERHANG_M, last + dx + _ROD_OVERHANG_M
    half = style.ROD_HALF_M
    bar = np.array([[left, y - half, at], [right, y - half, at], [right, y + half, at], [left, y + half, at]])
    brush.flat(bar, shade(style.STEEL, _TOWARD_CAMERA, brush.light), edged=True)
    for x in wheels.xs:
        pin = disc_z((first + x - min(wheels.xs) + dx, y), at, _PIN_M, 10)
        brush.flat(pin, shade(wheels.rim, _TOWARD_CAMERA, brush.light))
