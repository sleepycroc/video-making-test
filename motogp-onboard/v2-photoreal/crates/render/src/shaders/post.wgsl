struct Post {
    params: vec4<f32>,
    lens: vec4<f32>,
    grade: vec4<f32>,
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var bloom: texture_2d<f32>;

struct FsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FsOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: FsOut;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return o;
}

@fragment
fn fs_accum(i: FsOut) -> @location(0) vec4<f32> {
    let c = textureLoad(src, vec2<i32>(i.clip.xy), 0).rgb;
    let safe = select(c, vec3<f32>(0.0), c != c);
    return vec4<f32>(min(safe, vec3<f32>(6.0e4)) * post.params.x, 1.0);
}

@fragment
fn fs_down(i: FsOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(src, 0));
    var c = vec3<f32>(0.0);
    c = c + textureSampleLevel(src, lin, i.uv + texel * vec2<f32>(-1.0, -1.0), 0.0).rgb;
    c = c + textureSampleLevel(src, lin, i.uv + texel * vec2<f32>(1.0, -1.0), 0.0).rgb;
    c = c + textureSampleLevel(src, lin, i.uv + texel * vec2<f32>(-1.0, 1.0), 0.0).rgb;
    c = c + textureSampleLevel(src, lin, i.uv + texel * vec2<f32>(1.0, 1.0), 0.0).rgb;
    c = c * 0.25;
    if (post.params.y > 0.5) {
        let l = max(max(c.r, c.g), c.b) * post.params.z;
        let k = max(l - 1.0, 0.0) / max(l, 1e-4);
        c = c * k;
    }
    return vec4<f32>(c, 1.0);
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    let m1 = mat3x3<f32>(
        vec3<f32>(0.59719, 0.07600, 0.02840),
        vec3<f32>(0.35458, 0.90834, 0.13383),
        vec3<f32>(0.04823, 0.01566, 0.83777));
    let m2 = mat3x3<f32>(
        vec3<f32>(1.60475, -0.10208, -0.00327),
        vec3<f32>(-0.53108, 1.10813, -0.07276),
        vec3<f32>(-0.07367, -0.00605, 1.07602));
    let v = m1 * x;
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return clamp(m2 * (a / b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs_final(i: FsOut) -> @location(0) vec4<f32> {
    let aspect = post.size.x / post.size.y;
    var p = (i.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r2 = dot(p, p);
    let k1 = post.lens.x;
    let zoom = post.lens.y;
    let distort = (1.0 + k1 * r2) * zoom;
    let ca = post.lens.z;
    let uv_g = p * distort / vec2<f32>(aspect, 1.0) + 0.5;
    let uv_r = p * distort * (1.0 + ca * r2) / vec2<f32>(aspect, 1.0) + 0.5;
    let uv_b = p * distort * (1.0 - ca * r2) / vec2<f32>(aspect, 1.0) + 0.5;
    var c = vec3<f32>(
        textureSampleLevel(src, lin, uv_r, 0.0).r,
        textureSampleLevel(src, lin, uv_g, 0.0).g,
        textureSampleLevel(src, lin, uv_b, 0.0).b);
    var b = vec3<f32>(0.0);
    let w = array<f32, 6>(0.0, 0.35, 0.3, 0.25, 0.2, 0.15);
    for (var m = 1; m < 6; m = m + 1) {
        b = b + textureSampleLevel(bloom, lin, uv_g, f32(m)).rgb * w[m];
    }
    c = c + b * post.lens.w;
    c = c * post.params.z;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(vec3<f32>(lum), c, post.grade.x);
    c = aces(c);
    c = pow(c, vec3<f32>(post.grade.y));
    let vig = 1.0 - post.grade.z * pow(r2 * 1.6, 1.6);
    c = c * clamp(vig, 0.0, 1.0);
    var o = srgb(c);
    let g = hash(vec3<f32>(i.clip.xy, post.params.w)) - 0.5;
    o = o + g * post.grade.w * (0.6 + 0.4 * (1.0 - dot(o, vec3<f32>(0.333))));
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
