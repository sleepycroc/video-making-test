import {stat} from 'node:fs/promises';
import path from 'node:path';

import {chromium, type Page} from 'playwright';
import {createServer} from 'vite';

import type {OutputSpec, RenderJob} from '../src/renderJob.ts';
import {RenderError} from './errors.mts';
import {framePath, plan, ROOT, type Mode, type Plan} from './plan.mts';

const PAGE_READY_TIMEOUT_MS = 120_000;

function untilAborted<T>(work: Promise<T>, signal: AbortSignal): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const onAbort = (): void => reject(signal.reason);
    signal.addEventListener('abort', onAbort, {once: true});
    work.then(resolve, reject).finally(() => signal.removeEventListener('abort', onAbort));
  });
}

async function renderJob(page: Page, job: RenderJob, signal: AbortSignal): Promise<void> {
  const started = performance.now();
  const outcome = await untilAborted(
    page.evaluate(
      request =>
        window.forestTrain?.render(request) ?? {ok: false, errors: ['headless entry not loaded']},
      job,
    ),
    signal,
  );
  if (!outcome.ok) {
    throw new RenderError(`render ${job.name}`, outcome.errors.join('\n') || 'renderer failed');
  }
  // The image2 demuxer stops at the first gap without an error, so a missing
  // frame would silently shorten the video.
  for (let frame = job.firstFrame; frame <= job.lastFrame; frame++) {
    await stat(framePath(job.name, frame)).catch(() => {
      throw new RenderError(`render ${job.name}`, `frame ${frame} was not written`);
    });
  }
  const frames = job.lastFrame - job.firstFrame + 1;
  const seconds = (performance.now() - started) / 1000;
  console.log(`rendered ${job.name} ${frames} frame(s) at x${job.scale} in ${seconds.toFixed(1)}s`);
}

function report(page: Page): void {
  page.on('pageerror', error => console.error(`[page error] ${error.message}`));
  page.on('console', message => {
    const type = message.type();
    if (type === 'error' || type === 'warning') {
      console.error(`[page ${type}] ${message.text()}`);
    } else if (type === 'info') {
      console.log(`  ${message.text()}`);
    }
  });
}

export async function renderAll(
  mode: Mode,
  signal: AbortSignal,
): Promise<{readonly plan: Plan; readonly output: OutputSpec}> {
  await using cleanup = new AsyncDisposableStack();

  const server = await createServer({
    root: ROOT,
    configFile: path.join(ROOT, 'vite.config.ts'),
    logLevel: 'warn',
    clearScreen: false,
    server: {host: '127.0.0.1', open: false},
  });
  cleanup.defer(() => server.close());
  await server.listen();
  const origin = server.resolvedUrls?.local[0];
  if (origin === undefined) {
    throw new RenderError('vite', 'dev server reported no local URL');
  }

  // Signals are owned by the abort signal: Playwright's default SIGINT handler
  // calls process.exit(130) itself, which would skip closing Vite and ffmpeg.
  const browser = await chromium.launch({
    handleSIGINT: false,
    handleSIGTERM: false,
    handleSIGHUP: false,
  });
  cleanup.defer(() => browser.close());

  const page = await browser.newPage();
  report(page);
  await page.goto(new URL('headless.html', origin).href);
  await untilAborted(
    page.waitForFunction(() => window.forestTrain !== undefined, undefined, {
      timeout: PAGE_READY_TIMEOUT_MS,
    }),
    signal,
  );
  const output = await page.evaluate(() => window.forestTrain?.output);
  if (output === undefined) {
    throw new RenderError('page', 'headless entry exposed no output spec');
  }

  const jobs = plan(mode, output);
  if (jobs.sequence !== null) {
    await renderJob(page, jobs.sequence.job, signal);
  }
  for (const still of jobs.stills) {
    await renderJob(page, still.job, signal);
  }
  return {plan: jobs, output};
}
