import * as THREE from 'three';
import { hash } from './noise.js';

const PINE_TIERS = 6;
const BLOBS = 5;

function lumpySphere() {
  const geo = new THREE.IcosahedronGeometry(1, 2);
  const p = geo.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const v = new THREE.Vector3().fromBufferAttribute(p, i);
    v.multiplyScalar(0.82 + 0.3 * hash(Math.round(v.x * 7) + Math.round(v.y * 13) * 17 + Math.round(v.z * 11) * 31));
    p.setXYZ(i, v.x, v.y, v.z);
  }
  geo.computeVertexNormals();
  return geo;
}

function barkGeometry() {
  const geo = new THREE.CylinderGeometry(0.65, 1, 1, 14, 6).translate(0, 0.5, 0);
  const p = geo.attributes.position;
  const colors = new Float32Array(p.count * 3);
  for (let i = 0; i < p.count; i++) {
    const angle = Math.atan2(p.getZ(i), p.getX(i));
    const groove = 0.55 + 0.45 * hash(Math.round((angle + Math.PI) * 14 / (2 * Math.PI)) % 14);
    colors.fill(groove * (0.85 + 0.15 * hash(i)), i * 3, i * 3 + 3);
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geo;
}

function fernGeometry() {
  const positions = [];
  const fronds = 7;
  const segs = 5;
  for (let j = 0; j < fronds; j++) {
    const a = (j / fronds) * Math.PI * 2 + 0.4 * hash(j);
    const dir = new THREE.Vector3(Math.cos(a), 0, Math.sin(a));
    const side = new THREE.Vector3(-dir.z, 0, dir.x);
    const point = (s, w) =>
      dir.clone().multiplyScalar(s).add(new THREE.Vector3(0, 0.9 * s - 0.75 * s * s, 0)).addScaledVector(side, w);
    for (let i = 0; i < segs; i++) {
      const s0 = i / segs;
      const s1 = (i + 1) / segs;
      const w0 = 0.16 * Math.sin(Math.PI * Math.min(s0 + 0.08, 1));
      const w1 = 0.16 * Math.sin(Math.PI * Math.min(s1 + 0.08, 1));
      const quad = [point(s0, -w0), point(s0, w0), point(s1, w1), point(s0, -w0), point(s1, w1), point(s1, -w1)];
      for (const v of quad) positions.push(v.x, v.y, v.z);
    }
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.computeVertexNormals();
  return geo;
}

function tinted(base, tint) {
  return new THREE.Color(base).offsetHSL(0.025 * tint, 0.06 * tint, 0.05 * tint);
}

function instanced(geo, material, count) {
  const mesh = new THREE.InstancedMesh(geo, material, count);
  mesh.castShadow = mesh.receiveShadow = true;
  return mesh;
}

export function buildForest(spec) {
  const trees = [...spec.trees.background, ...spec.trees.foreground_framing];
  const pines = trees.filter((t) => t.kind === 'pine');
  const broadleaves = trees.filter((t) => t.kind === 'broadleaf');

  const bark = new THREE.MeshStandardMaterial({ color: '#4a3b2e', roughness: 0.95, vertexColors: true });
  const needles = new THREE.MeshStandardMaterial({ roughness: 0.9, flatShading: true });
  const leaves = new THREE.MeshStandardMaterial({ roughness: 0.85, flatShading: true });
  const fronds = new THREE.MeshStandardMaterial({ roughness: 0.8, side: THREE.DoubleSide });

  const coneGeo = new THREE.ConeGeometry(1, 1, 11, 1).translate(0, 0.5, 0);
  const trunks = instanced(barkGeometry(), bark, trees.length);
  const cones = instanced(coneGeo, needles, pines.length * PINE_TIERS);
  const blobs = instanced(lumpySphere(), leaves, broadleaves.length * BLOBS);
  const ferns = instanced(fernGeometry(), fronds, spec.trees.ferns.length);

  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const up = new THREE.Vector3(0, 1, 0);
  const place = (mesh, i, pos, scale, yaw) => {
    q.setFromAxisAngle(up, yaw);
    mesh.setMatrixAt(i, m.compose(pos, q, scale));
  };

  trees.forEach((t, i) => {
    const seed = typeof t.id === 'number' ? t.id : 500 + i;
    const trunkTop = t.kind === 'pine' ? t.height * 0.92 : t.height * 0.68;
    place(trunks, i, new THREE.Vector3(t.x, -0.2, t.z), new THREE.Vector3(t.trunk_radius, trunkTop, t.trunk_radius), hash(seed) * 6.28);
    trunks.setColorAt(i, new THREE.Color().setScalar(0.8 + 0.3 * hash(seed + 0.5)));
  });

  pines.forEach((t, i) => {
    const seed = typeof t.id === 'number' ? t.id : 900 + i;
    const color = tinted('#2c4526', t.tint);
    for (let k = 0; k < PINE_TIERS; k++) {
      const base = t.height * (0.2 + 0.13 * k);
      const height = t.height * (0.3 - 0.03 * k);
      const r = t.canopy_radius * (1.1 - 0.15 * k) * (0.9 + 0.2 * hash(seed * 3 + k));
      const idx = i * PINE_TIERS + k;
      place(cones, idx, new THREE.Vector3(t.x, base, t.z), new THREE.Vector3(r, height, r), hash(seed + k) * 6.28);
      cones.setColorAt(idx, color.clone().multiplyScalar(0.85 + 0.12 * k));
    }
  });

  broadleaves.forEach((t, i) => {
    const color = tinted('#4b6a2c', t.tint);
    const cy = t.height - t.canopy_radius * 0.95;
    for (let k = 0; k < BLOBS; k++) {
      const a = k * 2.4 + t.id;
      const spread = k === 0 ? 0 : t.canopy_radius * 0.55;
      const pos = new THREE.Vector3(t.x + Math.cos(a) * spread, cy + (k === 0 ? 0 : (hash(t.id + k) - 0.3) * t.canopy_radius * 0.7), t.z + Math.sin(a) * spread);
      const r = t.canopy_radius * (k === 0 ? 0.85 : 0.55 + 0.15 * hash(t.id * 7 + k));
      const idx = i * BLOBS + k;
      place(blobs, idx, pos, new THREE.Vector3(r, r * 0.85, r), a);
      blobs.setColorAt(idx, color.clone().multiplyScalar(0.85 + 0.25 * hash(t.id + k * 3)));
    }
  });

  spec.trees.ferns.forEach((f, i) => {
    const s = f.size * 1.5;
    place(ferns, i, new THREE.Vector3(f.x, 0, f.z), new THREE.Vector3(s, s * 0.8, s), hash(i + 0.3) * 6.28);
    ferns.setColorAt(i, tinted('#55782f', f.tint));
  });

  const group = new THREE.Group();
  group.add(trunks, cones, blobs, ferns);
  return group;
}
