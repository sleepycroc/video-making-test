import {spawn} from 'node:child_process';
import path from 'node:path';

import type {OutputSpec} from '../src/renderJob.ts';
import {RenderError} from './errors.mts';
import {FRAMES, ROOT, type Sequence} from './plan.mts';

function run(command: string, args: readonly string[], signal: AbortSignal): Promise<void> {
  return new Promise<void>((resolve, reject) => {
    const child = spawn(command, args, {stdio: ['ignore', 'inherit', 'inherit'], signal});
    child.once('error', reject);
    child.once('exit', code => {
      if (code === 0) {
        resolve();
      } else {
        reject(new RenderError(command, `exited with code ${code}`));
      }
    });
  });
}

export async function encode(
  sequence: Sequence,
  output: OutputSpec,
  signal: AbortSignal,
): Promise<void> {
  const started = performance.now();
  await run(
    'ffmpeg',
    [
      ...['-hide_banner', '-loglevel', 'error', '-y'],
      ...['-framerate', String(output.fps), '-start_number', '0'],
      ...['-i', path.join(FRAMES, sequence.job.name, '%06d.png')],
      ...['-frames:v', String(output.frames)],
      // PNG frames are full-range sRGB; convert with the BT.709 matrix and tag
      // the stream, or players guess BT.601 for the small preview and shift hues.
      ...['-vf', 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p'],
      ...['-c:v', 'libx264', '-preset', 'slow', '-crf', String(sequence.crf)],
      ...['-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709'],
      ...['-color_range', 'tv', '-movflags', '+faststart'],
      sequence.target,
    ],
    signal,
  );
  const seconds = (performance.now() - started) / 1000;
  console.log(`encoded ${path.relative(ROOT, sequence.target)} in ${seconds.toFixed(1)}s`);
}
