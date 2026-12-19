"""Sleepers and rails in their unlit colours; the ground pass lights them with everything else."""

import math

import numpy as np

from painterly import style
from painterly.camera import Camera
from painterly.canvas import VectorLayer
from painterly.fields import F64
from painterly.solids import BACK, FRONT, NEAR, TOP, box
from painterly.spec import Rgb, Scene


def _toned(color: Rgb, value: float) -> Rgb:
    return (color[0] * value, color[1] * value, color[2] * value)


def _face(layer: VectorLayer, camera: Camera, face: F64, color: Rgb) -> None:
    outline = camera.outline(face, style.GROUND_CLIP_M)
    if outline is not None:
        layer.polygon(outline, color)


def paint_track(layer: VectorLayer, camera: Camera, scene: Scene) -> None:
    track, palette = scene.track, scene.palette
    length, rise, span = track.sleeper_size
    serials = np.arange(math.ceil(track.from_x / track.sleeper_spacing), track.to_x / track.sleeper_spacing + 1.0)
    centres = np.stack([serials * track.sleeper_spacing, np.zeros(len(serials)), np.zeros(len(serials))], axis=1)
    screen, depth = camera.project(centres)
    margin = style.SLEEPER_MARGIN_PX * layer.surface.scale
    seen = (depth > style.GROUND_CLIP_M) & (screen[:, 0] > -margin) & (screen[:, 0] < camera.width + margin)
    for serial in serials[seen].tolist():
        x = serial * track.sleeper_spacing
        tone = style.SLEEPER_TONE[0] + style.SLEEPER_TONE[1] * ((int(serial) * 37) % 11) / 10.0
        faces = box((x - length / 2.0, x + length / 2.0), (0.0, rise), (-span / 2.0, span / 2.0))
        end = faces[FRONT] if camera.position[0] > x else faces[BACK]
        _face(layer, camera, end, _toned(palette.sleeper, tone * style.SLEEPER_END_TONE))
        _face(layer, camera, faces[NEAR], _toned(palette.sleeper, tone * style.SLEEPER_SIDE_TONE))
        _face(layer, camera, faces[TOP], _toned(palette.sleeper, tone))
    for z in sorted(track.rail_z):
        faces = box(
            (track.from_x, track.to_x), (0.0, track.rail_height), (z - style.RAIL_HALF_M, z + style.RAIL_HALF_M)
        )
        _face(layer, camera, faces[NEAR], _toned(palette.rail, style.RAIL_SIDE_TONE))
        _face(layer, camera, faces[TOP], style.RAIL_GLINT)
