import {Circle, Gradient, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import type {Vec3} from '../../math/vec3';
import {scene} from '../../spec';
import {css, palette} from '../../style/tokens';
import {project} from '../../world/camera';
import type {DepthItem} from '../../world/depth';
import {Billboard, WorldPolygon} from '../../world/nodes';
import type {Shot} from '../../world/shot';
import {NearSide} from './chassis';
import {Core, LAMP_LENS} from './core';
import {createLoco, type Loco} from './kit';
import {WheelSet} from './wheels';

const [FAR_WHEEL_Z = 0, NEAR_WHEEL_Z = 0] = scene.locomotive.parts.drive_wheels.z;
const HALO_RADIUS_M = 0.75;
const BEAM = {length: 6, spread: 1.25} as const;

function LampGlow({loco}: {readonly loco: Loco}): Node {
  const lens = (): Vec3 => loco.toWorld(LAMP_LENS);
  const beamEnd = (): Vec3 => loco.toWorld([LAMP_LENS[0] + BEAM.length, LAMP_LENS[1], 0]);
  const beamFill = createComputed((): Gradient | null => {
    const from = project(loco.shot.camera(), lens());
    const to = project(loco.shot.camera(), beamEnd());
    if (from === null || to === null) {
      return null;
    }
    return new Gradient({
      type: 'linear',
      from: [from.x, from.y],
      to: [to.x, to.y],
      stops: [
        {offset: 0, color: css(palette.lamp, 0.42)},
        {offset: 1, color: css(palette.lamp, 0)},
      ],
    });
  });

  return (
    <Node>
      <WorldPolygon
        shot={loco.shot}
        world={() => [
          lens(),
          loco.toWorld([LAMP_LENS[0] + BEAM.length, LAMP_LENS[1] + BEAM.spread * 0.6, 0]),
          loco.toWorld([LAMP_LENS[0] + BEAM.length, LAMP_LENS[1] - BEAM.spread, 0]),
        ]}
        fill={beamFill}
      />
      <Billboard
        shot={loco.shot}
        at={lens}
        bounds={{halfWidth: HALO_RADIUS_M, bottom: -HALO_RADIUS_M, top: HALO_RADIUS_M}}
      >
        <Circle
          size={HALO_RADIUS_M * 2}
          fill={
            new Gradient({
              type: 'radial',
              toRadius: HALO_RADIUS_M,
              stops: [
                {offset: 0, color: css(palette.glow, 0.95)},
                {offset: 0.2, color: css(palette.lamp, 0.55)},
                {offset: 1, color: css(palette.lamp, 0)},
              ],
            })
          }
        />
      </Billboard>
    </Node>
  );
}

export function locomotive(shot: Shot): DepthItem[] {
  const loco = createLoco(shot);
  const nearWheels = <WheelSet loco={loco} z={NEAR_WHEEL_Z} crankPhaseRad={0} shade={0} />;
  return [
    {
      z: FAR_WHEEL_Z,
      node: <WheelSet loco={loco} z={FAR_WHEEL_Z} crankPhaseRad={Math.PI / 2} shade={0.5} />,
    },
    {z: 0, node: <Core loco={loco} />},
    {z: NEAR_WHEEL_Z, node: <NearSide loco={loco} wheels={nearWheels} />},
    {z: NEAR_WHEEL_Z + 0.3, node: <LampGlow loco={loco} />},
  ];
}
