import path from 'node:path';

import type {OutputSpec, RenderJob} from '../src/renderJob.ts';
import {RenderError} from './errors.mts';

export const ROOT = path.resolve(import.meta.dirname, '..');
const OUT = path.join(ROOT, 'out');
/** Where the Motion Canvas exporter drops raw frames: vite.config.ts -> output. */
export const FRAMES = path.join(OUT, 'frames');
/** shared/SCENE.md rule 8. The last still is clamped to the final frame. */
const STILL_SECONDS = [0, 2, 5, 8, 10] as const;
const STILLS_JOB = 'stills';

export type Mode =
  | {readonly kind: 'preview'}
  | {readonly kind: 'final'}
  | {readonly kind: 'stills'; readonly frames: readonly number[]};

export interface Sequence {
  readonly job: RenderJob;
  readonly target: string;
  readonly crf: number;
}

export interface Still {
  readonly job: RenderJob;
  readonly target: string;
}

export interface Plan {
  readonly sequence: Sequence | null;
  readonly stills: readonly Still[];
}

export function parseMode(args: readonly string[]): Mode {
  const [kind, ...rest] = args;
  if (kind === 'preview' || kind === 'final') {
    return {kind};
  }
  if (kind === 'stills' && rest.length > 0) {
    return {kind, frames: rest.map(Number)};
  }
  throw new RenderError('usage', 'render.mts preview | final | stills <frame> [<frame> ...]');
}

function assertNever(value: never): never {
  throw new RenderError('internal', `unhandled mode ${JSON.stringify(value)}`);
}

export const framePath = (job: string, frame: number): string =>
  path.join(FRAMES, job, `${String(frame).padStart(6, '0')}.png`);

const still = (frame: number, folder: string, label: string): Still => ({
  job: {name: STILLS_JOB, firstFrame: frame, lastFrame: frame, scale: 1},
  target: path.join(OUT, folder, `${label}.png`),
});

export function plan(mode: Mode, output: OutputSpec): Plan {
  const whole = {firstFrame: 0, lastFrame: output.frames - 1};
  switch (mode.kind) {
    case 'preview':
      return {
        sequence: {
          job: {name: 'preview', ...whole, scale: output.previewScale},
          target: path.join(OUT, 'preview.mp4'),
          crf: 20,
        },
        stills: STILL_SECONDS.map(seconds =>
          still(
            Math.min(seconds * output.fps, output.frames - 1),
            'stills',
            `t${String(seconds).padStart(2, '0')}`,
          ),
        ),
      };
    case 'final':
      return {
        sequence: {
          job: {name: 'final', ...whole, scale: 1},
          target: path.join(OUT, 'motion-canvas.mp4'),
          crf: 16,
        },
        stills: [],
      };
    case 'stills':
      return {
        sequence: null,
        stills: mode.frames.map(frame => {
          if (!Number.isInteger(frame) || frame < 0 || frame >= output.frames) {
            throw new RenderError('usage', `frame ${frame} is outside 0..${output.frames - 1}`);
          }
          return still(frame, 'debug', `f${String(frame).padStart(3, '0')}`);
        }),
      };
    default:
      return assertNever(mode);
  }
}
