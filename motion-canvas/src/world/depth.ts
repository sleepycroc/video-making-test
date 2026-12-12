import type {Node} from '@motion-canvas/2d';

export interface DepthItem {
  readonly z: number;
  readonly node: Node;
}

export function farToNear(items: readonly DepthItem[]): Node[] {
  return items.toSorted((a, b) => a.z - b.z).map(item => item.node);
}
