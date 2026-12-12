import {copyFile, mkdir, rm} from 'node:fs/promises';
import path from 'node:path';
import process from 'node:process';

import {encode} from './encode.mts';
import {RenderError} from './errors.mts';
import {FRAMES, framePath, parseMode, ROOT, type Mode} from './plan.mts';
import {renderAll} from './session.mts';

async function main(mode: Mode, signal: AbortSignal): Promise<void> {
  const started = performance.now();
  // vite.config.ts hands the plugin an output path relative to the working directory.
  process.chdir(ROOT);
  await rm(FRAMES, {recursive: true, force: true});
  try {
    const {plan, output} = await renderAll(mode, signal);
    if (plan.sequence !== null) {
      await encode(plan.sequence, output, signal);
    }
    for (const still of plan.stills) {
      await mkdir(path.dirname(still.target), {recursive: true});
      await copyFile(framePath(still.job.name, still.job.firstFrame), still.target);
      console.log(`wrote ${path.relative(ROOT, still.target)} (frame ${still.job.firstFrame})`);
    }
  } finally {
    await rm(FRAMES, {recursive: true, force: true});
  }
  console.log(`done in ${((performance.now() - started) / 1000).toFixed(1)}s`);
}

const interrupt = new AbortController();
for (const name of ['SIGINT', 'SIGTERM'] as const) {
  process.once(name, () => interrupt.abort(new RenderError('interrupted', name)));
}

try {
  await main(parseMode(process.argv.slice(2)), interrupt.signal);
} catch (error) { // no-excuse-ok: catch
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = interrupt.signal.aborted ? 130 : 1;
}
