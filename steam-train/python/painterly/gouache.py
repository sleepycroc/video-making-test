"""Gouache shading for solid objects: flat faces valued by how they sit to the sun and the sky."""

from dataclasses import dataclass
from typing import final

import numpy as np

from painterly import style
from painterly.camera import Camera
from painterly.canvas import VectorLayer
from painterly.fields import F64
from painterly.spec import Rgb


@dataclass(frozen=True, slots=True, eq=False)
class Lighting:
    """Light on one object in one frame; `reach` is how much direct sun (0..1) gets through the canopy."""

    toward_sun: F64
    sun: Rgb
    sky: Rgb
    reach: float

    @property
    def sunshine(self) -> float:
        return style.SUN_FLOOR + (1.0 - style.SUN_FLOOR) * self.reach


def shade(base: Rgb, normal: F64, light: Lighting, tone: float = 1.0) -> Rgb:
    """Gouache value of a surface: cool fill from the sky, plus warm sun where the normal faces it."""
    direct = style.SUN_GAIN * max(0.0, float(normal @ light.toward_sun)) * light.sunshine
    overhead = 0.5 + 0.5 * float(normal[1])
    fill = tone * (style.AMBIENT + style.SKY_FILL * overhead)
    sheen = tone * style.SHEEN * overhead

    def channel(index: int) -> float:
        lit = direct * light.sun[index] * (style.SUN_ON_DARK + base[index])
        return base[index] * fill + lit + sheen * light.sky[index]

    return (channel(0), channel(1), channel(2))


@final
class Brush:
    """Paints the world-space faces of one object onto a vector layer."""

    def __init__(self, layer: VectorLayer, camera: Camera, light: Lighting) -> None:
        self.layer = layer
        self.camera = camera
        self.light = light

    def face(self, points: F64, inside: F64, base: Rgb, *, tone: float = 1.0, edged: bool = False) -> None:
        """Shade and paint a planar face if it looks at the camera; `inside` is any point within the solid."""
        normal = np.cross(points[1] - points[0], points[2] - points[1])
        normal /= np.linalg.norm(normal)
        centre = points.mean(axis=0)
        if normal @ (centre - inside) < 0.0:
            normal = -normal
        if normal @ (self.camera.position - centre) > 0.0:
            self.flat(points, shade(base, normal, self.light, tone), edged=edged)

    def flat(self, points: F64, color: Rgb, *, edged: bool = False) -> None:
        outline = self.camera.outline(points)
        if outline is None:
            return
        self.layer.polygon(outline, color)
        if edged:
            self.layer.stroke(np.concatenate([outline, outline[:1]]), style.INK, style.OUTLINE_PX)

    def line(self, points: F64, color: Rgb, width_px: float) -> None:
        screen, depth = self.camera.project(points)
        if float(depth.min()) > self.camera.near:
            self.layer.stroke(screen, color, width_px)

    def lit(self, base: Rgb) -> Rgb:
        """Colour of an edge that catches the sun."""
        gain = style.RIM_GAIN * self.light.sunshine
        sun = self.light.sun
        return (0.4 * base[0] + gain * sun[0], 0.4 * base[1] + gain * sun[1], 0.4 * base[2] + gain * sun[2])
