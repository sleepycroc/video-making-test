const PI: f32 = 3.14159265;

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    cascades: array<mat4x4<f32>, 4>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    sh: array<vec4<f32>, 9>,
    near_rect: vec4<f32>,
    far_rect: vec4<f32>,
    splits: vec4<f32>,
    params: vec4<f32>,
    cam_fwd: vec4<f32>,
};

struct Draw {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    pbr: vec4<f32>,
    emissive: vec4<f32>,
    uvp: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var sky_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var shadow_tex: texture_depth_2d_array;
@group(0) @binding(4) var shadow_samp: sampler_comparison;
@group(0) @binding(5) var clamp_samp: sampler;

@group(1) @binding(0) var ortho_near: texture_2d<f32>;
@group(1) @binding(1) var ortho_far: texture_2d<f32>;
@group(1) @binding(2) var mat_albedo: texture_2d_array<f32>;
@group(1) @binding(3) var mat_normal: texture_2d_array<f32>;
@group(1) @binding(4) var surf_mask: texture_2d<f32>;
@group(1) @binding(5) var line_tex: texture_2d<f32>;
@group(1) @binding(6) var dash_tex: texture_2d<f32>;

@group(2) @binding(0) var<uniform> draw: Draw;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) extra: vec4<f32>,
};

// ---------------------------------------------------------------- material layers
const L_ASPHALT: i32 = 0;
const L_RUBBER: i32 = 1;
const L_GRASS: i32 = 2;
const L_GRAVEL: i32 = 3;
const L_CONCRETE: i32 = 4;
const L_KERB: i32 = 5;
const L_PAINT: i32 = 6;

fn layer_albedo(layer: i32, uv: vec2<f32>) -> vec3<f32> {
    return textureSample(mat_albedo, samp, uv, layer).rgb;
}

fn layer_nr(layer: i32, uv: vec2<f32>) -> vec4<f32> {
    let t = textureSample(mat_normal, samp, uv, layer);
    return vec4<f32>(t.rgb * 2.0 - 1.0, t.a);
}

// ---------------------------------------------------------------- sky & atmosphere
fn sky_uv(d: vec3<f32>) -> vec2<f32> {
    var u = atan2(d.y, d.x) / (2.0 * PI);
    if (u < 0.0) { u = u + 1.0; }
    let v = acos(clamp(d.z, -1.0, 1.0)) / PI;
    return vec2<f32>(u, v);
}

fn sky_radiance(d: vec3<f32>, mip: f32) -> vec3<f32> {
    return textureSampleLevel(sky_tex, samp, sky_uv(d), mip).rgb;
}

