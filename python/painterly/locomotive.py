"""The locomotive: the spec's parts as shaded solids, drawn back to front for a camera on the +z side."""

import math
from collections.abc import Sequence
from typing import Final

import numpy as np

from painterly import style
from painterly.camera import Camera
from painterly.canvas import Lamp
from painterly.fields import F64
from painterly.gouache import Brush, shade
from painterly.running_gear import WheelPose, paint_rod, paint_wheel
from painterly.solids import BACK, FRONT, NEAR, Cuboid, Span, barrel, box, disc_x, lathe
from painterly.spec import Box, FrameState, Locomotive, Rgb

_TOWARD_CAMERA: Final = np.array([0.0, 0.0, 1.0])
_PANE_GAP_M: Final = 0.004


def _span(front: float, a: float, b: float) -> Span:
    return (front + min(a, b), front + max(a, b))


def _solid(brush: Brush, faces: Sequence[F64], base: Rgb, *, edged: bool = True) -> None:
    inside = np.mean([face.mean(axis=0) for face in faces], axis=0)
    for face in faces:
        brush.face(face, inside, base, edged=edged)


def _deck(brush: Brush, deck: Box, front: float) -> None:
    x = _span(front, deck.x_from, deck.x_to)
    half = deck.width / 2.0
    _solid(brush, box(x, (deck.y_from, deck.y_to), (-half, half)), deck.color)
    brush.line(np.array([[x[0], deck.y_to, half], [x[1], deck.y_to, half]]), brush.lit(deck.color), style.RIM_PX)


def _cowcatcher(brush: Brush, loco: Locomotive, front: float) -> None:
    cow = loco.cowcatcher
    half = loco.footplate.width / 2.0
    back, tip = _span(front, cow.x_from, cow.x_to)
    nose = half * style.COW_NOSE
    low = style.COW_CLEARANCE_M
    top_far, top_near = np.array([back, cow.height_to, -half]), np.array([back, cow.height_to, half])
    tip_far, tip_near = np.array([tip, low, -nose]), np.array([tip, low, nose])
    inside = np.array([back + 0.25 * (tip - back), 0.4 * cow.height_to, 0.0])
    brush.face(np.array([top_near, [back, low, half], tip_near]), inside, cow.color, edged=True)
    brush.face(np.array([top_far, top_near, tip_near, tip_far]), inside, cow.color, edged=True)
    if brush.camera.position[0] > back:
        for share in np.linspace(0.0, 1.0, style.COW_SLATS).tolist():
            slat = np.array([top_far + share * (top_near - top_far), tip_far + share * (tip_near - tip_far)])
            brush.line(slat, style.INK, style.OUTLINE_PX)


def _boiler(brush: Brush, loco: Locomotive, front: float) -> None:
    boiler = loco.boiler
    x = _span(front, boiler.x_from, boiler.x_to)
    height, radius = boiler.center_height, boiler.radius
    axis = np.array([0.5 * (x[0] + x[1]), height, 0.0])
    for facet in barrel(x, height, radius, style.BARREL_SIDES):
        brush.face(facet, axis, boiler.color)
    brush.face(disc_x(x[1], height, radius, 24), axis, boiler.color, tone=0.8, edged=True)
    brush.face(disc_x(x[1] + 0.01, height, boiler.door_radius, 22), axis, boiler.door_color, edged=True)
    brush.face(disc_x(x[1] + 0.02, height, 0.07, 8), axis, style.STEEL)
    sweep = np.linspace(0.05, math.pi - 0.05, 12)
    for share in style.BOILER_BANDS:
        at = np.full(len(sweep), x[0] + share * (x[1] - x[0]))
        band = np.stack([at, height + radius * np.cos(sweep), radius * np.sin(sweep)], axis=1)
        brush.line(band, style.INK, style.OUTLINE_PX)
    crest = math.radians(style.CREST_DEG)
    top = (height + radius * math.cos(crest), radius * math.sin(crest))
    brush.line(np.array([[x[0], *top], [x[1], *top]]), brush.lit(boiler.color), style.RIM_PX)


