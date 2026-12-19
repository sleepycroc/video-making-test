// Height fog with sun in-scattering. Replaces three's fog chunks so every built-in material
// (instanced or not) gets the same mist; the smoke shader reuses fogGLSL() directly.
import * as THREE from 'three';

const vec3 = (v) => `vec3(${v.map((n) => n.toFixed(5)).join(', ')})`;

export function fogGLSL(spec) {
  const sun = new THREE.Vector3(...spec.sun.direction_to_sun).normalize();
  const scatter = new THREE.Color(spec.sky.sun_glow);
  return /* glsl */ `
  // exp fog whose density decays with height (scale FOG_FALLOFF); returns the fogged colour.
  vec3 applyHeightFog(vec3 col, vec3 worldPos, vec3 camPos, vec3 fogCol, float density) {
    const float FOG_FALLOFF = ${spec.fog.height_falloff_m.toFixed(3)};
    vec3 ray = worldPos - camPos;
    float dist = length(ray);
    float h0 = exp(-max(camPos.y, 0.0) / FOG_FALLOFF);
    float h1 = exp(-max(worldPos.y, 0.0) / FOG_FALLOFF);
    float avg = abs(ray.y) > 0.01 ? FOG_FALLOFF * (h0 - h1) / ray.y : h0;
    avg = mix(0.2, 1.0, clamp(avg, 0.0, 1.0)); // keep some haze aloft so treetops recede
    float amount = 1.0 - exp(-density * dist * avg);
    float cosSun = max(dot(ray / max(dist, 1e-4), ${vec3(sun.toArray())}), 0.0);
    float phase = 0.42 + 0.5 * pow(cosSun, 3.0) + 0.6 * pow(cosSun, 12.0); // forward-scattering haze
    vec3 tint = mix(fogCol, ${vec3(scatter.toArray())}, pow(cosSun, 6.0) * 0.7) * phase;
    return mix(col, tint, amount);
  }`;
}

export function installHeightFog(spec) {
  THREE.ShaderChunk.fog_pars_vertex = /* glsl */ `
  #ifdef USE_FOG
    varying vec3 vFogWorld;
  #endif`;
  THREE.ShaderChunk.fog_vertex = /* glsl */ `
  #ifdef USE_FOG
    vec4 fogWorld = vec4(transformed, 1.0);
    #ifdef USE_INSTANCING
      fogWorld = instanceMatrix * fogWorld;
    #endif
    vFogWorld = (modelMatrix * fogWorld).xyz;
  #endif`;
  THREE.ShaderChunk.fog_pars_fragment = /* glsl */ `
  #ifdef USE_FOG
    uniform vec3 fogColor;
    uniform float fogDensity;
    varying vec3 vFogWorld;
    ${fogGLSL(spec)}
  #endif`;
  THREE.ShaderChunk.fog_fragment = /* glsl */ `
  #ifdef USE_FOG
    gl_FragColor.rgb = applyHeightFog(gl_FragColor.rgb, vFogWorld, cameraPosition, fogColor, fogDensity);
  #endif`;
}