fn sh_irradiance(n: vec3<f32>) -> vec3<f32> {
    let s = frame.sh;
    var e = s[0].rgb * 0.282095
        + s[1].rgb * 0.488603 * n.y + s[2].rgb * 0.488603 * n.z + s[3].rgb * 0.488603 * n.x
        + s[4].rgb * 1.092548 * n.x * n.y + s[5].rgb * 1.092548 * n.y * n.z
        + s[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0)
        + s[7].rgb * 1.092548 * n.x * n.z + s[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    let ground = (frame.sun_color.rgb * max(frame.sun_dir.z, 0.0) + s[0].rgb * 0.9) * 0.11 / PI;
    e = max(e, vec3<f32>(0.0)) + ground * PI * clamp(-n.z * 0.5 + 0.5, 0.0, 1.0) * 0.5;
    return e;
}

fn env_radiance(d: vec3<f32>, rough: f32) -> vec3<f32> {
    let mip = clamp(rough * 7.0, 0.0, 7.0);
    let up = vec3<f32>(d.xy, max(d.z, 0.02));
    let sky = sky_radiance(normalize(up), mip);
    let ground = (frame.sun_color.rgb * max(frame.sun_dir.z, 0.0) + frame.sh[0].rgb) * 0.1 / PI;
    return mix(ground, sky, smoothstep(-0.08, 0.04, d.z));
}

fn apply_fog(col: vec3<f32>, rel: vec3<f32>) -> vec3<f32> {
    let dist = length(rel);
    let dir = rel / max(dist, 1e-3);
    let h = frame.cam_pos.z - 250.0;
    let dens = frame.params.w;
    let beta_r = vec3<f32>(5.8e-6, 13.5e-6, 33.1e-6) * 1.0;
    let beta_m = 26e-6 * 1.1 * 1.6;
    let fall = max(abs(dir.z) * dist, 1.0);
    let hr = (1.0 - exp(-fall / 8000.0)) * 8000.0 / fall;
    let hm = (1.0 - exp(-fall / 1200.0)) * 1200.0 / fall;
    let tau = (beta_r * hr + vec3<f32>(beta_m * hm)) * dist * dens * exp(-max(h, 0.0) / 1500.0);
    let t = exp(-tau);
    let horizon = normalize(vec3<f32>(dir.xy, max(dir.z, 0.03)));
    let ins = sky_radiance(horizon, 5.0);
    return col * t + ins * (vec3<f32>(1.0) - t);
}

// ---------------------------------------------------------------- shadows
fn shadow_factor(rel: vec3<f32>, n: vec3<f32>) -> f32 {
    let depth = dot(rel, frame.cam_fwd.xyz);
    var c: i32 = 3;
    if (depth < frame.splits.x) { c = 0; } else if (depth < frame.splits.y) { c = 1; } else if (depth < frame.splits.z) { c = 2; }
    if (depth > frame.splits.w) { return 1.0; }
    let bias_n = array<f32, 4>(0.004, 0.02, 0.08, 0.35);
    let p = frame.cascades[c] * vec4<f32>(rel + n * bias_n[c], 1.0);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return 1.0; }
    let texel = 1.0 / 2048.0;
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let o = vec2<f32>(f32(x), f32(y)) * texel * 1.25;
            sum = sum + textureSampleCompareLevel(shadow_tex, shadow_samp, uv + o, c, p.z - 0.0005);
        }
    }
    return sum / 9.0;
}

// ---------------------------------------------------------------- BRDF
fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    let k = a * 0.5;
    return 0.25 / ((nv * (1.0 - k) + k) * (nl * (1.0 - k) + k));
}

fn env_brdf(f0: vec3<f32>, rough: f32, nv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = rough * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

struct Surface {
    albedo: vec3<f32>,
    n: vec3<f32>,
    metallic: f32,
    rough: f32,
    clearcoat: f32,
    ao: f32,
    emissive: vec3<f32>,
};

fn shade(s: Surface, rel: vec3<f32>, geo_n: vec3<f32>) -> vec3<f32> {
    let v = -normalize(rel);
    let l = frame.sun_dir.xyz;
    let n = s.n;
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let h = normalize(l + v);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a = max(s.rough * s.rough, 0.002);
    let f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let spec = d_ggx(nh, a) * v_smith(nv, nl, a) * f;
    let diff = (vec3<f32>(1.0) - f) * (1.0 - s.metallic) * s.albedo / PI;
    var sh = 1.0;
    if (nl > 0.0) { sh = shadow_factor(rel, geo_n); }
    var col = (diff + spec) * frame.sun_color.rgb * nl * sh;
    let irr = sh_irradiance(n);
    let ref_dir = reflect(-v, n);
    let spec_occ = clamp(s.ao * 1.2, 0.0, 1.0);
    col = col + irr * s.albedo * (1.0 - s.metallic) / PI * s.ao;
    col = col + env_radiance(ref_dir, s.rough) * env_brdf(f0, s.rough, nv) * spec_occ * mix(0.4, 1.0, sh);
    if (s.clearcoat > 0.0) {
        let fc = 0.04 + 0.96 * pow(1.0 - vh, 5.0);
        let cc = d_ggx(nh, 0.0025) * v_smith(nv, nl, 0.05) * fc * s.clearcoat;
        col = col * (1.0 - fc * s.clearcoat) + vec3<f32>(cc) * frame.sun_color.rgb * nl * sh;
        col = col + env_radiance(reflect(-v, geo_n), 0.03) * (0.04 + 0.96 * pow(1.0 - nv, 5.0)) * s.clearcoat * spec_occ;
    }
    return col + s.emissive;
}

fn perturb(n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, tn: vec3<f32>, strength: f32) -> vec3<f32> {
    return normalize(n + (t * tn.x + b * tn.y) * strength);
}

fn cotangent(n: vec3<f32>, p: vec3<f32>, uv: vec2<f32>) -> mat2x3<f32> {
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let inv = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-12));
    return mat2x3<f32>(t * inv, b * inv);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// ---------------------------------------------------------------- generic vertex