def _dome(brush: Brush, loco: Locomotive, front: float) -> None:
    dome = loco.dome
    seat = np.array([[front + dome.x, loco.boiler.center_height + loco.boiler.radius, 0.0]])
    screen, depth = brush.camera.project(seat)
    if float(depth[0]) <= brush.camera.near:
        return
    cx, cy = float(screen[0, 0]), float(screen[0, 1])
    radius = dome.radius * brush.camera.focal / float(depth[0])
    arc = np.linspace(0.0, math.pi, 20)
    cap = np.stack([cx + radius * np.cos(arc), cy - radius * np.sin(arc)], axis=1)
    brush.layer.polygon(cap, shade(dome.color, _TOWARD_CAMERA, brush.light))
    sunny = np.radians(np.linspace(100.0, 172.0, 10))
    outer = np.stack([cx + radius * np.cos(sunny), cy - radius * np.sin(sunny)], axis=1)
    inner = np.stack([cx + 0.7 * radius * np.cos(sunny), cy - 0.7 * radius * np.sin(sunny)], axis=1)
    brush.layer.polygon(np.concatenate([outer, inner[::-1]]), brush.lit(dome.color))
    brush.layer.stroke(cap, style.INK, style.OUTLINE_PX)


def _chimney(brush: Brush, loco: Locomotive, front: float) -> None:
    chimney = loco.chimney
    x = front + chimney.x
    lip = chimney.top_height
    heights = (chimney.base_height, lip - style.CHIMNEY_FLARE_M, lip - style.CHIMNEY_LIP_M, lip)
    radii = (chimney.radius, chimney.radius, chimney.top_radius, chimney.top_radius)
    _solid(brush, lathe(x, heights, radii, 16), chimney.color, edged=False)
    edge = [[x - radius, height, 0.02] for height, radius in zip(heights, radii, strict=True)]
    brush.line(np.array(edge), brush.lit(chimney.color), style.RIM_PX)


def _headlamp(brush: Brush, loco: Locomotive, front: float) -> None:
    lamp = loco.headlamp
    size = style.LAMP_SIZE_M
    x = (front + lamp.x - 2.2 * size, front + lamp.x)
    _solid(brush, box(x, (lamp.height - size, lamp.height + size), (-size, size)), loco.chimney.color)
    if brush.camera.position[0] > x[1]:
        brush.flat(disc_x(x[1] + 0.005, lamp.height, 0.8 * size, 12), lamp.color)


def _cab(brush: Brush, loco: Locomotive, front: float, *, facing_forward: bool) -> None:
    """Paint the cab's front wall alone (it sits behind the boiler), or everything else."""
    body = loco.cab.body
    x = _span(front, body.x_from, body.x_to)
    half = body.width / 2.0
    y = (max(body.y_from, loco.footplate.y_to), body.y_to - style.ROOF_THICK_M)
    faces = box(x, y, (-half, half))
    inside = np.array([0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.0])
    if facing_forward:
        brush.face(faces[FRONT], inside, body.color, edged=True)
        return
    brush.face(faces[BACK], inside, body.color, edged=True)
    brush.face(faces[NEAR], inside, body.color, edged=True)
    tall = body.y_to - body.y_from
    low, high = body.y_from + style.WINDOW_SPAN[0] * tall, body.y_from + style.WINDOW_SPAN[1] * tall
    left, right = x[0] + style.WINDOW_INSET_M, x[1] - style.WINDOW_INSET_M
    pane = half + _PANE_GAP_M
    side = np.array([[left, low, pane], [right, low, pane], [right, high, pane], [left, high, pane]])
    brush.flat(side, loco.cab.window_glow, edged=True)
    middle = 0.5 * (left + right)
    brush.line(np.array([[middle, low, pane], [middle, high, pane]]), style.INK, style.OUTLINE_PX)
    if brush.camera.position[0] < x[0]:
        rear, reach = x[0] - _PANE_GAP_M, 0.55 * half
        back = np.array([[rear, low, -reach], [rear, low, reach], [rear, high, reach], [rear, high, -reach]])
        brush.flat(back, loco.cab.window_glow, edged=True)
    over = style.ROOF_OVERHANG_M
    _solid(brush, box((x[0] - over, x[1] + over), (y[1], body.y_to), (-half - over, half + over)), loco.cab.roof_color)
    eave = np.array([[x[0] - over, body.y_to, half + over], [x[1] + over, body.y_to, half + over]])
    brush.line(eave, brush.lit(loco.cab.roof_color), style.RIM_PX)


