import type {Vec3} from '../../math/vec3';
import {scene} from '../../spec';

export const parts = scene.locomotive.parts;

export const AHEAD: Vec3 = [1, 0, 0];
export const BEHIND: Vec3 = [-1, 0, 0];
export const UP: Vec3 = [0, 1, 0];
export const DOWN: Vec3 = [0, -1, 0];

export const BOILER_TOP = parts.boiler.center_height + parts.boiler.radius;
export const BOILER_BOTTOM = parts.boiler.center_height - parts.boiler.radius;
export const CAB_HALF_WIDTH = parts.cab.width / 2;
export const PLATE_HALF_WIDTH = parts.footplate.width / 2;