@vertex
fn vs_mesh(v: VIn) -> VOut {
    var o: VOut;
    let w = draw.model * vec4<f32>(v.pos, 1.0);
    o.rel = w.xyz;
    o.normal = normalize((draw.model * vec4<f32>(v.normal, 0.0)).xyz);
    o.uv = v.uv;
    o.clip = frame.view_proj * w;
    o.extra = vec4<f32>(v.pos, 0.0);
    return o;
}

@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let w = draw.model * vec4<f32>(v.pos, 1.0);
    return frame.view_proj * w;
}

struct Inst {
    @location(3) c0: vec4<f32>,
    @location(4) c1: vec4<f32>,
    @location(5) c2: vec4<f32>,
    @location(6) c3: vec4<f32>,
    @location(7) extra: vec4<f32>,
};

fn tree_vertex(v: VIn, inst: Inst) -> VOut {
    var o: VOut;
    let sway = sin(frame.cam_pos.w * 1.3 + inst.extra.x * 0.37) * 0.012 * max(v.pos.z - 0.35, 0.0);
    let v2 = vec3<f32>(v.pos.x + sway, v.pos.y + sway * 0.6, v.pos.z);
    let m = mat4x4<f32>(inst.c0, inst.c1, inst.c2, inst.c3);
    let w = m * vec4<f32>(v2, 1.0);
    o.rel = w.xyz;
    o.normal = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    o.uv = v.uv;
    o.clip = frame.view_proj * w;
    o.extra = vec4<f32>(inst.extra.x, v.pos.z * 1.4, 0.0, 1.0);
    return o;
}

@vertex
fn vs_tree(v: VIn, inst: Inst) -> VOut {
    return tree_vertex(v, inst);
}

@vertex
fn vs_tree_shadow(v: VIn, inst: Inst) -> VOut {
    return tree_vertex(v, inst);
}

@fragment
fn fs_shadow_cutout(i: VOut) {
    let layer = i32(draw.emissive.w);
    if (draw.pbr.w == 1.0 && layer >= 0) {
        let a = textureSample(mat_albedo, samp, i.uv * draw.uvp.xy, layer).a;
        if (a < 0.5) { discard; }
    }
}

// ---------------------------------------------------------------- terrain
fn ortho_uv(xy: vec2<f32>, r: vec4<f32>) -> vec2<f32> {
    return vec2<f32>((xy.x - r.x) / (r.z - r.x), 1.0 - (xy.y - r.y) / (r.w - r.y));
}

