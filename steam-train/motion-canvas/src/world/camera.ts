import {cross, dot, normalize, sub, type Vec3} from '../math/vec3';
import {scene} from '../spec';

export interface Camera {
  readonly pos: Vec3;
  readonly right: Vec3;
  readonly up: Vec3;
  readonly forward: Vec3;
}

/**
 * View space: pixels from the frame centre, x right, y down.
 * A mutable tuple because Motion Canvas point props require one.
 */
export type ScreenPoint = [number, number];

export const VIEW_WIDTH = scene.output.width;
export const VIEW_HEIGHT = scene.output.height;

export const FOCAL_PX = VIEW_HEIGHT / 2 / Math.tan((scene.camera.vertical_fov_deg * Math.PI) / 360);

const NEAR_M = 0.5;
const CLIP_MARGIN_PX = 96;
const WORLD_UP: Vec3 = [0, 1, 0];

export function lookAt(pos: Vec3, target: Vec3): Camera {
  const forward = normalize(sub(target, pos));
  const right = normalize(cross(forward, WORLD_UP));
  return {pos, right, up: cross(right, forward), forward};
}

/** Camera space: [right, up, depth along the view axis] in metres. */
function toCamera(camera: Camera, point: Vec3): Vec3 {
  const offset = sub(point, camera.pos);
  return [dot(offset, camera.right), dot(offset, camera.up), dot(offset, camera.forward)];
}

function toScreen(point: Vec3): ScreenPoint {
  const pxPerMetre = FOCAL_PX / point[2];
  return [point[0] * pxPerMetre, -point[1] * pxPerMetre];
}

export function viewDepth(camera: Camera, point: Vec3): number {
  return dot(sub(point, camera.pos), camera.forward);
}

export interface Projected {
  readonly x: number;
  readonly y: number;
  readonly depth: number;
  readonly pxPerMetre: number;
}

export function project(camera: Camera, point: Vec3): Projected | null {
  const local = toCamera(camera, point);
  if (local[2] < NEAR_M) {
    return null;
  }
  const [x, y] = toScreen(local);
  return {x, y, depth: local[2], pxPerMetre: FOCAL_PX / local[2]};
}

export function projectDirection(camera: Camera, direction: Vec3): ScreenPoint | null {
  const depth = dot(direction, camera.forward);
  if (depth <= 0) {
    return null;
  }
  return toScreen([dot(direction, camera.right), dot(direction, camera.up), depth]);
}

/** Sutherland-Hodgman against one half-space; `distance` is positive inside. */
function clip<P>(
  polygon: readonly P[],
  distance: (point: P) => number,
  cut: (from: P, to: P, t: number) => P,
): P[] {
  const kept: P[] = [];
  let previous = polygon[polygon.length - 1];
  if (previous === undefined) {
    return kept;
  }
  let previousDistance = distance(previous);
  for (const current of polygon) {
    const currentDistance = distance(current);
    if (currentDistance >= 0 !== previousDistance >= 0) {
      kept.push(cut(previous, current, previousDistance / (previousDistance - currentDistance)));
    }
    if (currentDistance >= 0) {
      kept.push(current);
    }
    previous = current;
    previousDistance = currentDistance;
  }
  return kept;
}

const cut3 = (from: Vec3, to: Vec3, t: number): Vec3 => [
  from[0] + (to[0] - from[0]) * t,
  from[1] + (to[1] - from[1]) * t,
  from[2] + (to[2] - from[2]) * t,
];

const cut2 = (from: ScreenPoint, to: ScreenPoint, t: number): ScreenPoint => [
  from[0] + (to[0] - from[0]) * t,
  from[1] + (to[1] - from[1]) * t,
];

const MAX_X = VIEW_WIDTH / 2 + CLIP_MARGIN_PX;
const MAX_Y = VIEW_HEIGHT / 2 + CLIP_MARGIN_PX;

/**
 * Clips to the near plane and to the frame plus a margin, so geometry that runs
 * past the lens keeps sane coordinates. Fewer than three points means invisible.
 */
export function projectPolygon(camera: Camera, polygon: readonly Vec3[]): ScreenPoint[] {
  const inFront = clip(
    polygon.map(point => toCamera(camera, point)),
    point => point[2] - NEAR_M,
    cut3,
  );
  let onScreen = inFront.map(toScreen);
  onScreen = clip(onScreen, point => point[0] + MAX_X, cut2);
  onScreen = clip(onScreen, point => MAX_X - point[0], cut2);
  onScreen = clip(onScreen, point => point[1] + MAX_Y, cut2);
  onScreen = clip(onScreen, point => MAX_Y - point[1], cut2);
  return onScreen;
}

/** Empty when any point is behind the near plane. */
export function projectPolyline(camera: Camera, points: readonly Vec3[]): ScreenPoint[] {
  const projected: ScreenPoint[] = [];
  for (const point of points) {
    const local = toCamera(camera, point);
    if (local[2] < NEAR_M) {
      return [];
    }
    projected.push(toScreen(local));
  }
  return projected;
}

/** One y for the whole frame: the camera never rolls, so the horizon is level. */
export function horizonY(camera: Camera): number {
  return (FOCAL_PX * camera.forward[1]) / Math.hypot(camera.forward[0], camera.forward[2]);
}

export interface Bounds {
  readonly halfWidth: number;
  readonly bottom: number;
  readonly top: number;
}

export function isOnScreen(placed: Projected, bounds: Bounds): boolean {
  const halfWidth = bounds.halfWidth * placed.pxPerMetre;
  return (
    placed.x + halfWidth > -MAX_X &&
    placed.x - halfWidth < MAX_X &&
    placed.y - bounds.top * placed.pxPerMetre < MAX_Y &&
    placed.y - bounds.bottom * placed.pxPerMetre > -MAX_Y
  );
}
