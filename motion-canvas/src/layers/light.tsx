import {Gradient, Line, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import {add, scale, type Vec3} from '../math/vec3';
import {toSun} from '../spec';
import {alpha, css, palette} from '../style/tokens';
import {project, type ScreenPoint} from '../world/camera';
import type {DepthItem} from '../world/depth';
import {WorldPolygon} from '../world/nodes';
import type {Shot} from '../world/shot';

interface Shaft {
  readonly x: number;
  readonly z: number;
  readonly width: number;
  readonly strength: number;
}

/** This stack's own beam layout; the spec fixes only the sun direction. */
const SHAFTS: readonly Shaft[] = [
  {x: -21.5, z: -3.2, width: 1.1, strength: 0.8},
  {x: -17.2, z: -7.5, width: 1.6, strength: 1},
  {x: -13.6, z: 1.6, width: 0.9, strength: 0.75},
  {x: -10.2, z: -2.6, width: 1.3, strength: 1},
  {x: -6.4, z: -9, width: 1.7, strength: 0.9},
  {x: -3.1, z: 0.9, width: 1, strength: 0.8},
  {x: 0.6, z: -4.8, width: 1.5, strength: 1},
  {x: 4.2, z: -1.4, width: 0.9, strength: 0.75},
  {x: 7.6, z: -7.4, width: 1.7, strength: 0.95},
  {x: 11.2, z: 1.9, width: 1.1, strength: 0.8},
  {x: 14.8, z: -3.6, width: 1.4, strength: 0.9},
];

const SHAFT_TOP_M = 15;
/** z planes, near to far, where a beam is cut so nearer trees can stand in front of it. */
const CUT_PLANES_Z = [4.5, 1.3, -1.6, -5, -9, -14, -20, -28] as const;
const POOL_CORNERS = 20;

const smoothstep = (from: number, to: number, value: number): number => {
  const t = Math.min(1, Math.max(0, (value - from) / (to - from)));
  return t * t * (3 - 2 * t);
};

/** Beam brightness by height: it fades into the ground mist and again into the canopy. */
const brightness = (height: number): number =>
  smoothstep(0, 1.6, height) * (1 - smoothstep(8, SHAFT_TOP_M, height));

const landing = (shaft: Shaft): Vec3 => [shaft.x, 0, shaft.z];

const along = (shaft: Shaft, distance: number): Vec3 => add(landing(shaft), scale(toSun, distance));

interface PieceProps {
  readonly shot: Shot;
  readonly shaft: Shaft;
  readonly from: number;
  readonly to: number;
}

function ShaftPiece({shot, shaft, from, to}: PieceProps): Node {
  const ends = createComputed(() => {
    const low = project(shot.camera(), along(shaft, from));
    const high = project(shot.camera(), along(shaft, to));
    return low !== null && high !== null ? {low, high} : null;
  });

  const quad = (widthShare: number) => (): ScreenPoint[] => {
    const span = ends();
    if (span === null) {
      return [];
    }
    const {low, high} = span;
    const length = Math.hypot(high.x - low.x, high.y - low.y) || 1;
    const [nx, ny] = [-(high.y - low.y) / length, (high.x - low.x) / length];
    const half = (shaft.width / 2) * widthShare;
    const [lowHalf, highHalf] = [half * low.pxPerMetre, half * high.pxPerMetre];
    return [
      [low.x + nx * lowHalf, low.y + ny * lowHalf],
      [high.x + nx * highHalf, high.y + ny * highHalf],
      [high.x - nx * highHalf, high.y - ny * highHalf],
      [low.x - nx * lowHalf, low.y - ny * lowHalf],
    ];
  };

  const glow = (peak: number) => (): Gradient | null => {
    const span = ends();
    if (span === null) {
      return null;
    }
    const level = (distance: number): number => peak * brightness(distance * toSun[1]);
    return new Gradient({
      type: 'linear',
      from: [span.low.x, span.low.y],
      to: [span.high.x, span.high.y],
      stops: [
        {offset: 0, color: css(palette.glow, level(from))},
        {offset: 1, color: css(palette.glow, level(to))},
      ],
    });
  };

  const peak = alpha.shaft * shaft.strength;
  return (
    <Node opacity={() => (ends() === null ? 0 : 1)}>
      <Line closed points={quad(1)} fill={glow(peak * 0.55)} />
      <Line closed points={quad(0.5)} fill={glow(peak)} />
    </Node>
  );
}

export function lightShafts(shot: Shot): DepthItem[] {
  const top = SHAFT_TOP_M / toSun[1];
  return SHAFTS.flatMap(shaft => {
    const cuts = CUT_PLANES_Z.filter(z => z < shaft.z)
      .map(z => (z - shaft.z) / toSun[2])
      .filter(distance => distance < top);
    const marks = [0, ...cuts, top];
    return marks.slice(0, -1).map((from, index) => {
      const to = marks[index + 1] ?? top;
      return {
        z: along(shaft, from)[2] - 0.01,
        node: <ShaftPiece shot={shot} shaft={shaft} from={from} to={to} />,
      };
    });
  });
}

/** Where each beam lands: an ellipse stretched along the light, as a low sun paints it. */
export function LightPools({shot}: {readonly shot: Shot}): Node {
  const flat = Math.hypot(toSun[0], toSun[2]);
  const [lx, lz] = [toSun[0] / flat, toSun[2] / flat];
  return (
    <Node>
      {SHAFTS.map(shaft => {
        const ellipse = (share: number): Vec3[] => {
          const minor = shaft.width * 0.66 * share;
          const major = minor / toSun[1];
          return Array.from({length: POOL_CORNERS}, (_, corner): Vec3 => {
            const angle = (corner / POOL_CORNERS) * Math.PI * 2;
            const [u, v] = [Math.cos(angle) * major, Math.sin(angle) * minor];
            return [shaft.x + lx * u - lz * v, 0, shaft.z + lz * u + lx * v];
          });
        };
        const fill = css(palette.glow, alpha.pool * shaft.strength);
        return (
          <Node>
            <WorldPolygon shot={shot} world={ellipse(1)} fill={fill} />
            <WorldPolygon shot={shot} world={ellipse(0.6)} fill={fill} />
          </Node>
        );
      })}
    </Node>
  );
}