@fragment
fn fs_terrain(i: VOut) -> @location(0) vec4<f32> {
    let world = i.rel + frame.cam_pos.xyz;
    let xy = world.xy;
    let dist = length(i.rel);
    let nr = frame.near_rect;
    let in_near = xy.x > nr.x && xy.x < nr.z && xy.y > nr.y && xy.y < nr.w;
    var base = textureSample(ortho_far, clamp_samp, ortho_uv(xy, frame.far_rect)).rgb;
    let near_c = textureSample(ortho_near, clamp_samp, ortho_uv(xy, nr)).rgb;
    let edge = min(min(xy.x - nr.x, nr.z - xy.x), min(xy.y - nr.y, nr.w - xy.y));
    let nw = select(0.0, smoothstep(0.0, 60.0, edge), in_near);
    base = mix(base, near_c, nw);
    var mask = vec4<f32>(0.0);
    if (in_near) { mask = textureSample(surf_mask, clamp_samp, ortho_uv(xy, nr)); }
    let luma = dot(base, vec3<f32>(0.3, 0.55, 0.15));
    let greenness = clamp((base.g - max(base.r, base.b)) * 12.0, 0.0, 1.0);
    let duv_grass = xy / 4.0;
    let duv_gravel = xy / 3.0;
    let grass = layer_albedo(L_GRASS, duv_grass);
    let gravel = layer_albedo(L_GRAVEL, duv_gravel);
    let paint = layer_albedo(L_PAINT, xy / 4.0);
    let runoff = layer_albedo(L_ASPHALT, xy / 4.0);
    let near_fade = 1.0 - smoothstep(120.0, 600.0, dist);
    let grass_w = clamp(greenness * (1.0 - mask.r - mask.g - mask.b), 0.0, 1.0);
    var detail = vec3<f32>(1.0);
    let gnorm = grass / max(dot(grass, vec3<f32>(0.333)), 0.02);
    detail = mix(detail, gnorm * 0.333, grass_w);
    var alb = base * mix(vec3<f32>(1.0), detail, near_fade * 0.85);
    alb = mix(alb, mix(base, gravel, 0.55), mask.r * near_fade);
    alb = mix(alb, mix(base, paint, 0.6), mask.g * near_fade);
    alb = mix(alb, mix(base, runoff, 0.5), mask.b * near_fade);
    alb = alb * 0.92;
    var n = normalize(i.normal);
    let tb = mat2x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
    let gn = layer_nr(L_GRASS, duv_grass);
    let grn = layer_nr(L_GRAVEL, duv_gravel);
    var tn = mix(vec3<f32>(0.0, 0.0, 1.0), gn.xyz, grass_w);
    tn = mix(tn, grn.xyz, mask.r);
    n = perturb(n, tb[0], tb[1], tn, 0.9 * near_fade);
    var s: Surface;
    s.albedo = alb;
    s.n = n;
    s.metallic = 0.0;
    s.rough = mix(0.92, 0.75, mask.b + mask.g);
    s.clearcoat = 0.0;
    s.ao = mix(1.0, 0.75 + 0.25 * luma * 4.0, 0.3) * mix(1.0, 0.8, grass_w * near_fade);
    s.emissive = vec3<f32>(0.0);
    let col = shade(s, i.rel, normalize(i.normal));
    return vec4<f32>(apply_fog(col, i.rel), 1.0);
}

// ---------------------------------------------------------------- track
@fragment
fn fs_track(i: VOut) -> @location(0) vec4<f32> {
    let s_m = i.uv.x;
    let lat = i.uv.y;
    let world = i.rel + frame.cam_pos.xyz;
    let len = frame.params.x;
    let n_line = frame.params.y;
    let lu = fract(s_m / len);
    let line = textureSampleLevel(line_tex, clamp_samp, vec2<f32>(lu, 0.5), 0.0);
    let tuv = world.xy / 4.0;
    var alb = layer_albedo(L_ASPHALT, tuv);
    var nr = layer_nr(L_ASPHALT, tuv);
    let rub_alb = layer_albedo(L_RUBBER, tuv);
    let rub_nr = layer_nr(L_RUBBER, tuv);
    let wob = (vnoise(vec2<f32>(s_m * 0.05, 3.7)) - 0.5) * 0.8;
    let rub = exp(-pow((lat - line.r - wob) / 1.15, 2.0)) * (0.65 + 0.35 * vnoise(vec2<f32>(s_m * 0.11, lat * 0.6)));
    alb = mix(alb, rub_alb, rub);
    nr = mix(nr, rub_nr, rub);
    let skid = line.a * exp(-pow((lat - line.r) / 0.35, 2.0)) * smoothstep(0.55, 0.9, vnoise(vec2<f32>(s_m * 0.35, lat * 3.0)));
    alb = alb * (1.0 - 0.35 * skid);
    let patch_n = vnoise(world.xy * 0.045);
    alb = alb * (0.92 + 0.16 * patch_n);
    let hl = line.g;
    let hr = line.b;
    let from_edge = select(hr - lat, lat + hl, lat < 0.0);
    var paint = 1.0 - smoothstep(0.17, 0.2, abs(from_edge - 0.18));
    if (from_edge > 0.38) { paint = 0.0; }
    let rel_s = s_m - floor(s_m / len) * len;
    let fin = min(rel_s, len - rel_s);
    if (fin < 0.6) {
        let cell = floor((lat + 20.0) / 0.6) + floor((rel_s + 0.6) / 0.6);
        paint = max(paint, select(0.0, 1.0, (cell % 2.0) < 1.0));
    }
    let grid_s = len - rel_s - 12.0;
    if (grid_s > 0.0 && grid_s < 9.0 * 8.0) {
        let row = floor(grid_s / 9.0);
        let in_row = grid_s - row * 9.0;
        let stagger = (row % 2.0) * 1.5;
        for (var k = 0; k < 3; k = k + 1) {
            let cx = -4.2 + f32(k) * 4.2 + stagger - 0.75;
            let dx = abs(lat - cx);
            let bar = in_row < 0.12 && dx < 0.9;
            let leg = in_row < 1.2 && abs(dx - 0.9) < 0.06;
            if (bar || leg) { paint = 1.0; }
        }
    }
    let paint_alb = vec3<f32>(0.78, 0.78, 0.76) * (0.85 + 0.15 * vnoise(world.xy * 3.0));
    alb = mix(alb, paint_alb, paint);
    let geo_n = normalize(i.normal);
    let tb = cotangent(geo_n, i.rel, world.xy / 4.0);
    var s: Surface;
    s.albedo = alb;
    s.n = perturb(geo_n, tb[0], tb[1], nr.xyz, mix(0.8, 0.35, paint));
    s.metallic = 0.0;
    s.rough = mix(mix(nr.w, rub_nr.w, rub), 0.55, paint);
    s.clearcoat = 0.0;
    s.ao = 1.0;
    s.emissive = vec3<f32>(0.0);
    let col = shade(s, i.rel, geo_n);
    return vec4<f32>(apply_fog(col, i.rel), 1.0);
}

