import {Gradient} from '@motion-canvas/2d';

import {scene, SpecError} from '../spec';

export type Rgb = readonly [number, number, number];

export function rgb(hex: string): Rgb {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) {
    throw new SpecError('colour', `"${hex}" is not #rrggbb`);
  }
  const value = Number.parseInt(hex.slice(1), 16);
  return [value >> 16, (value >> 8) & 255, value & 255];
}

export const mix = (from: Rgb, to: Rgb, t: number): Rgb => [
  from[0] + (to[0] - from[0]) * t,
  from[1] + (to[1] - from[1]) * t,
  from[2] + (to[2] - from[2]) * t,
];

function channel(value: number): string {
  return Math.round(Math.min(255, Math.max(0, value)))
    .toString(16)
    .padStart(2, '0');
}

export function css(color: Rgb, alpha = 1): string {
  const opaque = `#${channel(color[0])}${channel(color[1])}${channel(color[2])}`;
  return alpha >= 1 ? opaque : opaque + channel(alpha * 255);
}

const parts = scene.locomotive.parts;

export const palette = {
  sun: rgb(scene.sun.color),
  skyTop: rgb(scene.sky.top),
  skyHorizon: rgb(scene.sky.horizon),
  glow: rgb(scene.sky.sun_glow),
  fog: rgb(scene.fog.color),
  horizonHaze: mix(rgb(scene.sky.horizon), rgb(scene.fog.color), 0.5),
  floor: rgb(scene.ground.forest_floor),
  moss: rgb(scene.ground.moss),
  path: rgb(scene.path.color),
  rail: rgb(scene.rails.color),
  sleeper: rgb(scene.rails.sleeper_color),
  boiler: rgb(parts.boiler.color),
  door: rgb(parts.smokebox_door.color),
  chimney: rgb(parts.chimney.color),
  brass: rgb(parts.steam_dome.color),
  cab: rgb(parts.cab.color),
  roof: rgb(parts.cab.roof_color),
  window: rgb(parts.cab.window_glow),
  footplate: rgb(parts.footplate.color),
  wheel: rgb(parts.drive_wheels.color),
  rim: rgb(parts.drive_wheels.rim),
  cowcatcher: rgb(parts.cowcatcher.color),
  lamp: rgb(parts.headlamp.color),
  smokeLit: rgb(scene.smoke.lit_color),
  smokeShadow: rgb(scene.smoke.shadow_color),
  // The spec names no outline, foliage or bark colours; these are this stack's own.
  ink: rgb('#17120e'),
  pine: rgb('#1c3b2a'),
  pineLit: rgb('#56803a'),
  broadleaf: rgb('#3c5a24'),
  broadleafLit: rgb('#93a444'),
  bark: rgb('#2a1e16'),
  barkLit: rgb('#9a6a3a'),
  fern: rgb('#2b4c26'),
  fernLit: rgb('#74963c'),
  black: rgb('#000000'),
} as const;

/** Outline widths in world metres, so lines thin out with distance like everything else. */
export const stroke = {
  hair: 0.012,
  thin: 0.02,
  regular: 0.032,
  bold: 0.05,
} as const;

/** Largest outline, in output pixels, that anything close to the lens may get. */
export const MAX_OUTLINE_PX = 5;

export const alpha = {
  shaft: 0.28,
  pool: 0.24,
  mist: 0.42,
  castShadow: 0.24,
  bloom: 0.3,
  vignette: scene.grade.vignette,
} as const;

/** Metres in front of the lens that stay mist-free, so the locomotive keeps its blacks. */
const HAZE_CLEAR_M = 9;

/** 0..1 share of fog colour at a view depth, from the spec's exponential density. */
export function haze(depthM: number): number {
  return 1 - Math.exp(-scene.fog.density_per_m * Math.max(0, depthM - HAZE_CLEAR_M));
}

export const hazed = (color: Rgb, depthM: number): Rgb => mix(color, palette.fog, haze(depthM));

export const sunlit = (color: Rgb, amount: number): Rgb => mix(color, palette.sun, amount);

export const shaded = (color: Rgb, amount: number): Rgb => mix(color, palette.ink, amount);

/** Per-object colour variation from a spec `tint` in -1..1: darker below zero, sunnier above. */
export const varied = (color: Rgb, tint: number): Rgb =>
  mix(color, tint < 0 ? palette.ink : palette.sun, Math.abs(tint) * 0.16);

export function twoTone(
  span: readonly [number, number],
  left: () => string,
  right: () => string,
  split = 0.5,
): Gradient {
  return new Gradient({
    type: 'linear',
    from: [span[0], 0],
    to: [span[1], 0],
    stops: [
      {offset: 0, color: left},
      {offset: split, color: left},
      {offset: split, color: right},
      {offset: 1, color: right},
    ],
  });
}
