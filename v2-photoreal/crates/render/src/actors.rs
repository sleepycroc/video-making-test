use crate::camera::{bike_matrix, relative, Camera};
use crate::gpu::Gpu;
use crate::renderer::{GpuMesh, Item, Mat, Pipe};
use crate::scene::{CpuMesh, Vertex};
use crate::textures::Layers;
use common::{BikeState, MaterialKind, Mesh, Team, TreeInstance};
use glam::{DMat3, DMat4, DVec3, Mat4, Vec3};
use std::collections::HashMap;
use std::ops::Range;

pub struct ModelPart {
    pub range: Range<u32>,
    pub pipe: Pipe,
    pub mat: Mat,
    pub cutout: bool,
}

pub struct Model {
    pub mesh: GpuMesh,
    pub parts: Vec<ModelPart>,
}

pub fn material(m: &common::Material, layers: &Layers) -> (Pipe, Mat, bool) {
    let mut mat = Mat::plain([m.base_color[0], m.base_color[1], m.base_color[2]], m.roughness);
    mat.base_color[3] = m.base_color[3];
    mat.metallic = m.metallic;
    mat.clearcoat = m.clearcoat;
    mat.emissive = m.emissive;
    mat.layer = m.texture.as_ref().map(|t| layers.get(&t.name)).unwrap_or(-1);
    match &m.kind {
        MaterialKind::Opaque => (Pipe::MeshTwoSided, mat, false),
        MaterialKind::Cutout => {
            mat.kind = 1.0;
            (Pipe::MeshTwoSided, mat, true)
        }
        MaterialKind::Glass { tint, opacity } => {
            mat.base_color = [tint[0], tint[1], tint[2], 1.0];
            mat.glass_opacity = *opacity;
            mat.kind = 2.0;
            (Pipe::Glass, mat, false)
        }
        MaterialKind::DashScreen => {
            mat.kind = 3.0;
            mat.screen_gain = 1.6;
            (Pipe::MeshTwoSided, mat, false)
        }
    }
}

impl Model {
    pub fn new(gpu: &Gpu, mesh: &Mesh, layers: &Layers, label: &str) -> Model {
        let cpu = CpuMesh {
            vertices: (0..mesh.positions.len())
                .map(|i| Vertex { pos: mesh.positions[i], normal: mesh.normals[i], uv: mesh.uvs[i] })
                .collect(),
            indices: mesh.indices.clone(),
        };
        let parts = mesh
            .submeshes
            .iter()
            .map(|s| {
                let (pipe, mat, cutout) = material(&s.material, layers);
                ModelPart { range: s.first_index..s.first_index + s.index_count, pipe, mat, cutout }
            })
            .collect();
        Model { mesh: GpuMesh::new(gpu, &cpu, label), parts }
    }

    pub fn items<'a>(&'a self, model_rel: Mat4, shadow: bool, max_cascade: u32, out: &mut Vec<Item<'a>>) {
        for p in &self.parts {
            out.push(Item {
                mesh: &self.mesh,
                range: p.range.clone(),
                pipe: p.pipe,
                draw: p.mat.draw(model_rel),
                casts_shadow: shadow && p.pipe != Pipe::Glass,
                max_cascade,
                instances: None,
            });
        }
    }
}

pub fn state_matrix(s: &BikeState) -> DMat4 {
    bike_matrix(s.pos, s.heading, s.road_pitch + s.pitch, s.lean)
}

/// Onboard camera rigidly mounted on the bike, plus mount vibration.
pub fn onboard_camera(s: &BikeState, t: f64) -> Camera {
    let m = state_matrix(s);
    let pd = (models::CAMERA_PITCH_DOWN_DEG as f64).to_radians();
    let load = (s.rpm / 18000.0).clamp(0.0, 1.0) * (0.4 + 0.6 * (s.speed / 90.0).min(1.0));
    let vib = |f: f64, ph: f64| (t * f * std::f64::consts::TAU + ph).sin();
    let jr = 0.0011 * load * (vib(23.0, 0.3) + 0.7 * vib(41.0, 1.1) + 0.4 * vib(67.0, 2.0));
    let jp = 0.0013 * load * (vib(29.0, 0.7) + 0.6 * vib(53.0, 0.2) + 0.5 * vib(11.0, 1.7));
    let local = DMat4::from_translation(DVec3::from(models::CAMERA_MOUNT.map(|v| v as f64)))
        * DMat4::from_rotation_y(pd + jp)
        * DMat4::from_rotation_x(jr);
    let w = m * local;
    let f = w.transform_vector3(DVec3::X).normalize();
    let l = w.transform_vector3(DVec3::Y).normalize();
    let u = w.transform_vector3(DVec3::Z).normalize();
    Camera { pos: w.transform_point3(DVec3::ZERO), basis: DMat3::from_cols(f, l, u), hfov_deg: models::CAMERA_HFOV_DEG }
}

