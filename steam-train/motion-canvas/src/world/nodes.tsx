import {Line, Node, type ComponentChildren, type LineProps} from '@motion-canvas/2d';
import {createComputed, unwrap, type SignalValue} from '@motion-canvas/core';

import type {Vec3} from '../math/vec3';
import {isOnScreen, project, projectPolygon, projectPolyline, type Bounds} from './camera';
import type {Shot} from './shot';

export interface WorldShapeProps extends Omit<LineProps, 'points' | 'opacity'> {
  readonly shot: Shot;
  readonly world: SignalValue<readonly Vec3[]>;
}

export function WorldPolygon({shot, world, ...line}: WorldShapeProps): Node {
  const points = createComputed(() => projectPolygon(shot.camera(), unwrap(world)));
  return (
    <Line
      closed
      lineJoin="round"
      {...line}
      points={points}
      opacity={() => (points().length < 3 ? 0 : 1)}
    />
  );
}

export function WorldPolyline({shot, world, ...line}: WorldShapeProps): Node {
  const points = createComputed(() => projectPolyline(shot.camera(), unwrap(world)));
  return (
    <Line
      lineJoin="round"
      lineCap="round"
      {...line}
      points={points}
      opacity={() => (points().length < 2 ? 0 : 1)}
    />
  );
}

export interface BillboardProps {
  readonly shot: Shot;
  readonly at: SignalValue<Vec3>;
  readonly bounds: SignalValue<Bounds>;
  readonly opacity?: SignalValue<number>;
  readonly children?: ComponentChildren;
}

/**
 * A flat card that faces the lens. Children are drawn in metres with y up,
 * origin at `at`; the card is skipped when it is behind the lens or off frame.
 */
export function Billboard({shot, at, bounds, opacity = 1, children}: BillboardProps): Node {
  const placed = createComputed(() => {
    const projected = project(shot.camera(), unwrap(at));
    return projected !== null && isOnScreen(projected, unwrap(bounds)) ? projected : null;
  });
  return (
    <Node
      position={(): [number, number] => {
        const spot = placed();
        return spot ? [spot.x, spot.y] : [0, 0];
      }}
      scale={(): [number, number] => {
        const spot = placed();
        return spot ? [spot.pxPerMetre, -spot.pxPerMetre] : [1, 1];
      }}
      opacity={() => (placed() ? unwrap(opacity) : 0)}
    >
      {children}
    </Node>
  );
}
