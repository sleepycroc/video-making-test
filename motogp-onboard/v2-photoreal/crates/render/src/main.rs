mod actors;
mod camera;
mod dash;
mod gpu;
mod overlay;
mod renderer;
mod scene;
mod sky;
mod textures;

use actors::{Forest, Model, RiderCache};
use camera::Camera;
use common::{BikeState, Team, Telemetry};
use glam::{DMat3, DVec3, Mat4};
use renderer::{GpuMesh, Item, Look, Mat, Pipe, Renderer};
use std::io::Write;

struct Args {
    still: Vec<f64>,
    test_s: Option<f64>,
    start: f64,
    duration: Option<f64>,
    fps: f64,
    w: u32,
    h: u32,
    sub: u32,
    shutter: f64,
    crf: u32,
    out: String,
}

fn parse_args() -> Args {
    let mut a = Args {
        still: Vec::new(),
        test_s: None,
        start: 0.0,
        duration: None,
        fps: 60.0,
        w: 1920,
        h: 1080,
        sub: 6,
        shutter: 1.0 / 150.0,
        crf: 20,
        out: String::new(),
    };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        let val = v.get(i + 1).cloned().unwrap_or_default();
        match v[i].as_str() {
            "--still" => a.still = val.split(',').map(|x| x.parse().expect("--still t1,t2,..")).collect(),
            "--test-s" => a.test_s = Some(val.parse().expect("--test-s <metres>")),
            "--start" => a.start = val.parse().expect("--start"),
            "--duration" => a.duration = Some(val.parse().expect("--duration")),
            "--fps" => a.fps = val.parse().expect("--fps"),
            "--size" => {
                let (w, h) = val.split_once('x').expect("--size WxH");
                a.w = w.parse().unwrap();
                a.h = h.parse().unwrap();
            }
            "--sub" => a.sub = val.parse().expect("--sub"),
            "--shutter" => a.shutter = val.parse().expect("--shutter"),
            "--crf" => a.crf = val.parse().expect("--crf"),
            "--out" => a.out = val,
            other => panic!("unknown arg {other}"),
        }
        i += 2;
    }
    a
}

fn test_camera(world: &scene::World, s: f64) -> Camera {
    let i = world.track_index(s);
    let (t, right) = world.frame_at(i);
    let p = world.track.points[i].pos;
    let f = DVec3::new(t.x, t.y, -0.04).normalize();
    let l = DVec3::new(-right.x, -right.y, 0.0);
    let u = l.cross(f).normalize();
    Camera { pos: DVec3::new(p[0], p[1], p[2] + 1.05), basis: DMat3::from_cols(f, l, u), hfov_deg: 100.0 }
}

struct Static {
    mesh: GpuMesh,
    pipe: Pipe,
    mat: Mat,
    max_cascade: u32,
}

