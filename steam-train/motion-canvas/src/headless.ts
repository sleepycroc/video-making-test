import {
  bootstrap,
  DefaultPlugin,
  ImageExporter,
  LogLevel,
  MetaFile,
  Renderer,
  RendererResult,
  Vector2,
} from '@motion-canvas/core';

import config from './project';
import type {RenderJob, RenderOutcome} from './renderJob';
import {scene} from './spec';
import {css, palette} from './style/tokens';

const {fps, frames, width, height, preview} = scene.output;

// In-memory meta files. The editor's own bootstrap would write project.meta and
// ~/.motion-canvas/settings.json on every load; a render must not touch either.
const project = bootstrap(
  'forest-train',
  {core: '', two: null, ui: null, vitePlugin: null},
  [DefaultPlugin()],
  config,
  new MetaFile('project', false),
  new MetaFile('settings', false),
);
const renderer = new Renderer(project);

const errors: string[] = [];
project.logger.onLogged.subscribe(payload => {
  if (payload.level === LogLevel.Error) {
    errors.push(payload.stack ?? payload.message);
  } else if (payload.level === LogLevel.Warn) {
    console.warn(payload.message);
  }
});

// A one-frame job also exports the frame after it, and the dispatcher repeats
// values, so progress is reported once per second of animation inside the job.
const progress = {last: -1, until: -1};
renderer.onFrameChanged.subscribe(frame => {
  if (frame % fps === 0 && frame !== progress.last && frame <= progress.until) {
    progress.last = frame;
    console.info(`frame ${frame}`);
  }
}, false);

// The renderer turns seconds into frames with Math.ceil(seconds * fps), so half
// a frame early lands exactly on the wanted index whatever the float rounding.
const frameTime = (frame: number): number => Math.max(0, frame - 0.5) / fps;

async function render(job: RenderJob): Promise<RenderOutcome> {
  errors.length = 0;
  progress.last = -1;
  progress.until = job.lastFrame;
  const result = await new Promise<RendererResult>((resolve, reject) => {
    const unsubscribe = renderer.onFinished.subscribe(finished => {
      unsubscribe();
      resolve(finished);
    });
    renderer
      .render({
        name: job.name,
        range: [frameTime(job.firstFrame), frameTime(job.lastFrame)],
        fps,
        size: new Vector2(width, height),
        resolutionScale: job.scale,
        colorSpace: 'srgb',
        background: css(palette.fog),
        exporter: {
          name: ImageExporter.id,
          options: {fileType: 'image/png', quality: 100, groupByScene: false},
        },
      })
      .catch(reject);
  });
  return {ok: result === RendererResult.Success && errors.length === 0, errors: [...errors]};
}

window.forestTrain = {
  output: {fps, frames, previewScale: preview.width / width},
  render,
};
