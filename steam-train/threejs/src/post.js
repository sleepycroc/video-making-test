import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { Pass, FullScreenQuad } from 'three/addons/postprocessing/Pass.js';

const fullscreenVertex = /* glsl */ `
  varying vec2 vUv;
  void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;

// Screen-space light shafts: render a sky-vs-silhouette mask, then march each pixel toward the
// (usually off-screen) sun and accumulate the mask with exponential decay.
class GodRaysPass extends Pass {
  constructor({ scene, camera, hidden, sunDir, color }) {
    super();
    Object.assign(this, { scene, camera, hidden, sunDir });
    this.mask = new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType });
    this.silhouette = new THREE.MeshBasicMaterial({ color: 0x000000 });
    this.quad = new FullScreenQuad(
      new THREE.ShaderMaterial({
        uniforms: {
          tDiffuse: { value: null },
          tMask: { value: this.mask.texture },
          uSun: { value: new THREE.Vector2() },
          uAspect: { value: 16 / 9 },
          uColor: { value: new THREE.Color(color) },
          uStrength: { value: 0.5 },
        },
        vertexShader: fullscreenVertex,
        fragmentShader: /* glsl */ `
          #define SAMPLES 72
          uniform sampler2D tDiffuse, tMask;
          uniform vec2 uSun;
          uniform float uAspect, uStrength;
          uniform vec3 uColor;
          varying vec2 vUv;
          void main() {
            vec4 base = texture2D(tDiffuse, vUv);
            vec2 delta = (vUv - uSun) * 0.9 / float(SAMPLES);
            vec2 uv = vUv;
            float decay = 1.0, sum = 0.0;
            for (int i = 0; i < SAMPLES; i++) {
              uv -= delta;
              float nearSun = exp(-length((uv - uSun) * vec2(uAspect, 1.0)) * 1.8);
              sum += texture2D(tMask, clamp(uv, 0.0, 1.0)).r * nearSun * decay;
              decay *= 0.985;
            }
            gl_FragColor = vec4(base.rgb + uColor * (sum / float(SAMPLES)) * uStrength, base.a);
          }`,
      }),
    );
    this.sunWorld = new THREE.Vector3();
  }

  setSize(width, height) {
    this.mask.setSize(Math.ceil(width / 2), Math.ceil(height / 2));
    this.quad.material.uniforms.uAspect.value = width / height;
  }

  render(renderer, writeBuffer, readBuffer) {
    const { scene, camera } = this;
    const fogColor = scene.fog.color.clone();
    const clearColor = renderer.getClearColor(new THREE.Color());
    const clearAlpha = renderer.getClearAlpha();
    scene.fog.color.setRGB(0.1, 0.1, 0.1);
    scene.overrideMaterial = this.silhouette;
    for (const o of this.hidden) o.visible = false;
    renderer.setRenderTarget(this.mask);
    renderer.setClearColor(0xffffff, 1);
    renderer.clear();
    renderer.render(scene, camera);
    for (const o of this.hidden) o.visible = true;
    scene.overrideMaterial = null;
    scene.fog.color.copy(fogColor);
    renderer.setClearColor(clearColor, clearAlpha);

    this.sunWorld.copy(camera.position).addScaledVector(this.sunDir, 1000).project(camera);
    const u = this.quad.material.uniforms;
    u.uSun.value.set(this.sunWorld.x * 0.5 + 0.5, this.sunWorld.y * 0.5 + 0.5);
    u.tDiffuse.value = readBuffer.texture;
    renderer.setRenderTarget(this.renderToScreen ? null : writeBuffer);
    this.quad.render(renderer);
  }

  dispose() {
    this.mask.dispose();
    this.quad.dispose();
  }
}

const GradeShader = {
  uniforms: {
    tDiffuse: { value: null },
    uFade: { value: 1 },
    uVignette: { value: 0.35 },
    uAspect: { value: 16 / 9 },
    uGrainSeed: { value: 0 },
  },
  vertexShader: fullscreenVertex,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform float uFade, uVignette, uAspect, uGrainSeed;
    varying vec2 vUv;
    float h(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
    void main() {
      vec3 c = texture2D(tDiffuse, vUv).rgb;
      float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
      c = mix(c, c * vec3(1.05, 1.0, 0.9), 0.7);
      c += vec3(0.0, 0.01, 0.025) * (1.0 - l);
      c = mix(vec3(l), c, 1.18);
      c = mix(c, smoothstep(0.0, 1.0, c), 0.25);
      float r = length((vUv - 0.5) * vec2(uAspect, 1.0));
      c *= 1.0 - uVignette * smoothstep(0.3, 1.05, r);
      c += (h(gl_FragCoord.xy + uGrainSeed) - 0.5) * 0.022;
      gl_FragColor = vec4(c * uFade, 1.0);
    }`,
};

export function buildPost({ renderer, scene, camera, spec, sunDir, hidden }) {
  const composer = new EffectComposer(renderer);
  composer.addPass(new RenderPass(scene, camera));
  composer.addPass(new GodRaysPass({ scene, camera, hidden, sunDir, color: spec.sun.color }));
  const bloom = new UnrealBloomPass(new THREE.Vector2(1, 1), 0.25, 0.4, 1.0);
  composer.addPass(bloom);
  composer.addPass(new OutputPass());
  const grade = new ShaderPass(GradeShader);
  grade.uniforms.uVignette.value = spec.grade.vignette;
  composer.addPass(grade);

  const [fadeIn0, fadeIn1] = spec.grade.fade_in_s;
  const [fadeOut0, fadeOut1] = spec.grade.fade_out_s;
  return {
    setSize(width, height) {
      composer.setSize(width, height);
      grade.uniforms.uAspect.value = width / height;
    },
    render(t, frame) {
      const fadeIn = THREE.MathUtils.clamp((t - fadeIn0) / (fadeIn1 - fadeIn0), 0, 1);
      const fadeOut = THREE.MathUtils.clamp((fadeOut1 - t) / (fadeOut1 - fadeOut0), 0, 1);
      grade.uniforms.uFade.value = Math.min(fadeIn, fadeOut);
      grade.uniforms.uGrainSeed.value = (frame * 37.13) % 1000;
      composer.render(0);
    },
  };
}