fn build_statics(gpu: &gpu::Gpu, world: &scene::World, layers: &textures::Layers) -> Vec<Static> {
    let t0 = std::time::Instant::now();
    let near = world.near_rect;
    let mut out = Vec::new();
    let flat = Mat::plain([1.0, 1.0, 1.0], 0.9);
    let mut add = |m: &scene::CpuMesh, label: &str, pipe: Pipe, mat: Mat, max_cascade: u32| {
        if !m.indices.is_empty() {
            out.push(Static { mesh: GpuMesh::new(gpu, m, label), pipe, mat, max_cascade });
        }
    };
    add(&scene::terrain_grid(&world.terrain, world.terrain_rect(), 16.0, Some(near), None), "terrain_far", Pipe::Terrain, flat, 3);
    let carve = scene::Carve::new(world, near, 2.0);
    add(&scene::terrain_grid(&world.terrain, near, 2.0, None, Some(&carve)), "terrain_near", Pipe::Terrain, flat, 3);
    add(&scene::track_ribbon(world), "track", Pipe::Track, flat, 3);
    add(&scene::kerbs(world), "kerbs", Pipe::Kerb, flat, 3);
    let mut concrete = Mat::plain([0.82, 0.8, 0.76], 0.85);
    concrete.layer = layers.get("concrete");
    concrete.uv_scale = [0.25, 0.25];
    let mut roof = Mat::plain([0.72, 0.73, 0.74], 0.4);
    roof.metallic = 0.7;
    let mut facade = Mat::plain([0.86, 0.85, 0.82], 0.8);
    facade.kind = 5.0;
    let mut crowd = Mat::plain([1.0, 1.0, 1.0], 0.9);
    crowd.layer = layers.get("crowd");
    crowd.uv_scale = [0.08, 0.25];
    let b = scene::buildings(world);
    add(&b.walls, "walls", Pipe::MeshTwoSided, facade, 3);
    add(&b.roofs, "roofs", Pipe::MeshTwoSided, roof, 3);
    add(&b.stands, "stands", Pipe::MeshTwoSided, crowd, 3);
    add(&b.stand_structure, "stand_structure", Pipe::MeshTwoSided, concrete, 3);
    let textured = |name: &str, u: f32, v: f32, rough: f32| {
        let mut m = Mat::plain([1.0, 1.0, 1.0], rough);
        m.layer = layers.get(name);
        m.uv_scale = [u, v];
        m
    };
    let mut armco = Mat::plain([0.75, 0.76, 0.78], 0.35);
    armco.metallic = 1.0;
    let mut fence = Mat::plain([0.42, 0.43, 0.44], 0.45);
    fence.metallic = 0.9;
    fence.kind = 4.0;
    for (kind, mat) in [
        ("air_fence", textured("air_fence", 0.25, 0.55, 0.7)),
        ("tyre_wall", textured("tyre_wall", 0.5, 1.0, 0.85)),
        ("armco", armco),
        ("concrete_wall", concrete),
        ("pit_wall", Mat::plain([0.78, 0.78, 0.76], 0.6)),
        ("debris_fence", fence),
    ] {
        add(&scene::barriers(world, kind), kind, Pipe::MeshTwoSided, mat, 2);
    }
    eprintln!("statics built in {:.1}s ({} meshes)", t0.elapsed().as_secs_f32(), out.len());
    out
}

struct Actors {
    cockpit: Model,
    hands: Model,
    rival_bikes: Vec<Model>,
    riders: RiderCache,
    forest: Forest,
}

