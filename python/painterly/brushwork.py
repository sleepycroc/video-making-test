"""Brushwork: strokes painted once in an object's own metre space, then stamped onto a layer each frame."""

import itertools
import math
from dataclasses import dataclass

import numpy as np

from painterly import style
from painterly.canvas import Ink, VectorLayer, ink
from painterly.fields import F64
from painterly.spec import Rgb


@dataclass(frozen=True, slots=True, eq=False)
class Brushwork:
    """Strokes in metres (x right, y up, origin at the foot).

    Stroke i owns `points[starts[i]:starts[i + 1]]`; `reach` is the widest |x|, used for culling.
    """

    points: F64
    starts: tuple[int, ...]
    inks: tuple[Ink, ...]
    reach: float


class Easel:
    """Collects the strokes of one object while it is being painted."""

    def __init__(self) -> None:
        self._strokes: list[F64] = []
        self._inks: list[Ink] = []

    def dab(self, outline: F64, color: Rgb) -> None:
        self._strokes.append(outline)
        self._inks.append(ink(color))

    def finish(self) -> Brushwork:
        points = np.concatenate(self._strokes)
        starts = tuple(itertools.accumulate((len(stroke) for stroke in self._strokes), initial=0))
        return Brushwork(points, starts, tuple(self._inks), float(np.abs(points[:, 0]).max()))


def ribbon(spine: F64, half_width: F64) -> F64:
    """Outline of a stroke that follows `spine` (K, 2) with one half-width per spine point."""
    tangent = np.gradient(spine, axis=0)
    normal = np.stack([-tangent[:, 1], tangent[:, 0]], axis=1)
    normal /= np.linalg.norm(normal, axis=1, keepdims=True)
    offset = normal * half_width[:, None]
    return np.concatenate([spine + offset, (spine - offset)[::-1]])


def blob(centre: tuple[float, float], radius: float, rng: np.random.Generator, squash: float = 1.0) -> F64:
    """A wobbly round dab; `squash` flattens it vertically."""
    angle = np.linspace(0.0, math.tau, style.BLOB_CORNERS, endpoint=False) + rng.uniform(0.0, 1.0)
    reach = radius * (1.0 + style.BLOB_WOBBLE * rng.uniform(-1.0, 1.0, style.BLOB_CORNERS))
    return np.stack([centre[0] + reach * np.cos(angle), centre[1] + squash * reach * np.sin(angle)], axis=1)


def stamp(layer: VectorLayer, art: Brushwork, foot: tuple[float, float], scale: float) -> None:
    """Draw brushwork upright with its origin at screen point `foot`, at `scale` output pixels per metre."""
    zoom = layer.surface.supersample
    screen = np.empty_like(art.points)
    screen[:, 0] = (foot[0] + art.points[:, 0] * scale) * zoom
    screen[:, 1] = (foot[1] - art.points[:, 1] * scale) * zoom
    flat = screen.ravel().tolist()
    for (start, end), color in zip(itertools.pairwise(art.starts), art.inks, strict=True):
        layer.fill(flat[2 * start : 2 * end], color)
