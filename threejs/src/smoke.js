import * as THREE from 'three';
import { fogGLSL } from './fog.js';

const vertexShader = /* glsl */ `
  uniform float uRot;
  varying vec2 vUv;
  varying vec3 vWorld, vRight, vUp, vBack;
  void main() {
    vUv = uv;
    vWorld = (modelMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
    vRight = vec3(viewMatrix[0][0], viewMatrix[1][0], viewMatrix[2][0]);
    vUp = vec3(viewMatrix[0][1], viewMatrix[1][1], viewMatrix[2][1]);
    vBack = vec3(viewMatrix[0][2], viewMatrix[1][2], viewMatrix[2][2]);
    float s = length(modelMatrix[0].xyz);
    vec2 p = position.xy * s;
    p = vec2(cos(uRot) * p.x - sin(uRot) * p.y, sin(uRot) * p.x + cos(uRot) * p.y);
    vec4 mv = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
    mv.xy += p;
    gl_Position = projectionMatrix * mv;
  }`;

function fragmentShader(spec) {
  return /* glsl */ `
  uniform float uOpacity, uSeed, uFogDensity;
  uniform vec3 uLit, uShadow, uSunCol, uSun, uFogCol;
  varying vec2 vUv;
  varying vec3 vWorld, vRight, vUp, vBack;
  ${fogGLSL(spec)}
  float h(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
  float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h(i), h(i + vec2(1, 0)), u.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), u.x), u.y);
  }
  float fbm(vec2 p) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { v += a * vnoise(p); p = p * 2.03 + 17.1; a *= 0.5; }
    return v;
  }
  void main() {
    vec2 q = vUv * 2.0 - 1.0;
    float r = length(q);
    float n = fbm(vUv * 3.2 + uSeed);
    float density = smoothstep(1.0, 0.15, r + (n - 0.5) * 0.75);
    float alpha = density * uOpacity;
    if (alpha < 0.002) discard;
    vec3 normal = normalize(vRight * q.x + vUp * q.y + vBack * sqrt(max(1.0 - r * r, 0.05)));
    float lambert = dot(normal, uSun) * 0.5 + 0.5;
    vec3 col = mix(uShadow, uLit, lambert) * mix(0.72, 1.0, n);
    vec3 view = normalize(vWorld - cameraPosition);
    float forward = pow(max(dot(view, uSun), 0.0), 3.0);
    col += uSunCol * (forward * (0.35 + 1.6 * (1.0 - density)) + 0.12);
    col = applyHeightFog(col, vWorld, cameraPosition, uFogCol, uFogDensity);
    gl_FragColor = vec4(col, alpha);
  }`;
}

export function buildSmoke(spec) {
  const s = spec.smoke;
  const lastK = Math.floor((s.emit_to_t - s.emit_from_t) / s.emit_interval_s);
  const shared = {
    uLit: { value: new THREE.Color(s.lit_color) },
    uShadow: { value: new THREE.Color(s.shadow_color) },
    uSunCol: { value: new THREE.Color(spec.sun.color) },
    uSun: { value: new THREE.Vector3(...spec.sun.direction_to_sun).normalize() },
    uFogCol: { value: new THREE.Color(spec.fog.color) },
    uFogDensity: { value: spec.fog.density_per_m },
  };
  const geo = new THREE.PlaneGeometry(1, 1);
  const group = new THREE.Group();
  const puffs = [];
  for (let k = 0; k <= lastK; k++) {
    const material = new THREE.ShaderMaterial({
      uniforms: { ...shared, uOpacity: { value: 0 }, uSeed: { value: k * 3.17 }, uRot: { value: k * 1.3 } },
      vertexShader,
      fragmentShader: fragmentShader(spec),
      transparent: true,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(geo, material);
    mesh.frustumCulled = false;
    mesh.name = 'smoke';
    group.add(mesh);
    puffs.push(mesh);
  }

  return {
    group,
    update(t) {
      puffs.forEach((mesh, k) => {
        const te = s.emit_from_t + s.emit_interval_s * k;
        const a = t - te;
        mesh.visible = a >= 0 && a < s.lifetime_s;
        if (!mesh.visible) return;
        const chimneyX = -26 + 4.6 * te - 0.8;
        mesh.position.set(
          chimneyX - 0.6 * a + 0.3 * Math.sin(1.7 * k),
          2.6 + (1.8 * a) / (1 + 0.35 * a),
          0.35 * a + 0.3 * Math.cos(2.3 * k),
        );
        const radius = 0.35 + 0.55 * a;
        mesh.scale.setScalar(radius * 2.6);
        mesh.material.uniforms.uOpacity.value = Math.min(1, a / 0.1) * 0.85 * Math.exp(-a / 2.2);
        mesh.material.uniforms.uRot.value = k * 1.3 + a * 0.25 * (k % 2 ? 1 : -1);
      });
    },
  };
}
