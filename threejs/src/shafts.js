import * as THREE from 'three';
import { hash } from './noise.js';

const SHAFTS = 34;

// Volumetric-looking light shafts: additive quads laid along the sun direction from a ground point,
// each turned around its own axis to face the camera (cylindrical billboard).
export function buildShafts(spec) {
  const base = new THREE.PlaneGeometry(1, 1).translate(0.5, 0.5, 0);
  const geo = new THREE.InstancedBufferGeometry().copy(base);
  geo.instanceCount = SHAFTS;
  const ground = new Float32Array(SHAFTS * 3);
  const size = new Float32Array(SHAFTS * 2);
  const gain = new Float32Array(SHAFTS);
  for (let i = 0; i < SHAFTS; i++) {
    ground.set([-36 + 76 * (i + hash(i * 3.1)) / SHAFTS, 0, -16 + 21 * hash(i * 7.7)], i * 3);
    size.set([0.5 + 2.6 * hash(i * 5.3) ** 2, 22 + 14 * hash(i * 2.9)], i * 2);
    gain[i] = 0.35 + 0.65 * hash(i * 11.3);
  }
  geo.setAttribute('aGround', new THREE.InstancedBufferAttribute(ground, 3));
  geo.setAttribute('aSize', new THREE.InstancedBufferAttribute(size, 2));
  geo.setAttribute('aGain', new THREE.InstancedBufferAttribute(gain, 1));

  const material = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    uniforms: {
      uSun: { value: new THREE.Vector3(...spec.sun.direction_to_sun).normalize() },
      uColor: { value: new THREE.Color(spec.sun.color) },
      uStrength: { value: 0.11 },
    },
    vertexShader: /* glsl */ `
      attribute vec3 aGround;
      attribute vec2 aSize;
      attribute float aGain;
      uniform vec3 uSun;
      varying vec2 vUv;
      varying float vGain, vFacing;
      void main() {
        vec3 p = aGround + uSun * (uv.y * aSize.y);
        vec3 toCam = normalize(cameraPosition - p);
        vec3 side = normalize(cross(uSun, toCam));
        p += side * (uv.x - 0.5) * aSize.x;
        vUv = uv;
        vGain = aGain;
        vFacing = 1.0 - abs(dot(toCam, uSun));
        gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      uniform vec3 uColor;
      uniform float uStrength;
      varying vec2 vUv;
      varying float vGain, vFacing;
      void main() {
        float across = pow(sin(3.14159 * vUv.x), 2.0);
        float along = smoothstep(0.0, 0.12, vUv.y) * (1.0 - smoothstep(0.45, 1.0, vUv.y));
        gl_FragColor = vec4(uColor * across * along * vGain * uStrength * (0.4 + 0.6 * vFacing), 1.0);
      }`,
  });
  const mesh = new THREE.Mesh(geo, material);
  mesh.frustumCulled = false;
  mesh.renderOrder = 2;
  return mesh;
}
