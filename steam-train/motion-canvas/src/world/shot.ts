import {createComputed} from '@motion-canvas/core';

import {frameAt, type FrameState} from '../spec';
import {lookAt, type Camera} from './camera';

export interface Shot {
  readonly state: () => FrameState;
  readonly camera: () => Camera;
}

export function createShot(frame: () => number): Shot {
  const state = createComputed(() => frameAt(frame()));
  const camera = createComputed(() => lookAt(state().camPos, state().camTarget));
  return {state, camera};
}
