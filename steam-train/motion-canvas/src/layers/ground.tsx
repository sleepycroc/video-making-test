import {Gradient, Node, Rect} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import {seeded} from '../math/random';
import type {Vec3} from '../math/vec3';
import {scene} from '../spec';
import {css, hazed, mix, palette} from '../style/tokens';
import {FOCAL_PX, horizonY, VIEW_HEIGHT, VIEW_WIDTH, viewDepth} from '../world/camera';
import {WorldPolygon} from '../world/nodes';
import type {Shot} from '../world/shot';

const FLOOR_STOP_DEPTHS_M = [400, 90, 55, 36, 24, 16, 11, 7.5, 5, 3.4] as const;
const MOSS_PATCHES = 90;
const MOSS_CORNERS = 12;
const PATH_CLEARANCE_M = scene.path.width_m / 2 + 0.5;

function floorGradient(horizon: number, cameraHeight: number): Gradient {
  const height = VIEW_HEIGHT / 2 - horizon;
  return new Gradient({
    type: 'linear',
    from: [0, -height / 2],
    to: [0, height / 2],
    stops: [
      {offset: 0, color: css(palette.horizonHaze)},
      ...FLOOR_STOP_DEPTHS_M.map(depth => ({
        offset: Math.min(1, (FOCAL_PX * cameraHeight) / depth / height),
        color: css(hazed(palette.floor, depth)),
      })),
    ],
  });
}

interface MossPatch {
  readonly outline: readonly Vec3[];
  readonly centre: Vec3;
  readonly blend: number;
}

function mossPatches(): MossPatch[] {
  const random = seeded(1907);
  const patches: MossPatch[] = [];
  while (patches.length < MOSS_PATCHES) {
    const x = -50 + random() * 96;
    const z = -34 + random() * 42;
    const radius = 0.5 + random() * 1.9;
    const squash = 0.55 + random() * 0.35;
    const blend = random();
    if (Math.abs(z) < PATH_CLEARANCE_M + radius * squash) {
      continue;
    }
    const outline: Vec3[] = [];
    for (let corner = 0; corner < MOSS_CORNERS; corner++) {
      const angle = (corner / MOSS_CORNERS) * Math.PI * 2;
      const wobble = 0.78 + 0.22 * Math.sin(corner * 2.3 + blend * 9);
      outline.push([
        x + Math.cos(angle) * radius * wobble,
        0,
        z + Math.sin(angle) * radius * squash * wobble,
      ]);
    }
    patches.push({outline, centre: [x, 0, z], blend});
  }
  return patches;
}

export function Ground({shot}: {readonly shot: Shot}): Node {
  const horizon = createComputed(() => horizonY(shot.camera()));
  const height = (): number => VIEW_HEIGHT / 2 - horizon();
  return (
    <Node>
      <Rect
        y={() => horizon() + height() / 2}
        width={VIEW_WIDTH}
        height={height}
        fill={() => floorGradient(horizon(), shot.camera().pos[1])}
      />
      {mossPatches().map(patch => (
        <WorldPolygon
          shot={shot}
          world={patch.outline}
          radius={40}
          fill={() =>
            css(
              hazed(
                mix(palette.moss, palette.floor, patch.blend * 0.6),
                viewDepth(shot.camera(), patch.centre),
              ),
            )
          }
        />
      ))}
    </Node>
  );
}