@fragment
fn fs_kerb(i: VOut) -> @location(0) vec4<f32> {
    let world = i.rel + frame.cam_pos.xyz;
    let kuv = vec2<f32>(i.uv.x / 2.0, i.uv.y);
    let tex = layer_albedo(L_KERB, kuv);
    let nr = layer_nr(L_KERB, kuv);
    let dirt = 0.85 + 0.15 * vnoise(world.xy * 2.0);
    let geo_n = normalize(i.normal);
    let tb = cotangent(geo_n, i.rel, kuv);
    var s: Surface;
    s.albedo = tex * dirt;
    s.n = perturb(geo_n, tb[0], tb[1], nr.xyz, 1.0);
    s.metallic = 0.0;
    s.rough = nr.w;
    s.clearcoat = 0.0;
    s.ao = 1.0;
    s.emissive = vec3<f32>(0.0);
    return vec4<f32>(apply_fog(shade(s, i.rel, geo_n), i.rel), 1.0);
}

// ---------------------------------------------------------------- generic PBR mesh
fn mesh_surface(i: VOut) -> Surface {
    var alb = draw.base_color.rgb;
    var rough = draw.pbr.y;
    let geo_n = normalize(i.normal);
    var n = geo_n;
    let layer = i32(draw.emissive.w);
    let uv = i.uv * draw.uvp.xy;
    if (layer >= 0) {
        alb = alb * textureSample(mat_albedo, samp, uv, layer).rgb;
        let t = textureSample(mat_normal, samp, uv, layer);
        let tb = cotangent(geo_n, i.rel, uv);
        n = perturb(geo_n, tb[0], tb[1], t.rgb * 2.0 - 1.0, 1.0);
        rough = rough * t.a * 2.0;
    }
    var s: Surface;
    s.albedo = alb;
    s.n = n;
    s.metallic = draw.pbr.x;
    s.rough = clamp(rough, 0.03, 1.0);
    s.clearcoat = draw.pbr.z;
    s.ao = 1.0;
    s.emissive = draw.emissive.rgb;
    return s;
}

