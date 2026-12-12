export interface RenderJob {
  /** Sub-folder of the plugin's output directory that receives the frames. */
  readonly name: string;
  readonly firstFrame: number;
  readonly lastFrame: number;
  readonly scale: number;
}

export interface RenderOutcome {
  readonly ok: boolean;
  readonly errors: readonly string[];
}

export interface OutputSpec {
  readonly fps: number;
  readonly frames: number;
  readonly previewScale: number;
}

export interface HeadlessApi {
  readonly output: OutputSpec;
  render(job: RenderJob): Promise<RenderOutcome>;
}

declare global {
  interface Window {
    forestTrain?: HeadlessApi;
  }
}
