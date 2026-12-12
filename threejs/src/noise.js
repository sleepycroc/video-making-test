// Deterministic hash/value noise: the same inputs give the same scene on every run.
export function hash(n) {
  const s = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return s - Math.floor(s);
}

export function noise2(x, z) {
  const ix = Math.floor(x);
  const iz = Math.floor(z);
  const fx = x - ix;
  const fz = z - iz;
  const ux = fx * fx * (3 - 2 * fx);
  const uz = fz * fz * (3 - 2 * fz);
  const h = (i, j) => hash((ix + i) * 57.0 + (iz + j) * 131.0);
  const a = h(0, 0) + (h(1, 0) - h(0, 0)) * ux;
  const b = h(0, 1) + (h(1, 1) - h(0, 1)) * ux;
  return a + (b - a) * uz;
}

export function fbm2(x, z) {
  return 0.55 * noise2(x, z) + 0.3 * noise2(x * 2.1, z * 2.1) + 0.15 * noise2(x * 4.3, z * 4.3);
}
