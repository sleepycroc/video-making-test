import {Gradient, Node, Rect} from '@motion-canvas/2d';

import {scene, toSun} from '../spec';
import {alpha, css, palette} from '../style/tokens';
import {projectDirection, VIEW_HEIGHT, VIEW_WIDTH} from '../world/camera';
import type {Shot} from '../world/shot';

const [FADE_IN_FROM = 0, FADE_IN_TO = 0] = scene.grade.fade_in_s;
const [FADE_OUT_FROM = 0, FADE_OUT_TO = 0] = scene.grade.fade_out_s;
const CORNER_PX = Math.hypot(VIEW_WIDTH, VIEW_HEIGHT) / 2;
const BLOOM_RADIUS_PX = 2300;

const ramp = (from: number, to: number, value: number): number =>
  Math.min(1, Math.max(0, (value - from) / (to - from)));

/** 0 is black, 1 is the full picture: scene.json -> grade, linear in and out. */
const exposure = (t: number): number =>
  ramp(FADE_IN_FROM, FADE_IN_TO, t) * (1 - ramp(FADE_OUT_FROM, FADE_OUT_TO, t));

const vignette = new Gradient({
  type: 'radial',
  toRadius: CORNER_PX,
  stops: [
    {offset: 0.42, color: css(palette.ink, 0)},
    {offset: 1, color: css(palette.ink, alpha.vignette)},
  ],
});

export function Grade({shot}: {readonly shot: Shot}): Node {
  const bloom = (): Gradient | null => {
    const sun = projectDirection(shot.camera(), toSun);
    if (sun === null) {
      return null;
    }
    return new Gradient({
      type: 'radial',
      from: sun,
      to: sun,
      toRadius: BLOOM_RADIUS_PX,
      stops: [
        {offset: 0, color: css(palette.glow, alpha.bloom)},
        {offset: 0.55, color: css(palette.sun, alpha.bloom * 0.45)},
        {offset: 1, color: css(palette.sun, 0)},
      ],
    });
  };
  const frame = [VIEW_WIDTH, VIEW_HEIGHT] as const;
  return (
    <Node>
      <Rect width={frame[0]} height={frame[1]} fill={bloom} />
      <Rect width={frame[0]} height={frame[1]} fill={vignette} />
      <Rect
        width={frame[0]}
        height={frame[1]}
        fill={() => css(palette.black, 1 - exposure(shot.state().t))}
      />
    </Node>
  );
}
