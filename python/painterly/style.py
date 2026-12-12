"""Design tokens of the painterly look.

Colours the shared spec defines live in `spec.Palette`. This module adds only what a
gouache-and-watercolour painter needs on top: foliage pigments, brush sizes, wash
strengths and the art-directed sunbeams.

Units: `_PX` is pixels on the 1920x1080 reference frame, `_M` metres, `_DEG` degrees,
`_Z` a world z coordinate, `_PERIOD_M` the repeat length of a noise pattern. Anything
else is a 0..1 strength or a plain ratio.
"""

from typing import Final

from painterly.spec import Rgb

REFERENCE_WIDTH: Final = 1920
MASTER_SEED: Final = 20261212
FLORA_KEY: Final = 1
FERN_KEY: Final = 2
PAPER_KEY: Final = 3
CLOUD_KEY: Final = 4
FIBER_KEY: Final = 5
PUFF_KEY: Final = 6

LARGE_FRAME_WIDTH: Final = 1280
SUPERSAMPLE_SMALL: Final = 3
SUPERSAMPLE_LARGE: Final = 2
FIELD_STEP_SMALL: Final = 2
FIELD_STEP_LARGE: Final = 4
TILE_SIZE: Final = 256
CLOUD_ROUGHNESS: Final = 1.9
FIBER_ROUGHNESS: Final = 1.2
MIN_BLUR_PX: Final = 0.3

PINE_SHADE: Final[Rgb] = (0.075, 0.150, 0.135)
PINE_LIGHT: Final[Rgb] = (0.400, 0.440, 0.200)
LEAF_SHADE: Final[Rgb] = (0.140, 0.215, 0.105)
LEAF_LIGHT: Final[Rgb] = (0.520, 0.560, 0.230)
BARK_SHADE: Final[Rgb] = (0.130, 0.105, 0.095)
BARK_DEEP: Final[Rgb] = (0.070, 0.058, 0.055)
BARK_FURROW_LIGHT: Final[Rgb] = (0.210, 0.160, 0.120)
BARK_RIM: Final[Rgb] = (0.780, 0.600, 0.400)
FERN_SHADE: Final[Rgb] = (0.100, 0.185, 0.090)
FERN_LIGHT: Final[Rgb] = (0.400, 0.480, 0.190)
INK: Final[Rgb] = (0.070, 0.058, 0.060)
STEEL: Final[Rgb] = (0.560, 0.580, 0.620)
RAIL_GLINT: Final[Rgb] = (0.800, 0.820, 0.860)
TINT_VALUE: Final = 0.16
TINT_WARMTH: Final = 0.025

TRUNK_LEAN: Final = 0.012
PINE_CROWN_BASE: Final = (0.30, 0.42)
PINE_TIER_M: Final = 0.85
PINE_GAP_CHANCE: Final = 0.08
PINE_FAR_SIDE_LIGHT: Final = 0.3
PINE_DABS_PER_M: Final = 2.2
PINE_LIGHT_CHANCE: Final = 0.7
LEAF_CLUMPS: Final = 13
LEAF_DABS: Final = 9
LEAF_LIT_FROM: Final = 0.3
LEAF_LIGHT_CHANCE: Final = 0.65
BLOB_CORNERS: Final = 14
BLOB_WOBBLE: Final = 0.14
FERN_FRONDS: Final = (8, 14)
FERN_LIT_LEAN: Final = -0.15
FERN_LIT_CHANCE: Final = 0.5
FERN_LEAFLET: Final = 0.085
FERN_FOOT: Final = 0.7
BARK_STREAKS: Final = 5
BARK_FURROWS: Final = 80

BAND_EDGES_Z: Final = (-39.0, -33.0, -27.5, -22.0, -17.0, -12.5, -8.0)
TRACKSIDE_Z: Final = -3.0
FAR_Z: Final = -200.0
NEAR_RAIL_Z: Final = 0.9
FRONT_Z: Final = 7.0
NEAREST_BILLBOARD_M: Final = 0.8
BAND_BLUR_PX: Final = (1.4, 0.4)
POOL_PX: Final = 3.0
POOL: Final = 0.5
TREE_WASH: Final = (23.0, 0.40)
LOCO_DAPPLE: Final = (2.6, 0.30)

