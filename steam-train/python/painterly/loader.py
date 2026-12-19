"""Parse the shared JSON spec into the typed model in `spec`."""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Final, final

from painterly import spec
from painterly.spec import Rgb, Vec3

type Json = dict[str, Json] | list[Json] | str | int | float | bool | None

SHARED_DIR: Final = Path(__file__).resolve().parents[2] / "shared"
_HEX_LENGTH: Final = 7
_VEC3_LENGTH: Final = 3
_PAIR_LENGTH: Final = 2
_FRAMING_SEED_BASE: Final = 1000


@final
class SpecError(Exception):
    """The shared spec does not have the shape this renderer was written against."""

    def __init__(self, path: str, expected: str) -> None:
        super().__init__(f"shared spec: {path} should be {expected}")
        self.path = path
        self.expected = expected


@dataclass(frozen=True, slots=True)
class Node:
    """A JSON value plus where it sits in the document, for error messages."""

    value: Json
    path: str

    def at(self, key: str) -> "Node":
        where = f"{self.path}.{key}"
        if not isinstance(self.value, dict) or key not in self.value:
            raise SpecError(where, "present")
        return Node(self.value[key], where)

    def num(self) -> float:
        if isinstance(self.value, bool) or not isinstance(self.value, int | float):
            raise SpecError(self.path, "a number")
        return float(self.value)

    def whole(self) -> int:
        value = self.num()
        if not value.is_integer():
            raise SpecError(self.path, "a whole number")
        return int(value)

    def text(self) -> str:
        if not isinstance(self.value, str):
            raise SpecError(self.path, "a string")
        return self.value

    def each(self) -> list["Node"]:
        if not isinstance(self.value, list):
            raise SpecError(self.path, "an array")
        return [Node(item, f"{self.path}[{i}]") for i, item in enumerate(self.value)]

    def nums(self) -> tuple[float, ...]:
        return tuple(item.num() for item in self.each())

    def pair(self) -> tuple[float, float]:
        values = self.nums()
        if len(values) != _PAIR_LENGTH:
            raise SpecError(self.path, "two numbers")
        return (values[0], values[1])

    def vec3(self) -> Vec3:
        values = self.nums()
        if len(values) != _VEC3_LENGTH:
            raise SpecError(self.path, "three numbers")
        return (values[0], values[1], values[2])

    def rgb(self) -> Rgb:
        """A `#rrggbb` colour as 0..1 floats."""
        raw = self.text()
        if len(raw) != _HEX_LENGTH or not raw.startswith("#"):
            raise SpecError(self.path, "a #rrggbb colour")
        try:
            packed = int(raw[1:], 16)
        except ValueError:
            raise SpecError(self.path, "a #rrggbb colour") from None
        return ((packed >> 16) / 255.0, ((packed >> 8) & 255) / 255.0, (packed & 255) / 255.0)


def _read(path: Path) -> Node:
    with path.open(encoding="utf-8") as handle:
        document: Json = json.load(handle)
    return Node(document, path.name)


def _palette(root: Node) -> spec.Palette:
    sky, ground, rails, smoke = root.at("sky"), root.at("ground"), root.at("rails"), root.at("smoke")
    return spec.Palette(
        sun=root.at("sun").at("color").rgb(),
        sky_top=sky.at("top").rgb(),
        sky_horizon=sky.at("horizon").rgb(),
        sun_glow=sky.at("sun_glow").rgb(),
        fog=root.at("fog").at("color").rgb(),
        forest_floor=ground.at("forest_floor").rgb(),
        moss=ground.at("moss").rgb(),
        path=root.at("path").at("color").rgb(),
        rail=rails.at("color").rgb(),
        sleeper=rails.at("sleeper_color").rgb(),
        smoke_lit=smoke.at("lit_color").rgb(),
        smoke_shadow=smoke.at("shadow_color").rgb(),
    )


def _track(root: Node) -> spec.Track:
    path, rails = root.at("path"), root.at("rails")
    return spec.Track(
        path_half_width=path.at("width_m").num() / 2.0,
        from_x=path.at("from_x").num(),
        to_x=path.at("to_x").num(),
        rail_z=rails.at("rail_z").nums(),
        rail_height=rails.at("rail_height_m").num(),
        sleeper_spacing=rails.at("sleeper_spacing_m").num(),
        sleeper_size=rails.at("sleeper_size_m").vec3(),
    )


def _box(node: Node) -> spec.Box:
    return spec.Box(
        x_from=node.at("x_from").num(),
        x_to=node.at("x_to").num(),
        y_from=node.at("height_from").num(),
        y_to=node.at("height_to").num(),
        width=node.at("width").num(),
        color=node.at("color").rgb(),
    )


