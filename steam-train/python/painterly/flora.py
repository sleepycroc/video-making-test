"""How each plant is painted: pines, broadleaf trees and ferns, built from small brush dabs."""

import math
from typing import Final, assert_never, final

import numpy as np

from painterly import style
from painterly.brushwork import Brushwork, Easel, blob, ribbon
from painterly.fields import F64
from painterly.noise import rng_for
from painterly.spec import Fern, Rgb, Tree, TreeKind

_TRUNK_TAPER: Final = (1.5, 1.15, 1.0, 0.8, 0.45, 0.1)
_STROKE_TAPER: Final = (0.25, 0.9, 1.0, 0.9, 0.25)
_DAB_SPINE: Final = (-0.5, -0.25, 0.0, 0.25, 0.5)
_DAB_BELLY: Final = (0.12, 0.8, 1.0, 0.8, 0.12)
_FROND_POINTS: Final = 17
_MIN_TIERS: Final = 5
_MIN_DABS: Final = 3
_MIN_RIM_M: Final = 0.3
_EVEN_ODDS: Final = 0.5
_LIGHT_STREAK_EVERY: Final = 3


def _dab(centre: tuple[float, float], length: float, thick: float, slope: float) -> F64:
    """A leaf-shaped brush mark, `length` long and `thick` wide, tilted by `slope` (rise per run)."""
    along = length * np.array(_DAB_SPINE)
    lift = 0.5 * thick * np.array(_DAB_BELLY) / math.hypot(1.0, slope)
    x, y = centre[0] + along, centre[1] + slope * along
    upper = np.stack([x - slope * lift, y + lift], axis=1)
    lower = np.stack([x + slope * lift, y - lift], axis=1)
    return np.concatenate([upper, lower[::-1]])


