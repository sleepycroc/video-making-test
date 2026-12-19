import {Node} from '@motion-canvas/2d';
import {createComputed, unwrap, type SignalValue} from '@motion-canvas/core';

import {dot, sub, type Vec3} from '../../math/vec3';
import {css, hazed, palette, stroke, type Rgb} from '../../style/tokens';
import {FOCAL_PX, viewDepth} from '../../world/camera';
import {WorldPolygon, WorldPolyline} from '../../world/nodes';
import type {Shot} from '../../world/shot';

/**
 * Locomotive-local metres, as in scene.json: origin at the front-bottom-centre
 * on the rails, parts extending toward -x, y up, +z toward the lens.
 */
export interface Loco {
  readonly shot: Shot;
  readonly toWorld: (local: Vec3) => Vec3;
  readonly tone: (color: Rgb) => () => string;
  readonly px: (metres: number) => () => number;
}

export function createLoco(shot: Shot): Loco {
  const frontX = (): number => shot.state().locoFrontX;
  const depth = createComputed(() => viewDepth(shot.camera(), [frontX() - 2.5, 1.3, 0]));
  return {
    shot,
    toWorld: local => [local[0] + frontX(), local[1], local[2]],
    tone: color => () => css(hazed(color, depth())),
    px: metres => () => (metres * FOCAL_PX) / depth(),
  };
}

interface SurfaceProps {
  readonly loco: Loco;
  readonly local: SignalValue<readonly Vec3[]>;
  /** Outward normal of the surface. Turned away from the lens, nothing on it is drawn. */
  readonly facing?: Vec3;
}

function visiblePoints({loco, local, facing}: SurfaceProps): readonly Vec3[] {
  const points = unwrap(local).map(loco.toWorld);
  const anchor = points[0];
  const hidden =
    facing !== undefined &&
    anchor !== undefined &&
    dot(facing, sub(loco.shot.camera().pos, anchor)) <= 0;
  return hidden ? [] : points;
}

export interface FaceProps extends SurfaceProps {
  readonly fill: Rgb;
  readonly outline?: Rgb | null;
  readonly width?: number;
  readonly radius?: number;
}

export function Face({
  loco,
  local,
  facing,
  fill,
  outline = palette.ink,
  width = stroke.regular,
  radius = 0,
}: FaceProps): Node {
  const world = createComputed(() => visiblePoints({loco, local, facing}));
  return (
    <WorldPolygon
      shot={loco.shot}
      world={world}
      fill={loco.tone(fill)}
      stroke={outline === null ? null : loco.tone(outline)}
      lineWidth={loco.px(width)}
      radius={loco.px(radius)}
    />
  );
}

export interface StrokeProps extends SurfaceProps {
  readonly color: Rgb;
  readonly width?: number;
}

export function Stroke({loco, local, facing, color, width = stroke.thin}: StrokeProps): Node {
  return (
    <WorldPolyline
      shot={loco.shot}
      world={() => visiblePoints({loco, local, facing})}
      stroke={loco.tone(color)}
      lineWidth={loco.px(width)}
    />
  );
}

export const rectXY = (x0: number, x1: number, y0: number, y1: number, z: number): Vec3[] => [
  [x0, y0, z],
  [x1, y0, z],
  [x1, y1, z],
  [x0, y1, z],
];

export const rectYZ = (x: number, y0: number, y1: number, z0: number, z1: number): Vec3[] => [
  [x, y0, z0],
  [x, y0, z1],
  [x, y1, z1],
  [x, y1, z0],
];

export const rectXZ = (x0: number, x1: number, y: number, z0: number, z1: number): Vec3[] => [
  [x0, y, z0],
  [x1, y, z0],
  [x1, y, z1],
  [x0, y, z1],
];

export interface Arc {
  readonly radius: number;
  readonly from?: number;
  readonly to?: number;
  readonly segments?: number;
}

function arcAngles({from = 0, to = Math.PI * 2, segments = 28}: Arc): number[] {
  const full = to - from >= Math.PI * 2;
  const count = full ? segments : segments + 1;
  return Array.from({length: count}, (_, index) => from + ((to - from) * index) / segments);
}

/** Points on a circle in a plane of constant z; angles are counter-clockwise from +x. */
export function arcXY(centre: Vec3, arc: Arc): Vec3[] {
  return arcAngles(arc).map(angle => [
    centre[0] + Math.cos(angle) * arc.radius,
    centre[1] + Math.sin(angle) * arc.radius,
    centre[2],
  ]);
}

/** Points on a circle in a plane of constant x; angle 0 is straight up, a quarter turn faces the lens. */
export function arcYZ(centre: Vec3, arc: Arc): Vec3[] {
  return arcAngles(arc).map(angle => [
    centre[0],
    centre[1] + Math.cos(angle) * arc.radius,
    centre[2] + Math.sin(angle) * arc.radius,
  ]);
}