def _locomotive(node: Node) -> spec.Locomotive:
    parts = node.at("parts")
    boiler, door, chimney = parts.at("boiler"), parts.at("smokebox_door"), parts.at("chimney")
    dome, cab, wheels = parts.at("steam_dome"), parts.at("cab"), parts.at("drive_wheels")
    cow, lamp = parts.at("cowcatcher"), parts.at("headlamp")
    return spec.Locomotive(
        speed=node.at("speed_mps").num(),
        boiler=spec.Boiler(
            radius=boiler.at("radius").num(),
            x_from=boiler.at("x_from").num(),
            x_to=boiler.at("x_to").num(),
            center_height=boiler.at("center_height").num(),
            color=boiler.at("color").rgb(),
            door_radius=door.at("radius").num(),
            door_color=door.at("color").rgb(),
        ),
        chimney=spec.Chimney(
            x=chimney.at("x").num(),
            base_height=chimney.at("base_height").num(),
            top_height=chimney.at("top_height").num(),
            radius=chimney.at("radius").num(),
            top_radius=chimney.at("top_radius").num(),
            color=chimney.at("color").rgb(),
        ),
        dome=spec.Dome(dome.at("x").num(), dome.at("radius").num(), dome.at("color").rgb()),
        cab=spec.Cab(_box(cab), cab.at("roof_color").rgb(), cab.at("window_glow").rgb()),
        footplate=_box(parts.at("footplate")),
        wheels=spec.Wheels(
            xs=wheels.at("x").nums(),
            radius=wheels.at("radius").num(),
            zs=wheels.at("z").nums(),
            color=wheels.at("color").rgb(),
            rim=wheels.at("rim").rgb(),
        ),
        cowcatcher=spec.Cowcatcher(
            cow.at("x_from").num(), cow.at("x_to").num(), cow.at("height_to").num(), cow.at("color").rgb()
        ),
        headlamp=spec.Headlamp(lamp.at("x").num(), lamp.at("height").num(), lamp.at("color").rgb()),
    )


def _tree(node: Node, seed: int) -> spec.Tree:
    kind = node.at("kind")
    try:
        species = spec.TreeKind(kind.text())
    except ValueError:
        raise SpecError(kind.path, "one of " + ", ".join(spec.TreeKind)) from None
    return spec.Tree(
        seed=seed,
        kind=species,
        x=node.at("x").num(),
        z=node.at("z").num(),
        height=node.at("height").num(),
        trunk_radius=node.at("trunk_radius").num(),
        canopy_radius=node.at("canopy_radius").num(),
        tint=node.at("tint").num(),
    )


def _frame(node: Node) -> spec.FrameState:
    return spec.FrameState(
        index=node.at("frame").whole(),
        cam_pos=node.at("cam_pos").vec3(),
        cam_target=node.at("cam_target").vec3(),
        loco_front_x=node.at("loco_front_x").num(),
        wheel_angle=node.at("wheel_angle_rad").num(),
    )


def load_scene(shared: Path = SHARED_DIR) -> spec.Scene:
    """Read `scene.json` and `timeline.json` from the shared folder."""
    root = _read(shared / "scene.json")
    output, camera, trees = root.at("output"), root.at("camera"), root.at("trees")
    smoke, grade, fog = root.at("smoke"), root.at("grade"), root.at("fog")
    return spec.Scene(
        output=spec.Output(
            width=output.at("width").whole(),
            height=output.at("height").whole(),
            fps=output.at("fps").whole(),
            frames=output.at("frames").whole(),
            preview_width=output.at("preview").at("width").whole(),
            preview_height=output.at("preview").at("height").whole(),
        ),
        vertical_fov_deg=camera.at("vertical_fov_deg").num(),
        near=camera.at("near").num(),
        sun_direction=root.at("sun").at("direction_to_sun").vec3(),
        palette=_palette(root),
        fog=spec.Fog(fog.at("density_per_m").num(), fog.at("height_falloff_m").num()),
        track=_track(root),
        locomotive=_locomotive(root.at("locomotive")),
        smoke=spec.SmokeSpec(
            emit_interval=smoke.at("emit_interval_s").num(),
            emit_from=smoke.at("emit_from_t").num(),
            emit_to=smoke.at("emit_to_t").num(),
            lifetime=smoke.at("lifetime_s").num(),
        ),
        trees=tuple(_tree(node, node.at("id").whole()) for node in trees.at("background").each()),
        framing=tuple(
            _tree(node, _FRAMING_SEED_BASE + i) for i, node in enumerate(trees.at("foreground_framing").each())
        ),
        ferns=tuple(
            spec.Fern(node.at("x").num(), node.at("z").num(), node.at("size").num(), node.at("tint").num())
            for node in trees.at("ferns").each()
        ),
        grade=spec.Grade(grade.at("fade_in_s").pair(), grade.at("fade_out_s").pair(), grade.at("vignette").num()),
        frames=tuple(_frame(node) for node in _read(shared / "timeline.json").at("frames").each()),
    )
