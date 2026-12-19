import {Gradient, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import type {Vec3} from '../math/vec3';
import {scene} from '../spec';
import {alpha, css, palette} from '../style/tokens';
import {project} from '../world/camera';
import type {DepthItem} from '../world/depth';
import {WorldPolygon} from '../world/nodes';
import type {Shot} from '../world/shot';

const CURTAINS = [
  {z: -6.5, density: 0.55},
  {z: -12, density: 0.75},
  {z: -19, density: 0.9},
  {z: -27, density: 1},
  {z: -36, density: 1},
] as const;
const HEIGHT_M = scene.fog.height_falloff_m;
const HALF_SPAN_M = 160;

function Curtain({shot, z, density}: {shot: Shot; z: number; density: number}): Node {
  const fill = createComputed((): Gradient | null => {
    const camera = shot.camera();
    // The column of the curtain that the lens points at carries the fade.
    const x = camera.pos[0] + ((z - camera.pos[2]) * camera.forward[0]) / camera.forward[2];
    const foot = project(camera, [x, 0, z]);
    const crest = project(camera, [x, HEIGHT_M, z]);
    if (foot === null || crest === null) {
      return null;
    }
    return new Gradient({
      type: 'linear',
      from: [foot.x, foot.y],
      to: [crest.x, crest.y],
      stops: [
        {offset: 0, color: css(palette.fog, alpha.mist * density)},
        {offset: 0.45, color: css(palette.fog, alpha.mist * density * 0.45)},
        {offset: 1, color: css(palette.fog, 0)},
      ],
    });
  });
  const sheet: Vec3[] = [
    [-HALF_SPAN_M, 0, z],
    [HALF_SPAN_M, 0, z],
    [HALF_SPAN_M, HEIGHT_M, z],
    [-HALF_SPAN_M, HEIGHT_M, z],
  ];
  return <WorldPolygon shot={shot} world={sheet} fill={fill} />;
}

export function mist(shot: Shot): DepthItem[] {
  return CURTAINS.map(curtain => ({
    z: curtain.z,
    node: <Curtain shot={shot} z={curtain.z} density={curtain.density} />,
  }));
}
