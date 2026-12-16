use crate::camera::{self, Camera};
use crate::gpu::Gpu;
use crate::scene::{CpuMesh, Vertex};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::num::NonZeroU64;
use std::ops::Range;

pub const SHADOW_RES: u32 = 2048;
pub const DRAW_STRIDE: u64 = 256;
pub const MAX_DRAWS: u64 = 4096;
pub const BLOOM_MIPS: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameU {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub cascades: [[[f32; 4]; 4]; 4],
    pub cam_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun_color: [f32; 4],
    pub sh: [[f32; 4]; 9],
    pub near_rect: [f32; 4],
    pub far_rect: [f32; 4],
    pub splits: [f32; 4],
    pub params: [f32; 4],
    pub cam_fwd: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct DrawU {
    pub model: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    pub pbr: [f32; 4],
    pub emissive: [f32; 4],
    pub uvp: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PostU {
    pub params: [f32; 4],
    pub lens: [f32; 4],
    pub grade: [f32; 4],
    pub size: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pipe {
    Terrain,
    Track,
    Kerb,
    Mesh,
    MeshTwoSided,
    Glass,
}

pub struct GpuMesh {
    pub vb: wgpu::Buffer,
    pub ib: wgpu::Buffer,
    pub count: u32,
}

impl GpuMesh {
    pub fn new(gpu: &Gpu, m: &CpuMesh, label: &str) -> GpuMesh {
        GpuMesh {
            vb: gpu.buffer(label, &m.vertices, wgpu::BufferUsages::VERTEX),
            ib: gpu.buffer(label, &m.indices, wgpu::BufferUsages::INDEX),
            count: m.indices.len() as u32,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Mat {
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub clearcoat: f32,
    pub kind: f32,
    pub emissive: [f32; 3],
    pub layer: i32,
    pub uv_scale: [f32; 2],
    pub glass_opacity: f32,
    pub screen_gain: f32,
}

impl Mat {
    pub fn plain(rgb: [f32; 3], rough: f32) -> Mat {
        Mat {
            base_color: [rgb[0], rgb[1], rgb[2], 1.0],
            metallic: 0.0,
            roughness: rough,
            clearcoat: 0.0,
            kind: 0.0,
            emissive: [0.0; 3],
            layer: -1,
            uv_scale: [1.0, 1.0],
            glass_opacity: 0.0,
            screen_gain: 0.0,
        }
    }

    pub fn draw(&self, model: Mat4) -> DrawU {
        DrawU {
            model: model.to_cols_array_2d(),
            base_color: self.base_color,
            pbr: [self.metallic, self.roughness, self.clearcoat, self.kind],
            emissive: [self.emissive[0], self.emissive[1], self.emissive[2], self.layer as f32],
            uvp: [self.uv_scale[0], self.uv_scale[1], self.glass_opacity, self.screen_gain],
        }
    }
}

pub struct Item<'a> {
    pub mesh: &'a GpuMesh,
    pub range: Range<u32>,
    pub pipe: Pipe,
    pub draw: DrawU,
    pub casts_shadow: bool,
    pub max_cascade: u32,
    pub instances: Option<(&'a wgpu::Buffer, u32)>,
}

pub struct SceneTextures {
    pub ortho_near: wgpu::Texture,
    pub ortho_far: wgpu::Texture,
    pub mat_albedo: wgpu::Texture,
    pub mat_normal: wgpu::Texture,
    pub surf_mask: wgpu::Texture,
    pub line_tex: wgpu::Texture,
    pub dash_tex: wgpu::Texture,
}

pub struct Renderer {
    pub w: u32,
    pub h: u32,
    frame_bufs: Vec<wgpu::Buffer>,
    frame_bgs: Vec<wgpu::BindGroup>,
    scene_bg: wgpu::BindGroup,
    draw_buf: wgpu::Buffer,
    draw_bg: wgpu::BindGroup,
    pipes: Vec<(Pipe, wgpu::RenderPipeline)>,
    tree_pipe: wgpu::RenderPipeline,
    shadow_pipe: wgpu::RenderPipeline,
    shadow_tree_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    accum_pipe: wgpu::RenderPipeline,
    down_pipe: wgpu::RenderPipeline,
    final_pipe: wgpu::RenderPipeline,
    hdr_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    accum_view: wgpu::TextureView,
    bloom_views: Vec<wgpu::TextureView>,
    shadow_layer_views: Vec<wgpu::TextureView>,
    accum_bg: wgpu::BindGroup,
    down_bgs: Vec<wgpu::BindGroup>,
    final_bg: wgpu::BindGroup,
    post_bufs: Vec<wgpu::Buffer>,
    pub out_tex: wgpu::Texture,
    out_view: wgpu::TextureView,
    pub staging: wgpu::Buffer,
}

fn tex_entry(binding: u32, dim: wgpu::TextureViewDimension, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn samp_entry(binding: u32, ty: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(ty), count: None }
}

fn ubo_entry(binding: u32, dynamic: bool, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

const VERTEX_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
const INSTANCE_ATTRS: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4];

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTEX_ATTRS }
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout { array_stride: 80, step_mode: wgpu::VertexStepMode::Instance, attributes: &INSTANCE_ATTRS }
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Renderer {
    pub fn new(gpu: &Gpu, w: u32, h: u32, sky: &crate::sky::Sky, tex: &SceneTextures) -> Renderer {
        let d = &gpu.device;
        let frag = wgpu::ShaderStages::FRAGMENT;
        let frame_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                ubo_entry(0, false, std::mem::size_of::<FrameU>() as u64),
                tex_entry(1, wgpu::TextureViewDimension::D2, frag),
                samp_entry(2, wgpu::SamplerBindingType::Filtering),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                samp_entry(4, wgpu::SamplerBindingType::Comparison),
                samp_entry(5, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let scene_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2, frag),
                tex_entry(1, wgpu::TextureViewDimension::D2, frag),
                tex_entry(2, wgpu::TextureViewDimension::D2Array, frag),
                tex_entry(3, wgpu::TextureViewDimension::D2Array, frag),
                tex_entry(4, wgpu::TextureViewDimension::D2, frag),
                tex_entry(5, wgpu::TextureViewDimension::D2, frag),
                tex_entry(6, wgpu::TextureViewDimension::D2, frag),
            ],
        });
        let draw_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("draw"),
            entries: &[ubo_entry(0, true, std::mem::size_of::<DrawU>() as u64)],
        });

        let sky_tex = gpu.texture_mips(
            "sky",
            wgpu::TextureFormat::Rgba32Float,
            1,
            &sky.levels.iter().map(|(w, h, d)| (*w, *h, bytemuck::cast_slice(d).to_vec())).collect::<Vec<_>>(),
            16,
        );
        let shadow = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d { width: SHADOW_RES, height: SHADOW_RES, depth_or_array_layers: 4 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let dummy_shadow = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-dummy"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 4 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let array_view = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let shadow_view = array_view(&shadow);
        let dummy_view = array_view(&dummy_shadow);
        let shadow_layer_views: Vec<_> = (0..4)
            .map(|i| {
                shadow.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let repeat = gpu.sampler(wgpu::AddressMode::Repeat, 16);
        let clamp = gpu.sampler(wgpu::AddressMode::ClampToEdge, 16);
        let cmp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cmp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 1.0,
            compare: Some(wgpu::CompareFunction::LessEqual),
            anisotropy_clamp: 1,
            border_color: None,
        });
        let sky_view = view(&sky_tex);
        let frame_bufs: Vec<_> = (0..5).map(|_| gpu.uniform("frame", std::mem::size_of::<FrameU>() as u64)).collect();
        let frame_bgs: Vec<_> = frame_bufs
            .iter()
            .enumerate()
            .map(|(i, b)| {
                d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frame"),
                    layout: &frame_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&sky_view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&repeat) },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(if i == 0 { &shadow_view } else { &dummy_view }),
                        },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&cmp) },
                        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&clamp) },
                    ],
                })
            })
            .collect();
        let arr = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let scene_views = [
            view(&tex.ortho_near),
            view(&tex.ortho_far),
            arr(&tex.mat_albedo),
            arr(&tex.mat_normal),
            view(&tex.surf_mask),
            view(&tex.line_tex),
            view(&tex.dash_tex),
        ];
        let scene_bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &scene_bgl,
            entries: &scene_views
                .iter()
                .enumerate()
                .map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(v) })
                .collect::<Vec<_>>(),
        });
        let draw_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draws"),
            size: DRAW_STRIDE * MAX_DRAWS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let draw_bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("draw"),
            layout: &draw_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &draw_buf,
                    offset: 0,
                    size: NonZeroU64::new(std::mem::size_of::<DrawU>() as u64),
                }),
            }],
        });

        let world = gpu.shader("world", include_str!("shaders/world.wgsl"));
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&scene_bgl), Some(&draw_bgl)],
            immediate_size: 0,
        });
        let hdr_fmt = wgpu::TextureFormat::Rgba16Float;
        let depth_state = |write: bool| wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let make = |vs: &str, fs: &str, cull: Option<wgpu::Face>, blend: wgpu::BlendState, write: bool, instanced: bool| {
            let buffers_v = [Some(vertex_layout())];
            let buffers_i = [Some(vertex_layout()), Some(instance_layout())];
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &world,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if instanced { &buffers_i } else { &buffers_v },
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(depth_state(write)),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &world,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: hdr_fmt, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let rep = wgpu::BlendState::REPLACE;
        let pipes = vec![
            (Pipe::Terrain, make("vs_mesh", "fs_terrain", Some(wgpu::Face::Back), rep, true, false)),
            (Pipe::Track, make("vs_mesh", "fs_track", Some(wgpu::Face::Back), rep, true, false)),
            (Pipe::Kerb, make("vs_mesh", "fs_kerb", None, rep, true, false)),
            (Pipe::Mesh, make("vs_mesh", "fs_mesh", Some(wgpu::Face::Back), rep, true, false)),
            (Pipe::MeshTwoSided, make("vs_mesh", "fs_mesh", None, rep, true, false)),
            (Pipe::Glass, make("vs_mesh", "fs_glass", None, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, false, false)),
        ];
        let tree_pipe = make("vs_tree", "fs_mesh", None, rep, true, true);
        let shadow_make = |vs: &str, fs: Option<&str>, instanced: bool| {
            let buffers_v = [Some(vertex_layout())];
            let buffers_i = [Some(vertex_layout()), Some(instance_layout())];
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &world,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if instanced { &buffers_i } else { &buffers_v },
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, unclipped_depth: false, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 },
                }),
                multisample: Default::default(),
                fragment: fs.map(|f| wgpu::FragmentState {
                    module: &world,
                    entry_point: Some(f),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadow_pipe = shadow_make("vs_shadow", None, false);
        let shadow_tree_pipe = shadow_make("vs_tree_shadow", Some("fs_shadow_cutout"), true);
        let sky_pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &world, entry_point: Some("vs_fullscreen"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &world,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: hdr_fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let post = gpu.shader("post", include_str!("shaders/post.wgsl"));
        let post_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                ubo_entry(0, false, std::mem::size_of::<PostU>() as u64),
                tex_entry(1, wgpu::TextureViewDimension::D2, frag),
                samp_entry(2, wgpu::SamplerBindingType::Filtering),
                tex_entry(3, wgpu::TextureViewDimension::D2, frag),
            ],
        });
        let post_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });
        let post_pipe = |fs: &str, fmt: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&post_layout),
                vertex: wgpu::VertexState { module: &post, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &post,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: fmt, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let accum_pipe = post_pipe("fs_accum", hdr_fmt, Some(additive));
        let down_pipe = post_pipe("fs_down", hdr_fmt, None);
        let final_pipe = post_pipe("fs_final", wgpu::TextureFormat::Rgba8Unorm, None);

        let hdr = gpu.target("hdr", w, h, hdr_fmt, wgpu::TextureUsages::empty());
        let depth = gpu.target("depth", w, h, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty());
        let accum = gpu.target("accum", w, h, hdr_fmt, wgpu::TextureUsages::empty());
        let bloom = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("bloom"),
            size: wgpu::Extent3d { width: w / 2, height: h / 2, depth_or_array_layers: 1 },
            mip_level_count: BLOOM_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: hdr_fmt,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bloom_views: Vec<_> = (0..BLOOM_MIPS)
            .map(|m| bloom.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() }))
            .collect();
        let bloom_full = view(&bloom);
        let out_tex = gpu.target("out", w, h, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::COPY_SRC);
        let out_view = view(&out_tex);
        let staging = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("staging"),
            size: (w * h * 4) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hdr_view = view(&hdr);
        let depth_view = view(&depth);
        let accum_view = view(&accum);
        let post_bufs: Vec<_> = (0..4).map(|_| gpu.uniform("post", std::mem::size_of::<PostU>() as u64)).collect();
        let pbg = |buf: &wgpu::Buffer, src: &wgpu::TextureView, bl: &wgpu::TextureView| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &post_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&clamp) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(bl) },
                ],
            })
        };
        let accum_bg = pbg(&post_bufs[0], &hdr_view, &bloom_views[BLOOM_MIPS as usize - 1]);
        let mut down_bgs = vec![pbg(&post_bufs[1], &accum_view, &bloom_views[BLOOM_MIPS as usize - 1])];
        for m in 1..BLOOM_MIPS as usize {
            down_bgs.push(pbg(&post_bufs[2], &bloom_views[m - 1], &hdr_view));
        }
        let final_bg = pbg(&post_bufs[3], &accum_view, &bloom_full);

        Renderer {
            w,
            h,
            frame_bufs,
            frame_bgs,
            scene_bg,
            draw_buf,
            draw_bg,
            pipes,
            tree_pipe,
            shadow_pipe,
            shadow_tree_pipe,
            sky_pipe,
            accum_pipe,
            down_pipe,
            final_pipe,
            hdr_view,
            depth_view,
            accum_view,
            bloom_views,
            shadow_layer_views,
            accum_bg,
            down_bgs,
            final_bg,
            post_bufs,
            out_tex,
            out_view,
            staging,
        }
    }

    fn pipe(&self, p: Pipe) -> &wgpu::RenderPipeline {
        &self.pipes.iter().find(|(k, _)| *k == p).unwrap().1
    }

    pub fn set_post(&self, gpu: &Gpu, sub_weight: f32, exposure: f32, frame_no: u32, look: &Look) {
        let size = [self.w as f32, self.h as f32, 0.0, 0.0];
        let mk = |params: [f32; 4]| PostU { params, lens: look.lens, grade: look.grade, size };
        gpu.queue.write_buffer(&self.post_bufs[0], 0, bytemuck::bytes_of(&mk([sub_weight, 0.0, exposure, 0.0])));
        gpu.queue.write_buffer(&self.post_bufs[1], 0, bytemuck::bytes_of(&mk([1.0, 1.0, exposure * look.bloom_threshold_scale, 0.0])));
        gpu.queue.write_buffer(&self.post_bufs[2], 0, bytemuck::bytes_of(&mk([1.0, 0.0, 1.0, 0.0])));
        gpu.queue.write_buffer(&self.post_bufs[3], 0, bytemuck::bytes_of(&mk([1.0, 0.0, exposure, frame_no as f32 * 1.618])));
    }

    /// Render one sub-frame and add it into the accumulation buffer.
    pub fn subframe(&self, gpu: &Gpu, frame: &FrameU, cascades: &[Mat4], items: &[Item], first: bool) {
        assert!(items.len() as u64 <= MAX_DRAWS);
        let mut bytes = vec![0u8; (items.len() as u64 * DRAW_STRIDE) as usize];
        for (i, it) in items.iter().enumerate() {
            let o = i * DRAW_STRIDE as usize;
            bytes[o..o + std::mem::size_of::<DrawU>()].copy_from_slice(bytemuck::bytes_of(&it.draw));
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.draw_buf, 0, &bytes);
        }
        gpu.queue.write_buffer(&self.frame_bufs[0], 0, bytemuck::bytes_of(frame));
        for (c, vp) in cascades.iter().enumerate() {
            let mut f = *frame;
            f.view_proj = vp.to_cols_array_2d();
            gpu.queue.write_buffer(&self.frame_bufs[c + 1], 0, bytemuck::bytes_of(&f));
        }
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for c in 0..4u32 {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layer_views[c as usize],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_bgs[c as usize + 1], &[]);
            pass.set_bind_group(1, &self.scene_bg, &[]);
            for (i, it) in items.iter().enumerate() {
                if !it.casts_shadow || c > it.max_cascade {
                    continue;
                }
                pass.set_bind_group(2, &self.draw_bg, &[(i as u64 * DRAW_STRIDE) as u32]);
                match it.instances {
                    Some((ib, n)) => {
                        pass.set_pipeline(&self.shadow_tree_pipe);
                        pass.set_vertex_buffer(0, it.mesh.vb.slice(..));
                        pass.set_vertex_buffer(1, ib.slice(..));
                        pass.set_index_buffer(it.mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(it.range.clone(), 0, 0..n);
                    }
                    None => {
                        pass.set_pipeline(&self.shadow_pipe);
                        pass.set_vertex_buffer(0, it.mesh.vb.slice(..));
                        pass.set_index_buffer(it.mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(it.range.clone(), 0, 0..1);
                    }
                }
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_bgs[0], &[]);
            pass.set_bind_group(1, &self.scene_bg, &[]);
            pass.set_bind_group(2, &self.draw_bg, &[0]);
            pass.set_pipeline(&self.sky_pipe);
            pass.draw(0..3, 0..1);
            for glass_pass in [false, true] {
                for (i, it) in items.iter().enumerate() {
                    if (it.pipe == Pipe::Glass) != glass_pass {
                        continue;
                    }
                    pass.set_bind_group(2, &self.draw_bg, &[(i as u64 * DRAW_STRIDE) as u32]);
                    pass.set_vertex_buffer(0, it.mesh.vb.slice(..));
                    pass.set_index_buffer(it.mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
                    match it.instances {
                        Some((ib, n)) => {
                            pass.set_pipeline(&self.tree_pipe);
                            pass.set_vertex_buffer(1, ib.slice(..));
                            pass.draw_indexed(it.range.clone(), 0, 0..n);
                        }
                        None => {
                            pass.set_pipeline(self.pipe(it.pipe));
                            pass.draw_indexed(it.range.clone(), 0, 0..1);
                        }
                    }
                }
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("accum"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.accum_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if first { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.accum_pipe);
            pass.set_bind_group(0, &self.accum_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }

    /// Bloom + lens + tone mapping of the accumulated frame, then CPU readback (RGBA8).
    pub fn finish(&self, gpu: &Gpu) -> Vec<u8> {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for m in 0..BLOOM_MIPS as usize {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.bloom_views[m],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.down_pipe);
            pass.set_bind_group(0, &self.down_bgs[m], &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("final"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.out_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.final_pipe);
            pass.set_bind_group(0, &self.final_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
        gpu.read_rgba8(&self.out_tex, self.w, self.h, &self.staging)
    }
}

pub struct Look {
    pub lens: [f32; 4],
    pub grade: [f32; 4],
    pub bloom_threshold_scale: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn frame_uniform(
    cam: &Camera,
    w: u32,
    h: u32,
    jitter: (f32, f32),
    sun: Vec3,
    sky: &crate::sky::Sky,
    cascades: &[camera::Cascade],
    near_rect: [f32; 4],
    far_rect: [f32; 4],
    params: [f32; 4],
    time: f32,
) -> FrameU {
    let aspect = w as f32 / h as f32;
    let vp = cam.proj(aspect, jitter, w as f32, h as f32) * cam.view_rot();
    let mut cs = [[[0.0f32; 4]; 4]; 4];
    let mut splits = [0.0f32; 4];
    for (i, c) in cascades.iter().enumerate() {
        cs[i] = c.view_proj.to_cols_array_2d();
        splits[i] = c.far;
    }
    let mut sh = [[0.0f32; 4]; 9];
    for i in 0..9 {
        sh[i] = sky.sh[i].extend(0.0).into();
    }
    FrameU {
        view_proj: vp.to_cols_array_2d(),
        inv_view_proj: vp.inverse().to_cols_array_2d(),
        cascades: cs,
        cam_pos: [cam.pos.x as f32, cam.pos.y as f32, cam.pos.z as f32, time],
        sun_dir: sun.extend(0.0).into(),
        sun_color: sky.sun_color.extend(0.0).into(),
        sh,
        near_rect,
        far_rect,
        splits,
        params,
        cam_fwd: cam.forward().extend(0.0).into(),
    }
}

pub fn vertex_size_check() {
    assert_eq!(std::mem::size_of::<Vertex>(), 32);
    assert_eq!(std::mem::size_of::<FrameU>(), 656);
}