fn main() {
    renderer::vertex_size_check();
    let args = parse_args();
    let gpu = gpu::Gpu::new();
    let world = scene::World::load();
    let telemetry: Option<Telemetry> = std::fs::read(common::assets_dir().join("telemetry.json"))
        .ok()
        .map(|b| serde_json::from_slice(&b).expect("telemetry parse"));
    let sun = DVec3::from(world.scene.sun_dir).as_vec3().normalize();
    eprintln!("sun elevation {:.1} deg", sun.z.asin().to_degrees());
    let t0 = std::time::Instant::now();
    let sky = sky::build(sun, world.track.points[0].pos[2] as f32);
    eprintln!("sky {:.1}s, sun {:?}, sky E(up) {:?}", t0.elapsed().as_secs_f32(), sky.sun_color, sky.sh[0] * 0.282095 + sky.sh[2] * 0.488603);
    let layers = textures::Layers::build(models::textures());
    let tex = textures::scene_textures(&gpu, &world, &layers, telemetry.as_ref());
    let r = Renderer::new(&gpu, args.w, args.h, &sky, &tex);
    let statics = build_statics(&gpu, &world, &layers);
    let mut actors = Actors {
        cockpit: Model::new(&gpu, &models::cockpit(Team::DucatiLenovo), &layers, "cockpit"),
        hands: Model::new(&gpu, &models::player_hands(), &layers, "hands"),
        rival_bikes: telemetry
            .as_ref()
            .map(|t| t.rivals.iter().map(|rv| Model::new(&gpu, &models::bike(rv.team, rv.number), &layers, "bike")).collect())
            .unwrap_or_default(),
        riders: RiderCache { models: Default::default() },
        forest: Forest::new(&gpu, &layers, &world.scene.trees),
    };
    eprintln!("{} trees, {} rivals", world.scene.trees.len(), actors.rival_bikes.len());
    let look = Look { lens: [-0.07, 0.93, 0.004, 0.045], grade: [1.16, 1.06, 0.3, 0.016], bloom_threshold_scale: 0.6 };
    let exposure = 0.55f32;
    let nr = world.near_rect;
    let near_rect = [nr[0] as f32, nr[1] as f32, nr[2] as f32, nr[3] as f32];
    let fr = world.far_ortho_rect();
    let far_rect = [fr[0] as f32, fr[1] as f32, fr[2] as f32, fr[3] as f32];
    let params = [world.track.length as f32, world.track.points.len() as f32, 7.0, 1.0];
    let aspect = args.w as f32 / args.h as f32;
    let graphics = overlay::Overlay::new(args.w, args.h);

    let mut render_frame = |t: f64, frame_no: u32, fixed: Option<Camera>| -> Vec<u8> {
        r.set_post(&gpu, 1.0 / args.sub as f32, exposure, frame_no, &look);
        if let Some(tel) = telemetry.as_ref() {
            let p = Telemetry::sample(&tel.player.states, tel.sample_rate, t);
            let lap_t = if t < tel.lap_time { t } else { t - tel.lap_time };
            let best = if t >= tel.lap_time { Some(tel.lap_time) } else { None };
            gpu.write_rgba8(&tex.dash_tex, dash::W as u32, dash::H as u32, &dash::draw(&p, lap_t, best));
        }
        for k in 0..args.sub {
            let ts = t + (k as f64 + 0.5) / args.sub as f64 * args.shutter;
            let jitter = (halton(k + 1, 2) - 0.5, halton(k + 1, 3) - 0.5);
            let (cam, player, rivals): (Camera, Option<BikeState>, Vec<BikeState>) = match (fixed, telemetry.as_ref()) {
                (Some(c), _) => (c, None, Vec::new()),
                (None, None) => (test_camera(&world, 0.0), None, Vec::new()),
                (None, Some(tel)) => {
                    let p = Telemetry::sample(&tel.player.states, tel.sample_rate, ts);
                    let rv = tel.rivals.iter().map(|b| Telemetry::sample(&b.states, tel.sample_rate, ts)).collect();
                    (actors::onboard_camera(&p, ts), Some(p), rv)
                }
            };
            let tel = telemetry.as_ref();
            let mut keys = Vec::new();
            for (i, s) in rivals.iter().enumerate() {
                let rv = &tel.unwrap().rivals[i];
                let d = DVec3::from(s.pos).distance(cam.pos);
                keys.push(if d < 600.0 { Some(actors.riders.ensure(&gpu, &layers, rv.team, rv.number, s.hang_off, s.tuck)) } else { None });
            }
            let forest_frame = actors.forest.frame(&gpu, &cam);
            let cs = camera::cascades(&cam, aspect, sun, [5.0, 28.0, 130.0, 650.0], renderer::SHADOW_RES as f32);
            let fu = renderer::frame_uniform(&cam, args.w, args.h, jitter, sun, &sky, &cs, near_rect, far_rect, params, ts as f32);
            let world_rel = Mat4::from_translation(-cam.pos.as_vec3());
            let mut items: Vec<Item> = statics
                .iter()
                .map(|s| Item {
                    mesh: &s.mesh,
                    range: 0..s.mesh.count,
                    pipe: s.pipe,
                    draw: s.mat.draw(world_rel),
                    casts_shadow: s.pipe != Pipe::Track && s.pipe != Pipe::Kerb && s.mat.kind != 4.0,
                    max_cascade: s.max_cascade,
                    instances: None,
                })
                .collect();
            actors.forest.items(&forest_frame, &mut items);
            for (i, s) in rivals.iter().enumerate() {
                if let Some(k) = keys[i] {
                    let m = actors::relative_state(s, &cam);
                    actors.rival_bikes[i].items(m, true, 2, &mut items);
                    actors.riders.models[&k].items(m, true, 2, &mut items);
                }
            }
            if let Some(p) = player.as_ref() {
                let m = actors::relative_state(p, &cam);
                actors.cockpit.items(m, true, 1, &mut items);
                actors.hands.items(m, true, 1, &mut items);
            }
            let cmats: Vec<Mat4> = cs.iter().map(|c| c.view_proj).collect();
            r.subframe(&gpu, &fu, &cmats, &items, k == 0);
        }
        let mut px = r.finish(&gpu);
        if let (Some(tel), None) = (telemetry.as_ref(), fixed) {
            graphics.draw(&mut px, tel, t);
            graphics.finish_card(&mut px, tel, t);
        }
        px
    };

    if let Some(s) = args.test_s {
        let px = render_frame(0.0, 0, Some(test_camera(&world, s)));
        save_png(&args, &px, "test.png");
        return;
    }
    if !args.still.is_empty() {
        for &t in &args.still {
            let tm = std::time::Instant::now();
            let px = render_frame(t, (t * args.fps) as u32, None);
            eprintln!("t={t:.2}s rendered in {:.2}s", tm.elapsed().as_secs_f32());
            save_png(&args, &px, &format!("still_{:06.2}.png", t));
        }
        return;
    }
    let tel = telemetry.as_ref().expect("video needs assets/telemetry.json");
    let dur = args.duration.unwrap_or(tel.clip_duration - args.start);
    let n = (dur * args.fps).floor() as u32;
    let out_dir = common::out_dir();
    std::fs::create_dir_all(&out_dir).ok();
    let silent = out_dir.join("video_silent.mp4");
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", args.w, args.h)])
        .args(["-r", &args.fps.to_string(), "-i", "-", "-c:v", "libx264", "-preset", "slow", "-crf", &args.crf.to_string()])
        .args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(&silent)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let tm = std::time::Instant::now();
    for f in 0..n {
        let t = args.start + f as f64 / args.fps;
        let px = render_frame(t, f, None);
        pipe.write_all(&px).expect("pipe");
        if f % 120 == 0 {
            let per = tm.elapsed().as_secs_f64() / (f + 1) as f64;
            eprintln!("frame {f}/{n}  {:.2} s/frame  eta {:.1} min", per, per * (n - f) as f64 / 60.0);
        }
    }
    drop(pipe);
    assert!(ff.wait().expect("ffmpeg").success(), "ffmpeg failed");
    let audio = out_dir.join("audio.wav");
    let final_out = if args.out.is_empty() { out_dir.join("mugello_onboard_v2.mp4") } else { args.out.clone().into() };
    if audio.exists() {
        let st = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&silent)
            .args(["-ss", &args.start.to_string(), "-i"])
            .arg(&audio)
            .args(["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-shortest", "-movflags", "+faststart"])
            .arg(&final_out)
            .status()
            .expect("ffmpeg mux");
        assert!(st.success(), "mux failed");
    } else {
        std::fs::rename(&silent, &final_out).expect("rename");
    }
    eprintln!("wrote {} in {:.1} min", final_out.display(), tm.elapsed().as_secs_f64() / 60.0);
}

fn save_png(args: &Args, px: &[u8], default: &str) {
    let dir = if args.out.is_empty() { common::out_dir().join("stills") } else { args.out.clone().into() };
    std::fs::create_dir_all(&dir).ok();
    let path = dir.join(default);
    image::save_buffer(&path, px, args.w, args.h, image::ColorType::Rgba8).expect("png");
    eprintln!("wrote {}", path.display());
}

fn halton(mut i: u32, b: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}