@final
class _Study:
    """One tree being painted: its easel and its own random stream."""

    def __init__(self, tree: Tree) -> None:
        self.tree = tree
        self.rng = rng_for(style.FLORA_KEY, tree.seed)
        self.easel = Easel()

    def _uniform(self, low: float, high: float) -> float:
        return float(self.rng.uniform(low, high))

    def _pigment(self, color: Rgb, spread: float = 0.0) -> Rgb:
        """A pigment with the tree's tint (warmer and lighter when positive) and a value shift up to `spread`."""
        tint = self.tree.tint
        gain = (1.0 + style.TINT_VALUE * tint) * (1.0 + self._uniform(-spread, spread))
        warm = style.TINT_WARMTH * tint
        return (color[0] * gain + warm, color[1] * gain, color[2] * gain - warm)

    def trunk(self, lit_until: float, streaks: int) -> float:
        """Paint trunk, shaded flank, bark streaks and sun-struck left edge; returns the lean (x per metre up)."""
        tree, easel = self.tree, self.easel
        lean = self._uniform(-style.TRUNK_LEAN, style.TRUNK_LEAN)
        heights = np.array([0.0, 0.2, 0.8, 0.45 * tree.height, 0.8 * tree.height, tree.height])
        widths = tree.trunk_radius * np.array(_TRUNK_TAPER)
        easel.dab(ribbon(np.stack([lean * heights, heights], axis=1), widths), self._pigment(style.BARK_SHADE))
        taper = np.array(_STROKE_TAPER)

        def stroke(foot: float, top: float, offset: float, share: float) -> F64:
            ys = np.linspace(foot, top, len(taper))
            half = np.interp(ys, heights, widths)
            return ribbon(np.stack([lean * ys + offset * half, ys], axis=1), share * half * taper)

        easel.dab(stroke(0.0, lit_until, 0.5, 0.42), self._pigment(style.BARK_DEEP))
        for streak in range(streaks):
            foot = self._uniform(0.1, max(0.5, lit_until - 1.0))
            pigment = style.BARK_FURROW_LIGHT if streak % _LIGHT_STREAK_EVERY == 0 else style.BARK_DEEP
            mark = stroke(foot, foot + self._uniform(0.6, 2.2), self._uniform(-0.6, 0.75), 0.07)
            easel.dab(mark, self._pigment(pigment))
        foot = 0.15
        while lit_until - foot > _MIN_RIM_M:
            top = min(foot + self._uniform(0.9, 2.6), lit_until)
            easel.dab(stroke(foot, top, -0.8, 0.16), self._pigment(style.BARK_RIM))
            foot = top + self._uniform(0.15, 0.6)
        return lean

    def bough(self, root: tuple[float, float], side: float, reach: float) -> None:
        """A drooping bough of overlapping needle dabs; boughs on the sun side get lighter dabs on top."""
        droop = self._uniform(0.15, 0.45)
        depth = style.PINE_TIER_M * self._uniform(0.9, 1.5)
        sunny = side < 0.0 or self.rng.random() < style.PINE_FAR_SIDE_LIGHT
        count = max(_MIN_DABS, round(style.PINE_DABS_PER_M * reach))
        for step in range(count):
            along = (step + 0.5) / count
            length = 1.9 * reach / count * self._uniform(0.85, 1.2)
            thick = depth * (0.95 - 0.5 * along) * self._uniform(0.8, 1.2)
            slope = -side * droop * (0.6 + along)
            centre = (root[0] + side * reach * along, root[1] - droop * reach * along**1.4 - 0.3 * thick)
            self.easel.dab(_dab(centre, length, thick, slope), self._pigment(style.PINE_SHADE, 0.15))
            if sunny and self.rng.random() < style.PINE_LIGHT_CHANCE:
                crest = (centre[0] - 0.08 * length, centre[1] + 0.32 * thick)
                self.easel.dab(_dab(crest, 0.8 * length, 0.38 * thick, slope), self._pigment(style.PINE_LIGHT, 0.12))

    def pine(self, streaks: int) -> None:
        tree = self.tree
        crown_base = tree.height * self._uniform(*style.PINE_CROWN_BASE)
        lean = self.trunk(crown_base + 1.0, streaks)
        span = tree.height - crown_base
        for height in self.rng.uniform(0.4 * crown_base, crown_base, size=3).tolist():
            side = 1.0 if self.rng.random() < _EVEN_ODDS else -1.0
            length = self._uniform(0.4, 1.0)
            root = lean * height
            stub = [[root, height], [root + 0.5 * side * length, height + 0.1 * length], [root + side * length, height]]
            widths = tree.trunk_radius * np.array([0.16, 0.1, 0.03])
            self.easel.dab(ribbon(np.array(stub), widths), self._pigment(style.BARK_SHADE))
        heart = crown_base + 0.15 * span
        half = 0.25 * tree.canopy_radius
        core = [[lean * heart - half, heart], [lean * heart + half, heart], [lean * tree.height, tree.height + 0.3]]
        self.easel.dab(np.array(core), self._pigment(style.PINE_SHADE))
        tiers = max(_MIN_TIERS, round(span / style.PINE_TIER_M))
        for tier in range(tiers):
            rise = min(max((tier + self._uniform(-0.3, 0.3)) / tiers, 0.0), 0.97)
            height = crown_base + rise * span
            spread = tree.canopy_radius * (1.0 - rise) ** 0.8 + 0.15
            for side in (-1.0, 1.0):
                if self.rng.random() >= style.PINE_GAP_CHANCE:
                    self.bough((lean * height, height), side, spread * self._uniform(0.7, 1.1))

    def clump(self, centre: tuple[float, float], size: float) -> None:
        """A mass of leaves: a dark heart, then leaf dabs that turn light where they face the sun at upper left."""
        self.easel.dab(blob(centre, size, self.rng, squash=0.9), self._pigment(style.LEAF_SHADE, 0.12))
        for _ in range(style.LEAF_DABS):
            angle = self._uniform(0.0, math.tau)
            reach = size * math.sqrt(self._uniform(0.2, 1.0))
            sunward = 0.8 * math.sin(angle) - 0.6 * math.cos(angle)
            lit = sunward > style.LEAF_LIT_FROM and self.rng.random() < style.LEAF_LIGHT_CHANCE
            spot = (centre[0] + reach * math.cos(angle), centre[1] + 0.9 * reach * math.sin(angle))
            leaf = blob(spot, size * self._uniform(0.2, 0.34), self.rng, squash=0.85)
            self.easel.dab(leaf, self._pigment(style.LEAF_LIGHT if lit else style.LEAF_SHADE, 0.18))

    def broadleaf(self, streaks: int) -> None:
        tree, rng = self.tree, self.rng
        crown = tree.canopy_radius
        heart = tree.height - 0.95 * crown
        lean = self.trunk(max(heart - 0.8 * crown, 1.0), streaks)
        for side in (-1.0, 1.0, self._uniform(-0.4, 0.4)):
            fork = heart - crown * self._uniform(0.8, 1.2)
            tip_x = lean * heart + side * crown * self._uniform(0.35, 0.6)
            tip_y = heart + crown * self._uniform(-0.1, 0.4)
            elbow = [0.5 * (lean * fork + tip_x), 0.5 * (fork + tip_y) - 0.1 * crown]
            limb = np.array([[lean * fork, fork], elbow, [tip_x, tip_y]])
            widths = tree.trunk_radius * np.array([0.5, 0.32, 0.1])
            self.easel.dab(ribbon(limb, widths), self._pigment(style.BARK_SHADE))
        angles = rng.uniform(0.0, math.tau, style.LEAF_CLUMPS)
        reach = 0.72 * crown * np.sqrt(rng.random(style.LEAF_CLUMPS))
        xs = lean * heart + reach * np.cos(angles)
        ys = heart + 0.8 * reach * np.sin(angles)
        sizes = crown * rng.uniform(0.34, 0.5, style.LEAF_CLUMPS)
        for index in np.argsort(ys).tolist():
            self.clump((float(xs[index]), float(ys[index])), float(sizes[index]))


