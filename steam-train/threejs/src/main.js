import * as THREE from 'three';
import { installHeightFog } from './fog.js';
import { buildEnvironment } from './environment.js';
import { buildForest } from './forest.js';
import { buildLocomotive } from './locomotive.js';
import { buildSmoke } from './smoke.js';
import { buildPost } from './post.js';
import { buildShafts } from './shafts.js';

const loadJson = async (url) => (await fetch(url)).json();
const [spec, timeline] = await Promise.all([loadJson('/shared/scene.json'), loadJson('/shared/timeline.json')]);

installHeightFog(spec);

const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(1);
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 0.95;
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFShadowMap;
renderer.shadowMap.autoUpdate = false;
document.body.appendChild(renderer.domElement);

const scene = new THREE.Scene();
scene.fog = new THREE.FogExp2(spec.fog.color, spec.fog.density_per_m);
const camera = new THREE.PerspectiveCamera(spec.camera.vertical_fov_deg, 16 / 9, spec.camera.near, spec.camera.far);

const env = buildEnvironment(spec, scene);
const loco = buildLocomotive(spec);
const smoke = buildSmoke(spec);
const shafts = buildShafts(spec);
scene.add(buildForest(spec), loco.group, smoke.group, shafts);
const post = buildPost({ renderer, scene, camera, spec, sunDir: env.sunDir, hidden: [env.sky, smoke.group, shafts] });

const target = new THREE.Vector3();

window.setSize = (width, height) => {
  renderer.setSize(width, height, false);
  camera.aspect = width / height;
  camera.updateProjectionMatrix();
  post.setSize(width, height);
};

window.renderFrame = (frame) => {
  const state = timeline.frames[frame];
  const t = frame / spec.output.fps;
  camera.position.fromArray(state.cam_pos);
  target.fromArray(state.cam_target);
  camera.lookAt(target);
  camera.updateMatrixWorld();
  env.update(camera, target);
  loco.update(state.loco_front_x, state.wheel_angle_rad);
  smoke.update(t);
  renderer.shadowMap.needsUpdate = true;
  post.render(t, frame);
  return renderer.domElement.toDataURL('image/png');
};

window.setSize(spec.output.preview.width, spec.output.preview.height);
window.sceneInfo = {
  frames: timeline.frames.length,
  gpu: (() => {
    const gl = renderer.getContext();
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
  })(),
};
window.sceneReady = true;
