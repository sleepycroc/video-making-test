import {Gradient, Node, Rect} from '@motion-canvas/2d';

import {toSun} from '../spec';
import {css, palette} from '../style/tokens';
import {horizonY, projectDirection, VIEW_HEIGHT, VIEW_WIDTH} from '../world/camera';
import type {Shot} from '../world/shot';

const GLOW_RADIUS_PX = 2700;

export function Sky({shot}: {readonly shot: Shot}): Node {
  const backdrop = (): Gradient =>
    new Gradient({
      type: 'linear',
      from: [0, -VIEW_HEIGHT / 2],
      to: [0, horizonY(shot.camera())],
      stops: [
        {offset: 0, color: css(palette.skyTop)},
        {offset: 0.72, color: css(palette.skyHorizon)},
        {offset: 1, color: css(palette.horizonHaze)},
      ],
    });

  const sunGlow = (): Gradient | null => {
    const sun = projectDirection(shot.camera(), toSun);
    if (sun === null) {
      return null;
    }
    return new Gradient({
      type: 'radial',
      from: sun,
      to: sun,
      toRadius: GLOW_RADIUS_PX,
      stops: [
        {offset: 0, color: css(palette.glow)},
        {offset: 0.45, color: css(palette.glow, 0.7)},
        {offset: 1, color: css(palette.glow, 0)},
      ],
    });
  };

  return (
    <Node>
      <Rect size={[VIEW_WIDTH, VIEW_HEIGHT]} fill={backdrop} />
      <Rect size={[VIEW_WIDTH, VIEW_HEIGHT]} fill={sunGlow} />
    </Node>
  );
}
