"""Typed model of the shared scene spec (`shared/scene.json`, `shared/timeline.json`)."""

from dataclasses import dataclass
from enum import StrEnum

type Vec3 = tuple[float, float, float]
type Rgb = tuple[float, float, float]


class TreeKind(StrEnum):
    PINE = "pine"
    BROADLEAF = "broadleaf"


@dataclass(frozen=True, slots=True)
class Output:
    width: int
    height: int
    fps: int
    frames: int
    preview_width: int
    preview_height: int


@dataclass(frozen=True, slots=True)
class Palette:
    """Every colour the shared spec defines, as 0..1 sRGB."""

    sun: Rgb
    sky_top: Rgb
    sky_horizon: Rgb
    sun_glow: Rgb
    fog: Rgb
    forest_floor: Rgb
    moss: Rgb
    path: Rgb
    rail: Rgb
    sleeper: Rgb
    smoke_lit: Rgb
    smoke_shadow: Rgb


@dataclass(frozen=True, slots=True)
class Fog:
    """Mist density per metre at ground level, thinning as exp(-height / height_falloff)."""

    density: float
    height_falloff: float


@dataclass(frozen=True, slots=True)
class Track:
    """The dirt path and the rails; both run along the x axis, centred on z = 0."""

    path_half_width: float
    from_x: float
    to_x: float
    rail_z: tuple[float, ...]
    rail_height: float
    sleeper_spacing: float
    sleeper_size: Vec3


@dataclass(frozen=True, slots=True)
class Box:
    """An axis-aligned locomotive part; x is relative to the locomotive front."""

    x_from: float
    x_to: float
    y_from: float
    y_to: float
    width: float
    color: Rgb


@dataclass(frozen=True, slots=True)
class Boiler:
    """Cylinder along x; the smokebox door closes its front end."""

    radius: float
    x_from: float
    x_to: float
    center_height: float
    color: Rgb
    door_radius: float
    door_color: Rgb


@dataclass(frozen=True, slots=True)
class Chimney:
    x: float
    base_height: float
    top_height: float
    radius: float
    top_radius: float
    color: Rgb


@dataclass(frozen=True, slots=True)
class Dome:
    x: float
    radius: float
    color: Rgb


@dataclass(frozen=True, slots=True)
class Cab:
    body: Box
    roof_color: Rgb
    window_glow: Rgb


@dataclass(frozen=True, slots=True)
class Wheels:
    """Drive wheels: one at every (x, z) combination."""

    xs: tuple[float, ...]
    radius: float
    zs: tuple[float, ...]
    color: Rgb
    rim: Rgb


@dataclass(frozen=True, slots=True)
class Cowcatcher:
    x_from: float
    x_to: float
    height_to: float
    color: Rgb


@dataclass(frozen=True, slots=True)
class Headlamp:
    x: float
    height: float
    color: Rgb


@dataclass(frozen=True, slots=True)
class Locomotive:
    speed: float
    boiler: Boiler
    chimney: Chimney
    dome: Dome
    cab: Cab
    footplate: Box
    wheels: Wheels
    cowcatcher: Cowcatcher
    headlamp: Headlamp


@dataclass(frozen=True, slots=True)
class SmokeSpec:
    emit_interval: float
    emit_from: float
    emit_to: float
    lifetime: float


@dataclass(frozen=True, slots=True)
class Tree:
    """One tree; `seed` is its stable identity for brushwork randomness."""

    seed: int
    kind: TreeKind
    x: float
    z: float
    height: float
    trunk_radius: float
    canopy_radius: float
    tint: float


@dataclass(frozen=True, slots=True)
class Fern:
    x: float
    z: float
    size: float
    tint: float


@dataclass(frozen=True, slots=True)
class Grade:
    """Fade windows as (start, end) seconds, and vignette strength."""

    fade_in: tuple[float, float]
    fade_out: tuple[float, float]
    vignette: float


@dataclass(frozen=True, slots=True)
class FrameState:
    index: int
    cam_pos: Vec3
    cam_target: Vec3
    loco_front_x: float
    wheel_angle: float


@dataclass(frozen=True, slots=True)
class Scene:
    output: Output
    vertical_fov_deg: float
    near: float
    sun_direction: Vec3
    palette: Palette
    fog: Fog
    track: Track
    locomotive: Locomotive
    smoke: SmokeSpec
    trees: tuple[Tree, ...]
    framing: tuple[Tree, ...]
    ferns: tuple[Fern, ...]
    grade: Grade
    frames: tuple[FrameState, ...]
