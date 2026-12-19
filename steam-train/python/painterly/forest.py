"""Where the plants stand: depth bands of background trees, ferns on both sides of the path, framing trunks."""

import bisect
from collections.abc import Sequence
from dataclasses import dataclass

import numpy as np

from painterly import style
from painterly.brushwork import Brushwork, stamp
from painterly.camera import Camera
from painterly.canvas import VectorLayer
from painterly.fields import F64
from painterly.flora import paint_fern, paint_tree
from painterly.spec import Scene

type Spot = tuple[float, float, Brushwork]


@dataclass(frozen=True, slots=True, eq=False)
class Planting:
    """Brushwork rooted at world positions (x, z), ordered far to near."""

    xs: F64
    zs: F64
    arts: tuple[Brushwork, ...]


@dataclass(frozen=True, slots=True, eq=False)
class Forest:
    """`bands` holds the background trees split at `style.BAND_EDGES_Z`, far to near."""

    bands: tuple[Planting, ...]
    far_ferns: Planting
    near_ferns: Planting
    framing: tuple[Planting, ...]


def _planting(spots: Sequence[Spot]) -> Planting:
    ordered = sorted(spots, key=lambda spot: spot[1])
    return Planting(
        np.array([spot[0] for spot in ordered]),
        np.array([spot[1] for spot in ordered]),
        tuple(spot[2] for spot in ordered),
    )


def plant(scene: Scene) -> Forest:
    banded: list[list[Spot]] = [[] for _ in range(len(style.BAND_EDGES_Z) + 1)]
    for tree in scene.trees:
        banded[bisect.bisect_right(style.BAND_EDGES_Z, tree.z)].append((tree.x, tree.z, paint_tree(tree)))
    ferns = [(fern.x, fern.z, paint_fern(fern, serial)) for serial, fern in enumerate(scene.ferns)]
    return Forest(
        bands=tuple(_planting(band) for band in banded),
        far_ferns=_planting([spot for spot in ferns if spot[1] < 0.0]),
        near_ferns=_planting([spot for spot in ferns if spot[1] >= 0.0]),
        framing=tuple(_planting([(tree.x, tree.z, paint_tree(tree, style.BARK_FURROWS))]) for tree in scene.framing),
    )


def paint(layer: VectorLayer, camera: Camera, planting: Planting) -> None:
    """Stamp every plant that is in front of the camera and on screen, as an upright billboard."""
    if not planting.arts:
        return
    eye = float(camera.position[1])
    anchors = np.stack([planting.xs, np.full_like(planting.xs, eye), planting.zs], axis=1)
    screen, depth = camera.project(anchors)
    for art, (x, y), distance in zip(planting.arts, screen.tolist(), depth.tolist(), strict=True):
        if distance < style.NEAREST_BILLBOARD_M:
            continue
        scale = camera.focal / distance
        if x + art.reach * scale < 0.0 or x - art.reach * scale > camera.width:
            continue
        stamp(layer, art, (x, y + eye * scale), scale)