pub struct RiderCache {
    pub models: HashMap<(u8, u32, i32, i32), Model>,
}

impl RiderCache {
    pub fn key(team: Team, number: u32, hang: f64, tuck: f64) -> (u8, u32, i32, i32) {
        (team as u8, number, (hang * 8.0).round() as i32, (tuck * 4.0).round() as i32)
    }

    pub fn ensure(&mut self, gpu: &Gpu, layers: &Layers, team: Team, number: u32, hang: f64, tuck: f64) -> (u8, u32, i32, i32) {
        let k = Self::key(team, number, hang, tuck);
        self.models.entry(k).or_insert_with(|| {
            let m = models::rider(team, number, k.2 as f32 / 8.0, k.3 as f32 / 4.0);
            Model::new(gpu, &m, layers, "rider")
        });
        k
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TreeInst {
    pub cols: [[f32; 4]; 4],
    pub extra: [f32; 4],
}

pub struct Forest {
    pub kinds: Vec<Model>,
    pub trees: Vec<TreeInstance>,
}

pub struct ForestFrame {
    pub near: Vec<(usize, wgpu::Buffer, u32)>,
    pub far: Vec<(usize, wgpu::Buffer, u32)>,
}

impl Forest {
    pub fn new(gpu: &Gpu, layers: &Layers, trees: &[TreeInstance]) -> Forest {
        let kinds = (0..3u8).map(|k| Model::new(gpu, &models::tree(k, 11 + k as u32), layers, "tree")).collect();
        Forest { kinds, trees: trees.to_vec() }
    }

    pub fn frame(&self, gpu: &Gpu, cam: &Camera) -> ForestFrame {
        let f = cam.forward().as_dvec3();
        let cos_lim = ((cam.hfov_deg as f64 * 0.5 + 18.0).to_radians()).cos();
        let mut near: Vec<Vec<TreeInst>> = vec![Vec::new(); 3];
        let mut far: Vec<Vec<TreeInst>> = vec![Vec::new(); 3];
        for t in &self.trees {
            let d = DVec3::from(t.pos) - cam.pos;
            let dist = d.length();
            if dist > 3000.0 || dist < 0.5 {
                continue;
            }
            let reach = t.height.max(t.crown_radius * 2.0) * 1.2;
            if d.dot(f) < -reach && dist > reach {
                continue;
            }
            if dist > reach * 3.0 && d.normalize().dot(f) < cos_lim {
                continue;
            }
            let ang = (t.seed % 628) as f32 / 100.0;
            let base_crown = match t.kind {
                1 => 0.09,
                2 => 0.4,
                _ => 0.3,
            };
            let sxy = ((t.crown_radius / t.height) as f32 / base_crown).clamp(0.6, 1.8) * t.height as f32;
            let m = Mat4::from_translation(d.as_vec3())
                * Mat4::from_rotation_z(ang)
                * Mat4::from_scale(Vec3::new(sxy, sxy, t.height as f32));
            let inst = TreeInst { cols: m.to_cols_array_2d(), extra: [t.seed as f32, 0.0, 0.0, 0.0] };
            let k = (t.kind as usize).min(2);
            if dist < 350.0 {
                near[k].push(inst);
            } else {
                far[k].push(inst);
            }
        }
        let up = |v: &Vec<TreeInst>| gpu.buffer("trees", if v.is_empty() { &[TreeInst { cols: [[0.0; 4]; 4], extra: [0.0; 4] }][..] } else { &v[..] }, wgpu::BufferUsages::VERTEX);
        ForestFrame {
            near: near.iter().enumerate().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k, up(v), v.len() as u32)).collect(),
            far: far.iter().enumerate().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k, up(v), v.len() as u32)).collect(),
        }
    }

    pub fn items<'a>(&'a self, ff: &'a ForestFrame, out: &mut Vec<Item<'a>>) {
        for (set, near) in [(&ff.near, true), (&ff.far, false)] {
            for (k, buf, n) in set.iter() {
                let model = &self.kinds[*k];
                for p in &model.parts {
                    if !near && p.cutout {
                        continue;
                    }
                    out.push(Item {
                        mesh: &model.mesh,
                        range: p.range.clone(),
                        pipe: p.pipe,
                        draw: p.mat.draw(Mat4::IDENTITY),
                        casts_shadow: near,
                        max_cascade: 2,
                        instances: Some((buf, *n)),
                    });
                }
            }
        }
    }
}

pub fn relative_state(s: &BikeState, cam: &Camera) -> Mat4 {
    relative(state_matrix(s), cam.pos)
}