def paint_tree(tree: Tree, streaks: int = style.BARK_STREAKS) -> Brushwork:
    """Paint one tree; `streaks` is how many bark marks its trunk gets (more for trunks seen up close)."""
    study = _Study(tree)
    match tree.kind:
        case TreeKind.PINE:
            study.pine(streaks)
        case TreeKind.BROADLEAF:
            study.broadleaf(streaks)
        case unreachable:
            assert_never(unreachable)
    return study.easel.finish()


def paint_fern(fern: Fern, serial: int) -> Brushwork:
    rng = rng_for(style.FERN_KEY, serial)
    easel = Easel()
    count = int(rng.integers(*style.FERN_FRONDS))
    leans = np.linspace(-1.0, 1.0, count) + rng.uniform(-0.12, 0.12, count)
    along = np.linspace(0.0, 1.0, _FROND_POINTS)
    leaflets = np.where(np.arange(_FROND_POINTS) % 2 == 0, 1.0, 0.3)
    for frond in np.argsort(-np.abs(leans)).tolist():
        lean = float(leans[frond])
        length = fern.size * float(rng.uniform(0.75, 1.15))
        x = lean * length * (0.15 * along + 0.75 * along**2)
        y = length * (1.05 * along - (0.1 + 0.55 * abs(lean)) * along**2)
        width = style.FERN_LEAFLET * length * np.sin(np.pi * (0.03 + 0.94 * along)) ** 0.6 * leaflets
        lit = lean < style.FERN_LIT_LEAN and rng.random() < style.FERN_LIT_CHANCE
        gain = (1.0 + style.TINT_VALUE * fern.tint) * float(rng.uniform(0.85, 1.15))
        base = style.FERN_LIGHT if lit else style.FERN_SHADE
        easel.dab(ribbon(np.stack([x, y], axis=1), width), (base[0] * gain, base[1] * gain, base[2] * gain))
    return easel.finish()