def paint_locomotive(brush: Brush, loco: Locomotive, state: FrameState) -> None:
    """Paint every part in an order that holds for any camera on the +z side of the track."""
    front = state.loco_front_x
    spin = -state.wheel_angle
    wheels = loco.wheels
    far_z, near_z = min(wheels.zs), max(wheels.zs)
    for x in wheels.xs:
        paint_wheel(brush, wheels, WheelPose((front + x, far_z), spin, tone=style.FAR_WHEEL_TONE))
    _cab(brush, loco, front, facing_forward=True)
    for x in wheels.xs:
        paint_wheel(brush, wheels, WheelPose((front + x, near_z), spin))
    paint_rod(brush, wheels, (_span(front, min(wheels.xs), max(wheels.xs)), near_z), spin)
    _cowcatcher(brush, loco, front)
    _deck(brush, loco.footplate, front)
    _boiler(brush, loco, front)
    _dome(brush, loco, front)
    _chimney(brush, loco, front)
    _headlamp(brush, loco, front)
    for x in wheels.xs:
        paint_wheel(brush, wheels, WheelPose((front + x, near_z), spin, above=loco.footplate.y_to))
    _cab(brush, loco, front, facing_forward=False)


def shadow_boxes(loco: Locomotive, front: float) -> list[Cuboid]:
    """Boxes that stand in for the locomotive when it throws its shadow on the ground."""
    deck, cab, boiler, chimney = loco.footplate, loco.cab.body, loco.boiler, loco.chimney
    return [
        (_span(front, deck.x_from, deck.x_to), (0.0, deck.y_to), (-deck.width / 2.0, deck.width / 2.0)),
        (
            _span(front, boiler.x_from, boiler.x_to),
            (deck.y_to, boiler.center_height + boiler.radius),
            (-boiler.radius, boiler.radius),
        ),
        (_span(front, cab.x_from, cab.x_to), (deck.y_to, cab.y_to), (-cab.width / 2.0, cab.width / 2.0)),
        (
            _span(front, chimney.x - chimney.radius, chimney.x + chimney.radius),
            (chimney.base_height, chimney.top_height),
            (-chimney.radius, chimney.radius),
        ),
    ]


def lamps(camera: Camera, loco: Locomotive, front: float) -> list[Lamp]:
    """Glows of the headlamp and the cab window, as screen-space lamps."""
    lamp, body = loco.headlamp, loco.cab.body
    middle = 0.5 * (style.WINDOW_SPAN[0] + style.WINDOW_SPAN[1])
    window = [
        front + 0.5 * (body.x_from + body.x_to),
        body.y_from + middle * (body.y_to - body.y_from),
        body.width / 2.0,
    ]
    screen, depth = camera.project(np.array([[front + lamp.x, lamp.height, 0.0], window]))
    if float(depth.min()) <= camera.near:
        return []
    ahead = camera.position[0] > front + lamp.x
    spots = screen.tolist()
    return [
        Lamp(
            (spots[0][0], spots[0][1]),
            style.LAMP_GLOW_M * camera.focal / float(depth[0]),
            lamp.color,
            style.LAMP_GLOW[1] if ahead else style.LAMP_GLOW[0],
        ),
        Lamp(
            (spots[1][0], spots[1][1]),
            style.WINDOW_GLOW_M * camera.focal / float(depth[1]),
            loco.cab.window_glow,
            style.WINDOW_GLOW,
        ),
    ]
