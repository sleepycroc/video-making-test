import {Line, Node} from '@motion-canvas/2d';
import {createComputed} from '@motion-canvas/core';

import type {Vec3} from '../math/vec3';
import {trees, type Fern} from '../spec';
import {css, hazed, palette, shaded, stroke, twoTone, varied, type Rgb} from '../style/tokens';
import {viewDepth} from '../world/camera';
import type {DepthItem} from '../world/depth';
import {Billboard} from '../world/nodes';
import type {Shot} from '../world/shot';

const BLADES = 7;
const BLADE_HALF_WIDTH_RAD = 0.1;
const ROOT_SHARE = 0.13;

const polar = (reach: number, angle: number): [number, number] => [
  Math.cos(angle) * reach,
  Math.sin(angle) * reach,
];

function fanOutline(size: number, lean: number): [number, number][] {
  const outline: [number, number][] = [];
  const step = (Math.PI * 0.8) / (BLADES - 1);
  for (let blade = 0; blade < BLADES; blade++) {
    const across = blade / (BLADES - 1);
    const angle = Math.PI * 0.1 + step * blade + lean;
    const reach = size * (0.6 + 0.4 * Math.sin(across * Math.PI));
    // Outer blades arch away from the centre, like fronds under their own weight.
    const tip = angle + (across - 0.5) * 0.6;
    outline.push(
      polar(size * ROOT_SHARE, angle - step / 2),
      polar(reach * 0.5, angle - BLADE_HALF_WIDTH_RAD),
      polar(reach, tip),
      polar(reach * 0.5, angle + BLADE_HALF_WIDTH_RAD),
    );
  }
  outline.push(polar(size * ROOT_SHARE, Math.PI * 0.9 + lean + step / 2));
  return outline;
}

function FernNode({shot, fern}: {readonly shot: Shot; readonly fern: Fern}): Node {
  const base: Vec3 = [fern.x, 0, fern.z];
  const depth = createComputed(() => viewDepth(shot.camera(), base));
  const tone = (color: Rgb) => (): string => css(hazed(color, depth()));
  const frond = varied(palette.fern, fern.tint);
  const size = fern.size * 1.2;
  return (
    <Billboard shot={shot} at={base} bounds={{halfWidth: size, bottom: 0, top: size}}>
      <Line
        closed
        points={fanOutline(size, fern.tint * 0.16)}
        radius={size * 0.03}
        fill={twoTone([-size, size], tone(varied(palette.fernLit, fern.tint)), tone(frond))}
        stroke={tone(shaded(frond, 0.55))}
        lineWidth={stroke.hair}
        lineJoin="round"
      />
    </Billboard>
  );
}

export function undergrowth(shot: Shot): DepthItem[] {
  return trees.ferns.map(fern => ({z: fern.z, node: <FernNode shot={shot} fern={fern} />}));
}
