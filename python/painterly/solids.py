"""World-space faces of simple solids, each an (N, 3) polygon."""

import itertools
import math
from collections.abc import Sequence
from typing import Final

import numpy as np

from painterly.fields import F64

type Span = tuple[float, float]
type Cuboid = tuple[Span, Span, Span]

FAR: Final = 0
NEAR: Final = 1
BOTTOM: Final = 2
TOP: Final = 3
BACK: Final = 4
FRONT: Final = 5


def box(x: Span, y: Span, z: Span) -> list[F64]:
    """Faces of an axis-aligned box, indexed by FAR/NEAR (z), BOTTOM/TOP (y) and BACK/FRONT (x)."""
    corners = np.array([[x[i], y[j], z[k]] for k in (0, 1) for j in (0, 1) for i in (0, 1)])
    return [
        corners[[0, 1, 3, 2]],
        corners[[4, 5, 7, 6]],
        corners[[0, 1, 5, 4]],
        corners[[2, 3, 7, 6]],
        corners[[0, 2, 6, 4]],
        corners[[1, 3, 7, 5]],
    ]


def barrel(x: Span, axis_y: float, radius: float, sides: int) -> list[F64]:
    """Side facets of a cylinder lying along x, its axis at height `axis_y` over z = 0."""
    turn = np.linspace(0.0, math.tau, sides + 1)
    ys = axis_y + radius * np.cos(turn)
    zs = radius * np.sin(turn)
    return [
        np.array(
            [[x[0], ys[i], zs[i]], [x[1], ys[i], zs[i]], [x[1], ys[i + 1], zs[i + 1]], [x[0], ys[i + 1], zs[i + 1]]]
        )
        for i in range(sides)
    ]


def disc_x(x: float, axis_y: float, radius: float, sides: int) -> F64:
    """Disc in the plane x = const, centred at height `axis_y` over z = 0."""
    turn = np.linspace(0.0, math.tau, sides, endpoint=False)
    return np.stack([np.full(sides, x), axis_y + radius * np.cos(turn), radius * np.sin(turn)], axis=1)


def disc_z(centre: Span, z: float, radius: float, sides: int) -> F64:
    """Disc in the plane z = const, centred at (x, y) = `centre`."""
    return arc_z(centre, z, radius, (0.0, math.tau * (1.0 - 1.0 / sides)), sides)


def arc_z(centre: Span, z: float, radius: float, sweep: Span, points: int) -> F64:
    """Points on a circle in the plane z = const, from angle sweep[0] to sweep[1] (radians, +x toward +y)."""
    turn = np.linspace(sweep[0], sweep[1], points)
    return np.stack([centre[0] + radius * np.cos(turn), centre[1] + radius * np.sin(turn), np.full(points, z)], axis=1)


def lathe(axis_x: float, heights: Sequence[float], radii: Sequence[float], sides: int) -> list[F64]:
    """Side facets of a body of revolution around the vertical axis through (axis_x, z = 0)."""
    turn = np.linspace(0.0, math.tau, sides + 1)
    cos, sin = np.cos(turn), np.sin(turn)
    rings = zip(itertools.pairwise(heights), itertools.pairwise(radii), strict=True)
    return [
        np.array(
            [
                [axis_x + low_r * cos[i], low, low_r * sin[i]],
                [axis_x + low_r * cos[i + 1], low, low_r * sin[i + 1]],
                [axis_x + high_r * cos[i + 1], high, high_r * sin[i + 1]],
                [axis_x + high_r * cos[i], high, high_r * sin[i]],
            ]
        )
        for (low, high), (low_r, high_r) in rings
        for i in range(sides)
    ]