MIST_SHEETS: Final = (
    (0.34, 5.5, 0.10, 61.0),
    (0.32, 5.0, -0.08, 57.0),
    (0.30, 4.5, 0.12, 53.0),
    (0.28, 4.0, -0.10, 47.0),
    (0.26, 3.4, 0.14, 43.0),
    (0.24, 2.8, -0.12, 37.0),
    (0.22, 2.3, 0.16, 31.0),
    (0.22, 1.8, -0.14, 29.0),
)
FRONT_SHEET: Final = (1.2, 0.20, 0.75, 0.20, 19.0)
MIST_FLOOR: Final = 0.3
MIST_SQUASH: Final = 3.0
MIST_FOOT_M: Final = (-0.1, 0.5)

GLOW_TIGHT_DEG: Final = 18.0
GLOW_BROAD_DEG: Final = 45.0
GLOW_TIGHT_SHARE: Final = 0.6
HAZE_GLOW: Final = 0.85
SKY_TOP_DEG: Final = 24.0
SKY_GLOW_POWER: Final = 1.5
FOG_CEILING_M: Final = 60.0

BEAMS: Final = (
    (-21.0, -1.0, 1.3, 0.90),
    (-16.5, 1.5, 0.9, 0.70),
    (-12.0, -2.5, 1.6, 1.00),
    (-8.5, 0.6, 1.1, 0.85),
    (-4.0, -4.0, 1.9, 0.90),
    (-1.5, 1.0, 0.8, 0.70),
    (2.5, -1.5, 1.4, 1.00),
    (6.5, -5.0, 2.0, 0.80),
    (9.0, 0.8, 1.0, 0.80),
    (13.0, -2.0, 1.5, 0.90),
    (17.0, -6.0, 1.8, 0.70),
    (-25.0, -12.0, 2.2, 0.60),
    (-14.0, -15.0, 2.4, 0.70),
    (-6.0, -11.0, 1.8, 0.60),
    (4.0, -14.0, 2.5, 0.70),
    (12.0, -12.0, 2.0, 0.60),
    (20.0, -16.0, 2.6, 0.60),
    (-2.0, -22.0, 3.0, 0.50),
    (10.0, -24.0, 3.0, 0.50),
    (-18.0, -24.0, 3.0, 0.50),
    (24.0, -9.0, 1.8, 0.60),
)
CANOPY_M: Final = 15.0
SHAFT_GAIN: Final = 0.55
SHAFT_SOFT_PX: Final = 60.0
SHAFT_FADE_FROM: Final = 0.45
FRONT_SHAFT_GAIN: Final = 0.5
BEAM_EDGE: Final = 1.4

MAX_GROUND_M: Final = 260.0
GROUND_CLIP_M: Final = 2.0
FAR_HAZE_M: Final = (70.0, 240.0)
FLOOR_PERIOD_M: Final = 37.0
MOSS_BAND: Final = (0.42, 0.62)
LITTER_PERIOD_M: Final = 5.3
LITTER_TONE: Final = (0.80, 0.40)
PATH_SOFT_M: Final = 0.28
PATH_WANDER_M: Final = 0.5
PATH_WANDER_PERIOD_M: Final = 41.0
PATH_STREAK_PERIOD_M: Final = (9.0, 1.1)
PATH_TONE: Final = (0.95, 0.45)
BED_HALF_M: Final = 0.85
BED_DARKEN: Final = 0.10
SPECKLE: Final = 0.30
SPECKLE_PERIOD_M: Final = 1.7
FINEST_DETAIL: Final = 0.3
GROUND_SUN: Final[Rgb] = (1.50, 1.28, 0.95)
GROUND_SHADE: Final[Rgb] = (0.74, 0.72, 0.66)
DAPPLE: Final = 0.60
DAPPLE_BAND: Final = (0.62, 0.78)
DAPPLE_PERIOD_M: Final = (9.0, 3.0)
CONTACT: Final = 0.5
PATCH_BLUR_PX: Final = 7.0
SHADOW_BLUR_PX: Final = 2.5
CONTACT_BLUR_PX: Final = 9.0
SHADOW_CASTER_Z: Final = -20.0
TRUNK_SHADOW_SHARE: Final = 0.36
TRUNK_FOOT: Final = 2.6
LOCO_FOOTPRINT_M: Final = 0.95

