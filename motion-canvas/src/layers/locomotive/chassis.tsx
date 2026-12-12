import {Node} from '@motion-canvas/2d';

import {normalize} from '../../math/vec3';
import {palette, shaded, sunlit} from '../../style/tokens';
import {Cab} from './cab';
import {AHEAD, BEHIND, parts, PLATE_HALF_WIDTH} from './dims';
import {Face, rectXY, rectYZ, Stroke, type Loco} from './kit';

const {cowcatcher, footplate} = parts;
const SLAT_ZS = [-PLATE_HALF_WIDTH / 2, 0, PLATE_HALF_WIDTH / 2] as const;

function Cowcatcher({loco}: {readonly loco: Loco}): Node {
  const {x_from: tip, x_to: back, height_to: height} = cowcatcher;
  const slope = normalize([height, tip - back, 0]);
  return (
    <Node>
      <Face
        loco={loco}
        facing={slope}
        local={[
          [tip, 0, -PLATE_HALF_WIDTH],
          [tip, 0, PLATE_HALF_WIDTH],
          [back, height, PLATE_HALF_WIDTH],
          [back, height, -PLATE_HALF_WIDTH],
        ]}
        fill={sunlit(palette.cowcatcher, 0.12)}
      />
      {SLAT_ZS.map(z => (
        <Stroke
          loco={loco}
          facing={slope}
          color={palette.ink}
          local={[
            [tip, 0, z],
            [back, height, z],
          ]}
        />
      ))}
      <Face
        loco={loco}
        local={[
          [tip, 0, PLATE_HALF_WIDTH],
          [back, height, PLATE_HALF_WIDTH],
          [back, 0, PLATE_HALF_WIDTH],
        ]}
        fill={palette.cowcatcher}
      />
    </Node>
  );
}

/** The side that faces the lens. `wheels` go first so the running board and the cab overlap them. */
export function NearSide({loco, wheels}: {readonly loco: Loco; readonly wheels: Node}): Node {
  const [bottom, top] = [footplate.height_from, footplate.height_to];
  return (
    <Node>
      {wheels}
      <Cowcatcher loco={loco} />
      <Face
        loco={loco}
        facing={AHEAD}
        local={rectYZ(footplate.x_from, bottom, top, -PLATE_HALF_WIDTH, PLATE_HALF_WIDTH)}
        fill={shaded(palette.footplate, 0.25)}
      />
      <Face
        loco={loco}
        facing={BEHIND}
        local={rectYZ(footplate.x_to, bottom, top, PLATE_HALF_WIDTH, -PLATE_HALF_WIDTH)}
        fill={sunlit(palette.footplate, 0.12)}
      />
      <Cab loco={loco} />
      <Face
        loco={loco}
        local={rectXY(footplate.x_to, footplate.x_from, bottom, top, PLATE_HALF_WIDTH)}
        fill={palette.footplate}
      />
    </Node>
  );
}
