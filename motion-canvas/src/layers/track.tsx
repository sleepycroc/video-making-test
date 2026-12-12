import {Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import type {Vec3} from '../math/vec3';
import {scene} from '../spec';
import {css, hazed, mix, palette, shaded, stroke, type Rgb} from '../style/tokens';
import {FOCAL_PX, viewDepth} from '../world/camera';
import type {DepthItem} from '../world/depth';
import {WorldPolygon} from '../world/nodes';
import type {Shot} from '../world/shot';

const {from_x: FROM_X, to_x: TO_X, width_m: PATH_WIDTH} = scene.path;
const {rail_height_m: RAIL_HEIGHT, sleeper_spacing_m: SLEEPER_SPACING} = scene.rails;
const [SLEEPER_LENGTH = 0, SLEEPER_HEIGHT = 0, SLEEPER_SPAN = 0] = scene.rails.sleeper_size_m;
const RAIL_HALF_WIDTH = 0.035;
const BALLAST_HALF_WIDTH = SLEEPER_SPAN / 2 + 0.25;

const strip = (zFar: number, zNear: number, y = 0): Vec3[] => [
  [FROM_X, y, zFar],
  [TO_X, y, zFar],
  [TO_X, y, zNear],
  [FROM_X, y, zNear],
];

export function TrackBed({shot}: {readonly shot: Shot}): Node {
  const focusDepth = createComputed(() => viewDepth(shot.camera(), shot.state().camTarget));
  const atFocus = (color: Rgb) => (): string => css(hazed(color, focusDepth()));
  const sleeperCount = Math.floor((TO_X - FROM_X) / SLEEPER_SPACING) + 1;

  return (
    <Node>
      <WorldPolygon
        shot={shot}
        world={strip(-PATH_WIDTH / 2, PATH_WIDTH / 2)}
        fill={atFocus(palette.path)}
        stroke={atFocus(shaded(palette.path, 0.55))}
        lineWidth={() => (stroke.regular * FOCAL_PX) / focusDepth()}
      />
      <WorldPolygon
        shot={shot}
        world={strip(-BALLAST_HALF_WIDTH, BALLAST_HALF_WIDTH)}
        fill={atFocus(mix(palette.path, palette.rail, 0.38))}
      />
      {Array.from({length: sleeperCount}, (_, index) => {
        const x = FROM_X + index * SLEEPER_SPACING;
        const [x0, x1] = [x - SLEEPER_LENGTH / 2, x + SLEEPER_LENGTH / 2];
        const [zFar, zNear] = [-SLEEPER_SPAN / 2, SLEEPER_SPAN / 2];
        const depth = createComputed(() => viewDepth(shot.camera(), [x, 0, 0]));
        return (
          <Node>
            <WorldPolygon
              shot={shot}
              world={[
                [x0, SLEEPER_HEIGHT, zFar],
                [x1, SLEEPER_HEIGHT, zFar],
                [x1, SLEEPER_HEIGHT, zNear],
                [x0, SLEEPER_HEIGHT, zNear],
              ]}
              fill={() => css(hazed(palette.sleeper, depth()))}
            />
            <WorldPolygon
              shot={shot}
              world={[
                [x0, 0, zNear],
                [x1, 0, zNear],
                [x1, SLEEPER_HEIGHT, zNear],
                [x0, SLEEPER_HEIGHT, zNear],
              ]}
              fill={() => css(hazed(shaded(palette.sleeper, 0.45), depth()))}
            />
          </Node>
        );
      })}
    </Node>
  );
}

function Rail({shot, z}: {readonly shot: Shot; readonly z: number}): Node {
  const focusDepth = createComputed(() => viewDepth(shot.camera(), shot.state().camTarget));
  const [zFar, zNear] = [z - RAIL_HALF_WIDTH, z + RAIL_HALF_WIDTH];
  return (
    <Node>
      <WorldPolygon
        shot={shot}
        world={[
          [FROM_X, 0, zNear],
          [TO_X, 0, zNear],
          [TO_X, RAIL_HEIGHT, zNear],
          [FROM_X, RAIL_HEIGHT, zNear],
        ]}
        fill={() => css(hazed(shaded(palette.rail, 0.58), focusDepth()))}
      />
      <WorldPolygon
        shot={shot}
        world={strip(zFar, zNear, RAIL_HEIGHT)}
        fill={() => css(hazed(mix(palette.rail, palette.glow, 0.72), focusDepth()))}
      />
    </Node>
  );
}

export function rails(shot: Shot): DepthItem[] {
  return scene.rails.rail_z.map(z => ({z, node: <Rail shot={shot} z={z} />}));
}