SLEEPER_MARGIN_PX: Final = 260.0
SLEEPER_TONE: Final = (0.62, 0.22)
SLEEPER_END_TONE: Final = 0.55
SLEEPER_SIDE_TONE: Final = 0.70
RAIL_HALF_M: Final = 0.035
RAIL_SIDE_TONE: Final = 0.75

AMBIENT: Final = 0.70
SKY_FILL: Final = 0.42
SUN_GAIN: Final = 1.5
SUN_FLOOR: Final = 0.55
SUN_ON_DARK: Final = 0.25
SHEEN: Final = 0.09
RIM_GAIN: Final = 1.4
OUTLINE_PX: Final = 2.2
RIM_PX: Final = 3.5
BARREL_SIDES: Final = 28
BOILER_BANDS: Final = (0.22, 0.5, 0.78)
CREST_DEG: Final = 10.0
CHIMNEY_FLARE_M: Final = 0.32
CHIMNEY_LIP_M: Final = 0.08
COW_NOSE: Final = 0.55
COW_CLEARANCE_M: Final = 0.06
COW_SLATS: Final = 6
FAR_WHEEL_TONE: Final = 0.55
WHEEL_WELL: Final = 0.84
WHEEL_WELL_TONE: Final = 0.55
SPOKES: Final = 8
SPOKE_HALF_M: Final = 0.03
SPOKE_SMEAR: Final = ((0.28, 0.70), (0.14, 0.85), (0.0, 1.0))
HUB: Final = 0.22
CRANK_THROW: Final = 0.5
ROD_HALF_M: Final = 0.04
ROD_STANDOFF_M: Final = 0.08
ROOF_THICK_M: Final = 0.12
ROOF_OVERHANG_M: Final = 0.10
WINDOW_INSET_M: Final = 0.3
WINDOW_SPAN: Final = (0.52, 0.84)
LAMP_SIZE_M: Final = 0.13
LAMP_GLOW_M: Final = 0.75
LAMP_GLOW: Final = (0.45, 0.80)
WINDOW_GLOW_M: Final = 0.9
WINDOW_GLOW: Final = 0.45
SUBJECT_FOG: Final = 0.5
NEAR_FERN_Z: Final = 2.5

SPRITE_PX: Final = 128
SPRITE_VARIANTS: Final = 6
SPRITE_LOBES: Final = 9
PUFF_HALO: Final = 1.3
WISP_AGE: Final = (0.4, 3.0)
SMOKE_BASE_LIGHT: Final = 0.30
SMOKE_SIDE_LIGHT: Final = 0.40
SMOKE_EDGE_LIGHT: Final = 0.50
SMOKE_BEAM_LIGHT: Final = 0.35
SMOKE_RELIEF: Final = 0.9
SMOKE_AGE_THINNING: Final = 0.6
SMOKE_AGE_LIGHT: Final = 0.35
SMOKE_SOFT_EDGE: Final = 0.22
SMOKE_RIM_GLOW: Final = 0.30

DOF_BLUR_PX: Final = 6.0
MOTION_BLUR: Final = 0.3

BLOOM_SHRINK: Final = 4
BLOOM_THRESHOLD: Final = 0.70
BLOOM_RADIUS_PX: Final = 40.0
BLOOM: Final = 0.45
WARM_BALANCE: Final[Rgb] = (1.03, 1.00, 0.94)
CONTRAST: Final = 0.25
BLACK_POINT: Final = 0.03
VIGNETTE_START: Final = 0.40
PAPER_TOOTH_PX: Final = 1.6
PAPER_BUMP_PX: Final = 7.0
PAPER_TOOTH_SHARE: Final = 0.6
PAPER: Final = 0.05
PAPER_ON_LIGHTS: Final = 0.35
