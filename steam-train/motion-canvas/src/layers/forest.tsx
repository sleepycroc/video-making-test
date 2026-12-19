import {Line, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import {assertNever} from '../assertNever';
import type {Vec3} from '../math/vec3';
import {trees, type Tree} from '../spec';
import {
  css,
  hazed,
  MAX_OUTLINE_PX,
  mix,
  palette,
  shaded,
  stroke,
  twoTone,
  varied,
  type Rgb,
} from '../style/tokens';
import {FOCAL_PX, viewDepth} from '../world/camera';
import type {DepthItem} from '../world/depth';
import {Billboard} from '../world/nodes';
import type {Shot} from '../world/shot';

type Outline = [number, number][];

const PINE_TIERS = 5;
const PINE_BARE_TRUNK_SHARE = 0.34;
const BROADLEAF_LOBES = 11;
const ROOT_FLARE = 1.45;
const STREAK_OFFSETS_IN_RADII = [-0.64, -0.4, -0.12, 0.15, 0.41, 0.68] as const;

interface Look {
  readonly tone: (color: Rgb) => () => string;
  readonly outlineMetres: () => number;
}

function lookFor(shot: Shot, tree: Tree): Look {
  const base: Vec3 = [tree.x, 0, tree.z];
  const depth = createComputed(() => viewDepth(shot.camera(), base));
  return {
    tone: color => () => css(hazed(color, depth())),
    outlineMetres: () =>
      Math.min(stroke.regular, (MAX_OUTLINE_PX * Math.max(depth(), 0.5)) / FOCAL_PX),
  };
}

interface TreeProps {
  readonly shot: Shot;
  readonly tree: Tree;
}

interface TrunkProps {
  readonly tree: Tree;
  readonly top: number;
  readonly look: Look;
}

function trunkOutline(tree: Tree, top: number): Outline {
  const radius = tree.trunkRadius;
  const taper = radius * (1 - 0.6 * (top / tree.height));
  const flareTop = tree.height * 0.035;
  return [
    [-radius * ROOT_FLARE, 0],
    [-radius, flareTop],
    [-taper, top],
    [taper, top],
    [radius, flareTop],
    [radius * ROOT_FLARE, 0],
  ];
}

function BarkStreaks({tree, look}: Omit<TrunkProps, 'top'>): Node {
  const radius = tree.trunkRadius;
  const raised = mix(palette.bark, palette.barkLit, 0.26);
  const furrow = shaded(palette.bark, 0.45);
  return (
    <Node>
      {STREAK_OFFSETS_IN_RADII.map((share, index) => {
        const x = share * radius;
        const half = radius * (0.035 + 0.02 * (index % 3));
        const [bottom, top] = [0.25 + (index % 2) * 0.5, 9 - (index % 3) * 1.3];
        const lean = (index % 2 === 0 ? 1 : -1) * radius * 0.05;
        return (
          <Line
            closed
            points={[
              [x - half, bottom],
              [x + half, bottom],
              [x + half * 0.4 + lean, top],
              [x - half * 0.4 + lean, top],
            ]}
            fill={look.tone(index % 2 === 0 ? raised : furrow)}
          />
        );
      })}
    </Node>
  );
}

function Trunk({tree, top, look}: TrunkProps): Node {
  const bark = varied(palette.bark, tree.tint * 0.5);
  const lit = varied(palette.barkLit, tree.tint * 0.5);
  const span = tree.trunkRadius * ROOT_FLARE;
  const close = tree.z > 0;
  return (
    <Node>
      <Line
        closed
        points={trunkOutline(tree, top)}
        fill={twoTone([-span, span], look.tone(lit), look.tone(bark), close ? 0.11 : 0.3)}
        stroke={look.tone(shaded(bark, 0.5))}
        lineWidth={look.outlineMetres}
        lineJoin="round"
      />
      {close ? <BarkStreaks tree={tree} look={look} /> : null}
    </Node>
  );
}

function Pine({shot, tree}: TreeProps): Node {
  const look = lookFor(shot, tree);
  const needles = varied(palette.pine, tree.tint);
  const sunny = varied(palette.pineLit, tree.tint);
  const crownBase = tree.height * PINE_BARE_TRUNK_SHARE;
  const tierRise = (tree.height - crownBase) / PINE_TIERS;

  const tiers = Array.from({length: PINE_TIERS}, (_, index) => {
    const bottom = crownBase + tierRise * index;
    const top = index === PINE_TIERS - 1 ? tree.height : bottom + tierRise * 1.7;
    const halfWidth = tree.canopyRadius * (1 - 0.74 * (index / (PINE_TIERS - 1)));
    const outline: Outline = [
      [-halfWidth, bottom],
      [0, bottom + (top - bottom) * 0.2],
      [halfWidth, bottom],
      [0, top],
    ];
    return (
      <Line
        closed
        points={outline}
        radius={halfWidth * 0.16}
        fill={twoTone([-halfWidth, halfWidth], look.tone(sunny), look.tone(needles))}
        stroke={look.tone(shaded(needles, 0.55))}
        lineWidth={look.outlineMetres}
        lineJoin="round"
      />
    );
  });

  return (
    <Billboard
      shot={shot}
      at={[tree.x, 0, tree.z]}
      bounds={{halfWidth: tree.canopyRadius, bottom: 0, top: tree.height}}
    >
      <Trunk tree={tree} top={tree.height * 0.94} look={look} />
      {tiers}
    </Billboard>
  );
}

function crownOutline(radius: number, phase: number): Outline {
  return Array.from({length: BROADLEAF_LOBES}, (_, index): [number, number] => {
    const angle = (index / BROADLEAF_LOBES) * Math.PI * 2;
    const reach = radius * (0.84 + 0.16 * Math.sin(index * 2.6 + phase));
    return [Math.cos(angle) * reach, Math.sin(angle) * reach * 0.92];
  });
}

function Broadleaf({shot, tree}: TreeProps): Node {
  const look = lookFor(shot, tree);
  const leaves = varied(palette.broadleaf, tree.tint);
  const radius = tree.canopyRadius;
  const crownY = tree.height - radius * 0.92;
  const phase = tree.tint * 7;

  return (
    <Billboard
      shot={shot}
      at={[tree.x, 0, tree.z]}
      bounds={{halfWidth: radius, bottom: 0, top: tree.height}}
    >
      <Trunk tree={tree} top={crownY} look={look} />
      <Line
        closed
        y={crownY}
        points={crownOutline(radius, phase)}
        radius={radius * 0.5}
        fill={look.tone(leaves)}
        stroke={look.tone(shaded(leaves, 0.55))}
        lineWidth={look.outlineMetres}
        lineJoin="round"
      />
      <Line
        closed
        position={[-radius * 0.27, crownY + radius * 0.24]}
        points={crownOutline(radius * 0.56, phase + 1.3)}
        radius={radius * 0.3}
        fill={look.tone(varied(palette.broadleafLit, tree.tint))}
      />
    </Billboard>
  );
}

function treeNode(shot: Shot, tree: Tree): Node {
  switch (tree.kind) {
    case 'pine':
      return <Pine shot={shot} tree={tree} />;
    case 'broadleaf':
      return <Broadleaf shot={shot} tree={tree} />;
    default:
      return assertNever(tree.kind);
  }
}

export function forest(shot: Shot): DepthItem[] {
  return [...trees.background, ...trees.foreground].map(tree => ({
    z: tree.z,
    node: treeNode(shot, tree),
  }));
}
