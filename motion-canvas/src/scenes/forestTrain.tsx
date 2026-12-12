import {makeScene2D, Node} from '@motion-canvas/2d';
import {createSignal} from '@motion-canvas/core';

import {forest} from '../layers/forest';
import {Grade} from '../layers/grade';
import {Ground} from '../layers/ground';
import {LightPools, lightShafts} from '../layers/light';
import {locomotive} from '../layers/locomotive';
import {mist} from '../layers/mist';
import {GroundShadows} from '../layers/shadows';
import {Sky} from '../layers/sky';
import {smoke} from '../layers/smoke';
import {rails, TrackBed} from '../layers/track';
import {undergrowth} from '../layers/undergrowth';
import {scene} from '../spec';
import {farToNear} from '../world/depth';
import {createShot} from '../world/shot';

export default makeScene2D(function* (view) {
  const frame = createSignal(0);
  const shot = createShot(frame);

  view.add(
    <>
      <Sky shot={shot} />
      <Ground shot={shot} />
      <TrackBed shot={shot} />
      <GroundShadows shot={shot} />
      <LightPools shot={shot} />
      <Node>
        {farToNear([
          ...forest(shot),
          ...mist(shot),
          ...undergrowth(shot),
          ...rails(shot),
          ...locomotive(shot),
          ...smoke(shot),
          ...lightShafts(shot),
        ])}
      </Node>
      <Grade shot={shot} />
    </>,
  );

  // One yield is one frame: every node reads the timeline row of the frame it is drawn on.
  for (let index = 0; index < scene.output.frames; index++) {
    frame(index);
    yield;
  }
});
