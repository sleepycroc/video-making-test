import {Node} from '@motion-canvas/2d';

import {palette, shaded, stroke, sunlit} from '../../style/tokens';
import {AHEAD, BEHIND, CAB_HALF_WIDTH, DOWN, parts} from './dims';
import {Face, rectXY, rectXZ, rectYZ, Stroke, type Loco} from './kit';

const {cab} = parts;
const ROOF = {thickness: 0.12, overhangX: 0.15, half: CAB_HALF_WIDTH + 0.1} as const;
const ROOF_BOTTOM = cab.height_to - ROOF.thickness;
const ROOF_FRONT = cab.x_from + ROOF.overhangX;
const ROOF_REAR = cab.x_to - ROOF.overhangX;
const SIDE_WINDOW = {inset: 0.31, bottom: 1.5, top: 2.2} as const;
const DOORWAY = {bottom: 0.82, top: 2.14, half: 0.38} as const;
const WAIST_HEIGHT = 1.22;

function Roof({loco}: {readonly loco: Loco}): Node {
  return (
    <Node>
      <Face
        loco={loco}
        facing={AHEAD}
        local={rectYZ(ROOF_FRONT, ROOF_BOTTOM, cab.height_to, -ROOF.half, ROOF.half)}
        fill={palette.roof}
      />
      <Face
        loco={loco}
        facing={BEHIND}
        local={rectYZ(ROOF_REAR, ROOF_BOTTOM, cab.height_to, ROOF.half, -ROOF.half)}
        fill={palette.roof}
      />
      <Face
        loco={loco}
        local={rectXY(ROOF_REAR, ROOF_FRONT, ROOF_BOTTOM, cab.height_to, ROOF.half)}
        fill={palette.roof}
      />
      <Stroke
        loco={loco}
        color={palette.sun}
        width={stroke.hair}
        local={[
          [ROOF_REAR + 0.03, cab.height_to - 0.02, ROOF.half],
          [ROOF_FRONT - 0.03, cab.height_to - 0.02, ROOF.half],
        ]}
      />
    </Node>
  );
}

/** The roof's underside goes first: the walls then hide all of it but the overhang. */
export function Cab({loco}: {readonly loco: Loco}): Node {
  return (
    <Node>
      <Face
        loco={loco}
        facing={DOWN}
        local={rectXZ(ROOF_REAR, ROOF_FRONT, ROOF_BOTTOM, -ROOF.half, ROOF.half)}
        fill={shaded(palette.roof, 0.4)}
      />
      <Face
        loco={loco}
        local={rectXY(cab.x_to, cab.x_from, cab.height_from, cab.height_to, CAB_HALF_WIDTH)}
        fill={palette.cab}
      />
      <Face
        loco={loco}
        local={rectXY(
          cab.x_to + SIDE_WINDOW.inset,
          cab.x_from - SIDE_WINDOW.inset,
          SIDE_WINDOW.bottom,
          SIDE_WINDOW.top,
          CAB_HALF_WIDTH,
        )}
        fill={palette.window}
        radius={0.06}
      />
      <Stroke
        loco={loco}
        color={shaded(palette.cab, 0.55)}
        local={[
          [cab.x_to + 0.12, WAIST_HEIGHT, CAB_HALF_WIDTH],
          [cab.x_from - 0.12, WAIST_HEIGHT, CAB_HALF_WIDTH],
        ]}
      />
      <Face
        loco={loco}
        facing={BEHIND}
        local={rectYZ(cab.x_to, cab.height_from, cab.height_to, CAB_HALF_WIDTH, -CAB_HALF_WIDTH)}
        fill={sunlit(palette.cab, 0.14)}
      />
      <Face
        loco={loco}
        facing={BEHIND}
        local={rectYZ(cab.x_to, DOORWAY.bottom, DOORWAY.top, DOORWAY.half, -DOORWAY.half)}
        fill={palette.window}
        width={stroke.thin}
      />
      <Roof loco={loco} />
    </Node>
  );
}
