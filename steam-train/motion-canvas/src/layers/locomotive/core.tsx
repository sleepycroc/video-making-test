import {Node} from '@motion-canvas/2d';

import type {Vec3} from '../../math/vec3';
import {mix, palette, shaded, stroke, sunlit} from '../../style/tokens';
import {
  AHEAD,
  BOILER_BOTTOM,
  BOILER_TOP,
  CAB_HALF_WIDTH,
  parts,
  PLATE_HALF_WIDTH,
  UP,
} from './dims';
import {arcXY, arcYZ, Face, rectXY, rectXZ, rectYZ, Stroke, type Loco} from './kit';

const {boiler, smokebox_door: door, chimney, steam_dome: dome, cab, footplate, headlamp} = parts;

const boilerAxis = (x: number): Vec3 => [x, boiler.center_height, 0];
/** A point on the boiler shell; angle 0 is the top, a quarter turn is the side nearest the lens. */
const onBoiler = (x: number, angle: number): Vec3 => [
  x,
  boiler.center_height + Math.cos(angle) * boiler.radius,
  Math.sin(angle) * boiler.radius,
];
const SHEEN = {from: 0.5, to: 0.86, x0: boiler.x_to + 0.12, x1: boiler.x_from - 0.14} as const;
const BAND_XS = [-0.46, -1.45, -2.6, -3.22] as const;
const SPECTACLE = {height: 2.24, offsetZ: 0.42, radius: 0.15} as const;
const DOME_SEAT: Vec3 = [dome.x, BOILER_TOP - 0.04, 0];
export const LAMP_LENS: Vec3 = [headlamp.x + 0.03, headlamp.height, 0];

function chimneyOutline(): Vec3[] {
  const {x, radius, top_radius: flare, base_height: base, top_height: top} = chimney;
  const profile: readonly (readonly [number, number])[] = [
    [radius, base],
    [radius, top - 0.3],
    [flare, top - 0.1],
    [flare, top],
  ];
  const right = profile.map(([dx, y]): Vec3 => [x + dx, y, 0]);
  const left = profile.map(([dx, y]): Vec3 => [x - dx, y, 0]).reverse();
  return [...right, ...left];
}

function Boiler({loco}: {readonly loco: Loco}): Node {
  return (
    <Node>
      <Face
        loco={loco}
        local={rectXY(boiler.x_to, boiler.x_from, BOILER_BOTTOM, BOILER_TOP, 0)}
        fill={palette.boiler}
      />
      <Face
        loco={loco}
        local={arcYZ(boilerAxis(boiler.x_from), {radius: boiler.radius})}
        fill={palette.boiler}
      />
      <Face
        loco={loco}
        local={[
          onBoiler(SHEEN.x0, SHEEN.from),
          onBoiler(SHEEN.x1, SHEEN.from),
          onBoiler(SHEEN.x1, SHEEN.to),
          onBoiler(SHEEN.x0, SHEEN.to),
        ]}
        fill={mix(palette.boiler, palette.fog, 0.3)}
        outline={null}
      />
      {BAND_XS.map(x => (
        <Stroke
          loco={loco}
          color={palette.brass}
          local={arcYZ(boilerAxis(x), {radius: boiler.radius, from: 0, to: Math.PI, segments: 12})}
        />
      ))}
      <Stroke
        loco={loco}
        color={palette.sun}
        width={stroke.hair}
        local={[
          [boiler.x_to + 0.06, BOILER_TOP - 0.02, 0],
          [boiler.x_from - 0.04, BOILER_TOP - 0.02, 0],
        ]}
      />
      <Face
        loco={loco}
        facing={AHEAD}
        local={arcYZ(boilerAxis(door.x), {radius: door.radius})}
        fill={palette.door}
      />
      <Face
        loco={loco}
        facing={AHEAD}
        local={arcYZ(boilerAxis(door.x), {radius: 0.09, segments: 10})}
        fill={palette.brass}
        width={stroke.thin}
      />
    </Node>
  );
}

function Fittings({loco}: {readonly loco: Loco}): Node {
  const chimneyEdge = chimney.x - chimney.radius + 0.03;
  return (
    <Node>
      <Face loco={loco} local={chimneyOutline()} fill={palette.chimney} radius={0.03} />
      <Stroke
        loco={loco}
        color={palette.sun}
        width={stroke.hair}
        local={[
          [chimneyEdge, chimney.base_height + 0.12, 0],
          [chimneyEdge, chimney.top_height - 0.32, 0],
        ]}
      />
      <Face
        loco={loco}
        local={arcXY(DOME_SEAT, {radius: dome.radius, from: 0, to: Math.PI, segments: 14})}
        fill={palette.brass}
      />
      <Stroke
        loco={loco}
        color={palette.glow}
        local={arcXY(DOME_SEAT, {radius: dome.radius * 0.66, from: 1.75, to: 2.6, segments: 6})}
      />
      <Face
        loco={loco}
        local={rectXY(boiler.x_from - 0.02, LAMP_LENS[0], headlamp.height - 0.17, headlamp.height + 0.17, 0)}
        fill={palette.roof}
        radius={0.04}
      />
      <Face
        loco={loco}
        facing={AHEAD}
        local={arcYZ(LAMP_LENS, {radius: 0.14, segments: 12})}
        fill={palette.lamp}
        width={stroke.thin}
      />
    </Node>
  );
}

/** Everything on the locomotive's centre line: drawn before the near wheels and the cab side. */
export function Core({loco}: {readonly loco: Loco}): Node {
  return (
    <Node>
      <Face
        loco={loco}
        facing={AHEAD}
        local={rectYZ(cab.x_from, cab.height_from, cab.height_to, -CAB_HALF_WIDTH, CAB_HALF_WIDTH)}
        fill={shaded(palette.cab, 0.3)}
      />
      {[-SPECTACLE.offsetZ, SPECTACLE.offsetZ].map(z => (
        <Face
          loco={loco}
          facing={AHEAD}
          local={arcYZ([cab.x_from, SPECTACLE.height, z], {radius: SPECTACLE.radius, segments: 14})}
          fill={palette.window}
          width={stroke.thin}
        />
      ))}
      <Face
        loco={loco}
        facing={UP}
        local={rectXZ(
          footplate.x_from,
          footplate.x_to,
          footplate.height_to,
          -PLATE_HALF_WIDTH,
          PLATE_HALF_WIDTH,
        )}
        fill={sunlit(palette.footplate, 0.22)}
      />
      <Boiler loco={loco} />
      <Fittings loco={loco} />
    </Node>
  );
}
