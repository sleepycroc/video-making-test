import sceneJson from '../../shared/scene.json';
import timelineJson from '../../shared/timeline.json';
import {normalize, type Vec3} from './math/vec3';

export class SpecError extends Error {
  public constructor(field: string, detail: string) {
    super(`shared spec: ${field} ${detail}`);
    this.name = 'SpecError';
  }
}

function vec3(field: string, value: readonly number[]): Vec3 {
  const [x, y, z] = value;
  if (value.length !== 3 || x === undefined || y === undefined || z === undefined) {
    throw new SpecError(field, 'must be [x, y, z]');
  }
  return [x, y, z];
}

export type TreeKind = 'pine' | 'broadleaf';

export interface Tree {
  readonly kind: TreeKind;
  readonly x: number;
  readonly z: number;
  readonly height: number;
  readonly trunkRadius: number;
  readonly canopyRadius: number;
  /** -1..1 colour variation. */
  readonly tint: number;
}

interface RawTree {
  readonly kind: string;
  readonly x: number;
  readonly z: number;
  readonly height: number;
  readonly trunk_radius: number;
  readonly canopy_radius: number;
  readonly tint: number;
}

function tree(field: string, raw: RawTree): Tree {
  if (raw.kind !== 'pine' && raw.kind !== 'broadleaf') {
    throw new SpecError(field, `has unknown kind "${raw.kind}"`);
  }
  return {
    kind: raw.kind,
    x: raw.x,
    z: raw.z,
    height: raw.height,
    trunkRadius: raw.trunk_radius,
    canopyRadius: raw.canopy_radius,
    tint: raw.tint,
  };
}

export interface Fern {
  readonly x: number;
  readonly z: number;
  readonly size: number;
  readonly tint: number;
}

export interface FrameState {
  readonly t: number;
  readonly camPos: Vec3;
  readonly camTarget: Vec3;
  readonly locoFrontX: number;
  readonly wheelAngle: number;
}

export const scene = sceneJson;

export const toSun: Vec3 = normalize(vec3('sun.direction_to_sun', sceneJson.sun.direction_to_sun));

export const trees: {
  readonly background: readonly Tree[];
  readonly foreground: readonly Tree[];
  readonly ferns: readonly Fern[];
} = {
  background: sceneJson.trees.background.map((raw, i) => tree(`trees.background[${i}]`, raw)),
  foreground: sceneJson.trees.foreground_framing.map((raw, i) =>
    tree(`trees.foreground_framing[${i}]`, raw),
  ),
  ferns: sceneJson.trees.ferns,
};

export const frames: readonly FrameState[] = timelineJson.frames.map((row, index) => {
  if (row.frame !== index) {
    throw new SpecError(`timeline.frames[${index}]`, `is labelled frame ${row.frame}`);
  }
  return {
    t: row.t,
    camPos: vec3(`timeline.frames[${index}].cam_pos`, row.cam_pos),
    camTarget: vec3(`timeline.frames[${index}].cam_target`, row.cam_target),
    locoFrontX: row.loco_front_x,
    wheelAngle: row.wheel_angle_rad,
  };
});

if (frames.length !== sceneJson.output.frames) {
  throw new SpecError('timeline.frames', `has ${frames.length} rows, expected ${sceneJson.output.frames}`);
}

export function frameAt(index: number): FrameState {
  const state = frames[index];
  if (state === undefined) {
    throw new SpecError('timeline.frames', `has no frame ${index}`);
  }
  return state;
}
