"""The shared pinhole camera: vertical FOV, look-at, up = +Y, no roll."""

import math
from dataclasses import dataclass
from typing import Final

import numpy as np

from painterly.fields import F32, F64
from painterly.spec import Vec3

_WORLD_UP: Final = (0.0, 1.0, 0.0)
_MIN_DEPTH: Final = 1e-6
_MIN_CORNERS: Final = 3


def clip_halfspace(polygon: F64, normal: F64, offset: float) -> F64:
    """Keep the part of a 3D polygon where `point @ normal >= offset` (Sutherland-Hodgman)."""
    side = polygon @ normal - offset
    inside = side >= 0.0
    if bool(inside.all()):
        return polygon
    if not bool(inside.any()):
        return polygon[:0]
    kept: list[F64] = []
    count = len(polygon)
    for here in range(count):
        there = (here + 1) % count
        if inside[here]:
            kept.append(polygon[here])
        if inside[here] != inside[there]:
            cut = side[here] / (side[here] - side[there])
            kept.append(polygon[here] + cut * (polygon[there] - polygon[here]))
    return np.array(kept)


@dataclass(frozen=True, slots=True, eq=False)
class Rays:
    """Ray directions with unit depth along the camera's forward axis."""

    dx: F32
    dy: F32
    dz: F32

    @property
    def length(self) -> F32:
        return np.sqrt(self.dx * self.dx + self.dy * self.dy + self.dz * self.dz)


@dataclass(frozen=True, slots=True, eq=False)
class Camera:
    """Pinhole camera of one frame at one output size, in pixels."""

    position: F64
    right: F64
    up: F64
    forward: F64
    focal: float
    width: int
    height: int
    near: float

    @staticmethod
    def look_at(position: Vec3, target: Vec3, vertical_fov_deg: float, size: tuple[int, int], near: float) -> "Camera":
        eye = np.array(position, dtype=np.float64)
        forward = np.array(target, dtype=np.float64) - eye
        forward /= np.linalg.norm(forward)
        right = np.cross(forward, np.array(_WORLD_UP))
        right /= np.linalg.norm(right)
        up = np.cross(right, forward)
        focal = (size[1] / 2.0) / math.tan(math.radians(vertical_fov_deg) / 2.0)
        return Camera(eye, right, up, forward, focal, size[0], size[1], near)

    def project(self, points: F64) -> tuple[F64, F64]:
        """Screen xy (N, 2) and depth (N,) of world points; depth is not clipped here."""
        rel = points - self.position
        depth = rel @ self.forward
        safe = np.maximum(depth, _MIN_DEPTH)
        x = self.width / 2.0 + self.focal * (rel @ self.right) / safe
        y = self.height / 2.0 - self.focal * (rel @ self.up) / safe
        return np.stack([x, y], axis=-1), depth

    def outline(self, polygon: F64, min_depth: float | None = None) -> F64 | None:
        """Screen polygon after clipping against the near plane; None when nothing is in front."""
        limit = self.near if min_depth is None else min_depth
        clipped = clip_halfspace(polygon, self.forward, float(self.position @ self.forward) + limit)
        if len(clipped) < _MIN_CORNERS:
            return None
        return self.project(clipped)[0]

    def vanishing_point(self, direction: F64) -> tuple[float, float]:
        """Where lines parallel to `direction` converge on screen (it must point ahead)."""
        depth = float(direction @ self.forward)
        x = self.width / 2.0 + self.focal * float(direction @ self.right) / depth
        y = self.height / 2.0 - self.focal * float(direction @ self.up) / depth
        return (x, y)

    def rays(self, xs: F64, ys: F64) -> Rays:
        """Ray directions through pixel-centre coordinates `xs` (W,) and `ys` (H,), as (H, W) arrays."""
        across = ((xs - self.width / 2.0) / self.focal)[None, :]
        upward = (-(ys - self.height / 2.0) / self.focal)[:, None]
        parts = [
            (self.forward[axis] + across * self.right[axis] + upward * self.up[axis]).astype(np.float32)
            for axis in range(3)
        ]
        return Rays(parts[0], parts[1], parts[2])

    def meet_wall(self, rays: Rays, z: float) -> tuple[F32, F32, F32]:
        """World x, world y and distance where each ray crosses the vertical plane at `z`."""
        reach = np.float32(z - self.position[2]) / rays.dz
        x = np.float32(self.position[0]) + reach * rays.dx
        y = np.float32(self.position[1]) + reach * rays.dy
        return x, y, reach * rays.length

    def meet_ground(self, rays: Rays) -> tuple[F32, F32, F32]:
        """World x, world z and distance where each downward ray lands on y = 0."""
        reach = np.float32(self.position[1]) / -rays.dy
        x = np.float32(self.position[0]) + reach * rays.dx
        z = np.float32(self.position[2]) + reach * rays.dz
        return x, z, reach * rays.length
