import {Node} from '@motion-canvas/2d';

import {assertNever} from '../assertNever';
import type {Vec3} from '../math/vec3';
import {toSun, trees, type Tree} from '../spec';
import {alpha, css, palette} from '../style/tokens';
import {WorldPolygon} from '../world/nodes';
import type {Shot} from '../world/shot';
import {BOILER_TOP, parts} from './locomotive/dims';

/** A point at `height` drops its shadow this far along the ground per metre, away from the sun. */
const SHEAR_X = -toSun[0] / toSun[1];
const SHEAR_Z = -toSun[2] / toSun[1];
const onGround = (x: number, height: number, z: number): Vec3 => [
  x + SHEAR_X * height,
  0,
  z + SHEAR_Z * height,
];

/** Only the rows nearest the track throw shadows that reach the frame. */
const SHADOW_ROWS_FROM_Z = -14;

/** An upright outline as [horizontal offset, height] pairs in metres. */
type Profile = readonly (readonly [number, number])[];

function treeProfile(tree: Tree): Profile {
  const {trunkRadius: trunk, canopyRadius: crown, height} = tree;
  switch (tree.kind) {
    case 'pine': {
      const boughs = height * 0.34;
      return [
        [-trunk, 0],
        [-trunk * 0.8, boughs],
        [-crown, boughs],
        [0, height],
        [crown, boughs],
        [trunk * 0.8, boughs],
        [trunk, 0],
      ];
    }
    case 'broadleaf': {
      const centre = height - crown * 0.92;
      return [
        [-trunk, 0],
        [-trunk * 0.8, centre - crown * 0.7],
        [-crown, centre],
        [-crown * 0.6, centre + crown * 0.8],
        [crown * 0.6, centre + crown * 0.8],
        [crown, centre],
        [trunk * 0.8, centre - crown * 0.7],
        [trunk, 0],
      ];
    }
    default:
      return assertNever(tree.kind);
  }
}

const {cowcatcher, footplate, boiler, chimney, steam_dome: dome, cab} = parts;

const LOCO_PROFILE: Profile = [
  [cowcatcher.x_from, 0],
  [cowcatcher.x_to, cowcatcher.height_to],
  [footplate.x_from, footplate.height_to],
  [boiler.x_from, footplate.height_to],
  [boiler.x_from, BOILER_TOP],
  [chimney.x + chimney.radius, BOILER_TOP],
  [chimney.x + chimney.top_radius, chimney.top_height],
  [chimney.x - chimney.top_radius, chimney.top_height],
  [chimney.x - chimney.radius, BOILER_TOP],
  [dome.x + dome.radius, BOILER_TOP],
  [dome.x, BOILER_TOP + dome.radius],
  [dome.x - dome.radius, BOILER_TOP],
  [cab.x_from, BOILER_TOP],
  [cab.x_from, cab.height_to],
  [cab.x_to, cab.height_to],
  [cab.x_to, footplate.height_to],
  [footplate.x_to, footplate.height_to],
  [footplate.x_to, 0],
];

export function GroundShadows({shot}: {readonly shot: Shot}): Node {
  const fill = css(palette.ink);
  const casters = trees.background.filter(tree => tree.z > SHADOW_ROWS_FROM_Z);
  return (
    // One group fades as a whole, so overlapping shadows do not add up into darker patches.
    <Node opacity={alpha.castShadow}>
      {casters.map(tree => (
        <WorldPolygon
          shot={shot}
          world={treeProfile(tree).map(([offset, height]) => onGround(tree.x + offset, height, tree.z))}
          fill={fill}
        />
      ))}
      <WorldPolygon
        shot={shot}
        world={() =>
          LOCO_PROFILE.map(([x, height]) => onGround(shot.state().locoFrontX + x, height, 0))
        }
        fill={fill}
      />
    </Node>
  );
}
