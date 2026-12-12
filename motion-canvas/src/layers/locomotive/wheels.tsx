import {Node} from '@motion-canvas/2d';

import type {Vec3} from '../../math/vec3';
import {scene} from '../../spec';
import {palette, shaded, stroke, sunlit, type Rgb} from '../../style/tokens';
import {arcXY, Face, Stroke, type Loco} from './kit';

const WHEELS = scene.locomotive.parts.drive_wheels;
const RADIUS = WHEELS.radius;
const SPOKE_PAIRS = 4;
const CRANK_M = 0.2;
const ROD_HALF_HEIGHT_M = 0.05;
const ROD_OVERHANG_M = 0.12;

export interface WheelSetProps {
  readonly loco: Loco;
  readonly z: number;
  readonly crankPhaseRad: number;
  readonly shade: number;
}

/** A wheel rolling toward +x turns clockwise as seen from +z, hence the minus sign. */
const turn = (loco: Loco, crankPhaseRad: number): number =>
  crankPhaseRad - loco.shot.state().wheelAngle;

function Wheel({loco, x, z, crankPhaseRad, shade}: WheelSetProps & {readonly x: number}): Node {
  const centre: Vec3 = [x, RADIUS, z];
  const dim = (color: Rgb): Rgb => shaded(color, shade);
  return (
    <Node>
      <Face loco={loco} local={arcXY(centre, {radius: RADIUS})} fill={dim(palette.rim)} />
      <Face
        loco={loco}
        local={arcXY(centre, {radius: RADIUS * 0.8})}
        fill={dim(palette.wheel)}
        outline={dim(shaded(palette.wheel, 0.5))}
        width={stroke.thin}
      />
      {Array.from({length: SPOKE_PAIRS}, (_, index) => (
        <Stroke
          loco={loco}
          color={dim(palette.rim)}
          width={stroke.regular}
          local={() => {
            const angle = turn(loco, crankPhaseRad) + (index * Math.PI) / SPOKE_PAIRS;
            const reach = RADIUS * 0.76;
            const [dx, dy] = [Math.cos(angle) * reach, Math.sin(angle) * reach];
            return [
              [x + dx, RADIUS + dy, z],
              [x - dx, RADIUS - dy, z],
            ];
          }}
        />
      ))}
      <Face loco={loco} local={arcXY(centre, {radius: RADIUS * 0.22, segments: 14})} fill={dim(palette.rim)} />
    </Node>
  );
}

function CouplingRod({loco, z, crankPhaseRad, shade}: WheelSetProps): Node {
  const front = Math.max(...WHEELS.x);
  const rear = Math.min(...WHEELS.x);
  const steel = shaded(sunlit(palette.rail, 0.35), shade);
  const pin = (): readonly [number, number] => {
    const angle = turn(loco, crankPhaseRad);
    return [Math.cos(angle) * CRANK_M, RADIUS + Math.sin(angle) * CRANK_M];
  };
  return (
    <Node>
      <Face
        loco={loco}
        fill={steel}
        width={stroke.thin}
        radius={ROD_HALF_HEIGHT_M}
        local={() => {
          const [dx, y] = pin();
          return [
            [rear + dx - ROD_OVERHANG_M, y - ROD_HALF_HEIGHT_M, z],
            [front + dx + ROD_OVERHANG_M, y - ROD_HALF_HEIGHT_M, z],
            [front + dx + ROD_OVERHANG_M, y + ROD_HALF_HEIGHT_M, z],
            [rear + dx - ROD_OVERHANG_M, y + ROD_HALF_HEIGHT_M, z],
          ];
        }}
      />
      {WHEELS.x.map(x => (
        <Face
          loco={loco}
          fill={shaded(palette.rim, shade)}
          width={stroke.hair}
          local={() => {
            const [dx, y] = pin();
            return arcXY([x + dx, y, z], {radius: 0.07, segments: 10});
          }}
        />
      ))}
    </Node>
  );
}

export function WheelSet(props: WheelSetProps): Node {
  const rodZ = props.z + Math.sign(props.z) * 0.08;
  return (
    <Node>
      {WHEELS.x.map(x => (
        <Wheel {...props} x={x} />
      ))}
      <CouplingRod {...props} z={rodZ} />
    </Node>
  );
}
