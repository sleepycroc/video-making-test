import {Circle, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import type {Vec3} from '../math/vec3';
import {frameAt, scene} from '../spec';
import {css, mix, palette, shaded} from '../style/tokens';
import type {DepthItem} from '../world/depth';
import {Billboard} from '../world/nodes';
import type {Shot} from '../world/shot';

const SMOKE = scene.smoke;
const {chimney} = scene.locomotive.parts;
const SPEED = scene.locomotive.speed_mps;
/** Front x at t = 0, recovered from the timeline so the chimney path matches the table. */
const FRONT_X0 = frameAt(0).locoFrontX - SPEED * frameAt(0).t;
const PUFF_COUNT =
  Math.floor((SMOKE.emit_to_t - SMOKE.emit_from_t) / SMOKE.emit_interval_s + 1e-9) + 1;

const LOBES = 5;
const OUTLINE_M = 0.04;
const OUTLINE_FADE_S = 1.1;
/** Ages between which a puff's shaded underside washes out, so old puffs merge into one cloud. */
const SHADING_FADE_S = [0.4, 2.4] as const;
/** Unit vector toward the sun as it appears on screen (up and to the left), in puff-local space. */
const SUNWARD: readonly [number, number] = [-0.85, 0.52];

interface Puff {
  readonly centre: Vec3;
  readonly radius: number;
  readonly opacity: number;
  readonly age: number;
}

/**
 * scene.json -> smoke, for puff k emitted at te = emit_from_t + emit_interval_s * k:
 *   x = chimney_x(te) - 0.6a + 0.3 sin(1.7k),  y = 2.6 + 1.8a / (1 + 0.35a),
 *   z = 0.35a + 0.3 cos(2.3k),  radius = 0.35 + 0.55a,
 *   opacity = min(1, a / 0.1) * 0.85 exp(-a / 2.2), drawn only for 0 <= a < lifetime.
 */
function puffAt(k: number, t: number): Puff {
  const emitted = SMOKE.emit_from_t + SMOKE.emit_interval_s * k;
  const elapsed = t - emitted;
  const alive = elapsed >= 0 && elapsed < SMOKE.lifetime_s;
  const age = Math.min(Math.max(elapsed, 0), SMOKE.lifetime_s);
  const chimneyX = FRONT_X0 + SPEED * emitted + chimney.x;
  return {
    age,
    centre: [
      chimneyX - 0.6 * age + 0.3 * Math.sin(1.7 * k),
      chimney.top_height + (1.8 * age) / (1 + 0.35 * age),
      0.35 * age + 0.3 * Math.cos(2.3 * k),
    ],
    radius: 0.35 + 0.55 * age,
    opacity: alive ? Math.min(1, age / 0.1) * 0.85 * Math.exp(-age / 2.2) : 0,
  };
}

function UnitCloud({k, fill}: {readonly k: number; readonly fill: string | (() => string)}): Node {
  return (
    <Node>
      <Circle size={1.6} fill={fill} />
      {Array.from({length: LOBES}, (_, lobe) => {
        const angle = (lobe / LOBES) * Math.PI * 2 + k * 0.9 + 0.5 * Math.sin(k * 1.3 + lobe * 2.1);
        const radius = 0.4 + 0.09 * Math.sin(k * 2.7 + lobe * 1.9);
        return (
          <Circle
            position={[Math.cos(angle) * 0.52, Math.sin(angle) * 0.52]}
            size={radius * 2}
            fill={fill}
          />
        );
      })}
    </Node>
  );
}

function PuffNode({shot, k}: {readonly shot: Shot; readonly k: number}): Node {
  const puff = createComputed(() => puffAt(k, shot.state().t));
  const edge = shaded(palette.smokeShadow, 0.42);
  const underside = createComputed(() => {
    const [from, to] = SHADING_FADE_S;
    const washed = Math.min(1, Math.max(0, (puff().age - from) / (to - from)));
    return mix(palette.smokeShadow, palette.smokeLit, washed * 0.8);
  });
  return (
    <Billboard
      shot={shot}
      at={() => puff().centre}
      bounds={() => {
        const reach = puff().radius * 1.15;
        return {halfWidth: reach, bottom: -reach, top: reach};
      }}
      opacity={() => puff().opacity}
    >
      <Node scale={() => puff().radius}>
        <Node scale={() => 1 + OUTLINE_M / puff().radius}>
          <UnitCloud
            k={k}
            fill={() => css(mix(edge, underside(), Math.min(1, puff().age / OUTLINE_FADE_S)))}
          />
        </Node>
        <UnitCloud k={k} fill={() => css(underside())} />
        <Node position={[SUNWARD[0] * 0.06, SUNWARD[1] * 0.06]} scale={0.93}>
          <UnitCloud k={k} fill={css(palette.smokeLit)} />
        </Node>
      </Node>
    </Billboard>
  );
}

export function smoke(shot: Shot): DepthItem[] {
  // Older puffs have drifted toward the lens, so the youngest are painted first.
  const youngestFirst = Array.from({length: PUFF_COUNT}, (_, index) => PUFF_COUNT - 1 - index);
  return [
    {
      z: 1,
      node: (
        <Node>
          {youngestFirst.map(k => (
            <PuffNode shot={shot} k={k} />
          ))}
        </Node>
      ),
    },
  ];
}