@fragment
fn fs_mesh(i: VOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    var s = mesh_surface(i);
    if (!ff) { s.n = -s.n; }
    if (i.extra.w > 0.5) {
        let seed = i.extra.x;
        let hue = vec3<f32>(0.85 + 0.3 * fract(seed * 0.137), 0.9 + 0.2 * fract(seed * 0.071), 0.8 + 0.3 * fract(seed * 0.213));
        s.albedo = s.albedo * hue * (0.75 + 0.5 * fract(seed * 0.0191));
        s.ao = 0.55 + 0.45 * clamp((i.extra.y) , 0.0, 1.0);
    }
    let layer = i32(draw.emissive.w);
    if (draw.pbr.w == 1.0 && layer >= 0) {
        let a = textureSample(mat_albedo, samp, i.uv * draw.uvp.xy, layer).a;
        if (a < 0.5) { discard; }
    }
    if (draw.pbr.w == 4.0) {
        let along = i.uv.x;
        let h = i.uv.y;
        let post = fract(along / 3.0) < 0.035;
        let rail = h < 0.12 || abs(h - 3.4) < 0.06 || abs(h - 1.7) < 0.04;
        let dist = length(i.rel);
        let gx = abs(fract(along / 0.06 + h / 0.06) - 0.5) * 2.0;
        let gy = abs(fract(along / 0.06 - h / 0.06) - 0.5) * 2.0;
        var wire = min(gx, gy) < 0.08;
        if (dist > 12.0) {
            let coverage = 0.16;
            wire = hash12(i.clip.xy + vec2<f32>(frame.cam_pos.w * 913.0, frame.cam_pos.w * 377.0)) < coverage;
        }
        if (!(post || rail || wire)) { discard; }
    }
    if (draw.pbr.w == 5.0) {
        let along = i.uv.x;
        let h = i.uv.y;
        let bay = fract(along / 4.5);
        let floor_h = 3.6;
        let storey = floor(h / floor_h);
        let in_floor = h - storey * floor_h;
        let tint = 0.9 + 0.2 * hash12(vec2<f32>(floor(along / 4.5), storey));
        if (storey < 0.5) {
            if (bay > 0.08 && bay < 0.92 && in_floor < 3.0) {
                let slat = 0.85 + 0.15 * step(0.5, fract(in_floor * 6.0));
                s.albedo = vec3<f32>(0.32, 0.33, 0.35) * slat * tint;
                s.metallic = 0.6;
                s.rough = 0.45;
            }
        } else if (in_floor > 0.9 && in_floor < 2.9 && bay > 0.05 && bay < 0.95) {
            s.albedo = vec3<f32>(0.04, 0.05, 0.06);
            s.metallic = 0.0;
            s.rough = 0.06;
            s.clearcoat = 1.0;
        }
        if (fract(h / floor_h) * floor_h < 0.25) {
            s.albedo = vec3<f32>(0.78, 0.78, 0.76);
        }
    }
    if (draw.pbr.w == 3.0) {
        let d = textureSample(dash_tex, clamp_samp, i.uv).rgb;
        s.albedo = vec3<f32>(0.01);
        s.rough = 0.08;
        s.emissive = d * draw.uvp.w;
    }
    let col = shade(s, i.rel, select(-normalize(i.normal), normalize(i.normal), ff));
    return vec4<f32>(apply_fog(col, i.rel), 1.0);
}

@fragment
fn fs_glass(i: VOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    var n = normalize(i.normal);
    if (!ff) { n = -n; }
    let v = -normalize(i.rel);
    let nv = abs(dot(n, v));
    let fres = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
    let r = reflect(-v, n);
    let world = i.rel + frame.cam_pos.xyz;
    let smudge = vnoise(i.uv * 23.0) * vnoise(i.uv * 7.0 + 3.0);
    let refl = env_radiance(r, 0.05 + 0.25 * smudge);
    let l = frame.sun_dir.xyz;
    let h = normalize(l + v);
    let glint = d_ggx(max(dot(n, h), 0.0), 0.02) * 0.25 * frame.sun_color.rgb * max(dot(n, l), 0.0);
    let tint = draw.base_color.rgb;
    let opacity = draw.uvp.z;
    let haze = sh_irradiance(n) * 0.02 * smudge;
    let col = refl * fres + glint * fres + haze;
    let a = clamp(opacity + fres * 0.6 + smudge * 0.05, 0.0, 1.0);
    return vec4<f32>(col + tint * opacity * 0.02 * frame.sun_color.rgb, a);
}

// ---------------------------------------------------------------- sky
struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vi: u32) -> SkyOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: SkyOut;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let far = frame.inv_view_proj * vec4<f32>(i.ndc, 1e-7, 1.0);
    let d = normalize(far.xyz / far.w);
    var col = sky_radiance(normalize(vec3<f32>(d.xy, max(d.z, 0.0))), 0.0);
    let cosang = dot(d, frame.sun_dir.xyz);
    let disk = smoothstep(0.999955, 0.999975, cosang);
    col = col + frame.sun_color.rgb * disk * 2400.0;
    return vec4<f32>(col, 1.0);
}
