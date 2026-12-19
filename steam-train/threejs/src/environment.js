import * as THREE from 'three';
import { fbm2, noise2 } from './noise.js';

function buildSky(spec) {
  const material = new THREE.ShaderMaterial({
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
    uniforms: {
      uTop: { value: new THREE.Color(spec.sky.top) },
      uHorizon: { value: new THREE.Color(spec.sky.horizon) },
      uGlow: { value: new THREE.Color(spec.sky.sun_glow) },
      uFog: { value: new THREE.Color(spec.fog.color) },
      uSun: { value: new THREE.Vector3(...spec.sun.direction_to_sun).normalize() },
    },
    vertexShader: /* glsl */ `
      varying vec3 vDir;
      void main() {
        vDir = position;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      uniform vec3 uTop, uHorizon, uGlow, uFog, uSun;
      varying vec3 vDir;
      void main() {
        vec3 d = normalize(vDir);
        vec3 col = mix(uHorizon, uTop, smoothstep(0.02, 0.55, d.y));
        col = mix(col, uFog, exp(-max(d.y, 0.0) * 9.0) * 0.85);
        float s = max(dot(d, uSun), 0.0);
        col += uGlow * (pow(s, 6.0) * 0.55 + pow(s, 48.0) * 1.6 + pow(s, 900.0) * 14.0);
        gl_FragColor = vec4(col, 1.0);
      }`,
  });
  const sky = new THREE.Mesh(new THREE.SphereGeometry(300, 48, 24), material);
  sky.name = 'sky';
  sky.renderOrder = -1;
  return sky;
}

function buildGround(spec) {
  const geo = new THREE.PlaneGeometry(400, 160, 200, 80).rotateX(-Math.PI / 2);
  geo.translate(0, 0, -40);
  const floor = new THREE.Color(spec.ground.forest_floor);
  const moss = new THREE.Color(spec.ground.moss);
  const pos = geo.attributes.position;
  const colors = new Float32Array(pos.count * 3);
  const c = new THREE.Color();
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const z = pos.getZ(i);
    const away = THREE.MathUtils.smoothstep(Math.abs(z), 2.5, 9);
    pos.setY(i, (fbm2(x * 0.08, z * 0.08) - 0.45) * 1.6 * away);
    c.copy(floor).lerp(moss, fbm2(x * 0.3 + 7, z * 0.3) * 1.3 - 0.15);
    c.multiplyScalar(0.8 + 0.35 * noise2(x * 1.7, z * 1.7));
    colors.set([c.r, c.g, c.b], i * 3);
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  geo.computeVertexNormals();
  const ground = new THREE.Mesh(geo, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 }));
  ground.receiveShadow = true;
  return ground;
}

function buildPath(spec) {
  const { path } = spec;
  const length = path.to_x - path.from_x;
  const geo = new THREE.PlaneGeometry(length, path.width_m + 1.6, Math.round(length * 2), 12).rotateX(-Math.PI / 2);
  geo.translate((path.from_x + path.to_x) / 2, 0.012, path.center_z);
  const dirt = new THREE.Color(path.color);
  const floor = new THREE.Color(spec.ground.forest_floor);
  const pos = geo.attributes.position;
  const colors = new Float32Array(pos.count * 3);
  const c = new THREE.Color();
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const dz = Math.abs(pos.getZ(i) - path.center_z);
    const edge = path.width_m / 2 + (noise2(x * 0.7, 3.1) - 0.5) * 0.6;
    const toFloor = THREE.MathUtils.smoothstep(dz, edge - 0.35, edge + 0.6);
    c.copy(dirt).multiplyScalar(0.75 + 0.4 * fbm2(x * 1.3, dz * 2.5));
    c.lerp(floor, toFloor);
    colors.set([c.r, c.g, c.b], i * 3);
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  const mesh = new THREE.Mesh(geo, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95 }));
  mesh.receiveShadow = true;
  return mesh;
}

function buildRails(spec) {
  const { rails, path } = spec;
  const group = new THREE.Group();
  const length = path.to_x - path.from_x;
  const centerX = (path.from_x + path.to_x) / 2;
  const railMat = new THREE.MeshStandardMaterial({ color: rails.color, metalness: 0.6, roughness: 0.2 });
  for (const z of rails.rail_z) {
    const rail = new THREE.Mesh(new THREE.BoxGeometry(length, rails.rail_height_m, 0.07), railMat);
    rail.position.set(centerX, rails.rail_height_m / 2, z);
    rail.castShadow = rail.receiveShadow = true;
    group.add(rail);
  }
  const [sx, sy, sz] = rails.sleeper_size_m;
  const count = Math.floor(length / rails.sleeper_spacing_m) + 1;
  const sleepers = new THREE.InstancedMesh(
    new THREE.BoxGeometry(sx, sy, sz),
    new THREE.MeshStandardMaterial({ color: rails.sleeper_color, roughness: 0.9 }),
    count,
  );
  const m = new THREE.Matrix4();
  const tint = new THREE.Color();
  for (let i = 0; i < count; i++) {
    m.makeRotationY((noise2(i * 0.9, 1.3) - 0.5) * 0.06);
    m.setPosition(path.from_x + i * rails.sleeper_spacing_m, sy * 0.5 - 0.02, path.center_z);
    sleepers.setMatrixAt(i, m);
    sleepers.setColorAt(i, tint.setScalar(0.75 + 0.45 * noise2(i * 1.7, 9.0)));
  }
  sleepers.receiveShadow = sleepers.castShadow = true;
  group.add(sleepers);
  return group;
}

export function buildEnvironment(spec, scene) {
  const sky = buildSky(spec);
  scene.add(sky, buildGround(spec), buildPath(spec), buildRails(spec));

  const sunDir = new THREE.Vector3(...spec.sun.direction_to_sun).normalize();
  const sun = new THREE.DirectionalLight(spec.sun.color, 4.2);
  sun.castShadow = true;
  sun.shadow.mapSize.set(4096, 4096);
  Object.assign(sun.shadow.camera, { left: -38, right: 38, top: 30, bottom: -30, near: 1, far: 220 });
  sun.shadow.bias = -0.0004;
  sun.shadow.normalBias = 0.03;
  scene.add(sun, sun.target);

  scene.add(new THREE.HemisphereLight(spec.sky.top, spec.ground.forest_floor, 0.5));
  const fill = new THREE.DirectionalLight('#aebfd6', 0.22);
  fill.position.set(6, 8, 30);
  scene.add(fill);

  return {
    sky,
    sunDir,
    update(camera, target) {
      sky.position.copy(camera.position);
      sun.target.position.copy(target);
      sun.position.copy(target).addScaledVector(sunDir, 120);
    },
  };
}
