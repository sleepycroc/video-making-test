use wgpu::util::DeviceExt;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn new() -> Gpu {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::METAL;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .expect("no Metal adapter");
        eprintln!("gpu: {:?}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("device"),
            required_features: wgpu::Features::FLOAT32_FILTERABLE,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .expect("device");
        Gpu { device, queue }
    }

    pub fn buffer<T: bytemuck::Pod>(&self, label: &str, data: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(data),
            usage,
        })
    }

    pub fn uniform(&self, label: &str, size: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Upload an image with a full CPU-built mip chain. `levels[i]` is
    /// (width, height, bytes) for mip i; every level has `layers` layers packed back to back.
    pub fn texture_mips(
        &self,
        label: &str,
        format: wgpu::TextureFormat,
        layers: u32,
        levels: &[(u32, u32, Vec<u8>)],
        bytes_per_texel: u32,
    ) -> wgpu::Texture {
        let (w, h, _) = levels[0];
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (mip, (lw, lh, data)) in levels.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: mip as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(lw * bytes_per_texel),
                    rows_per_image: Some(*lh),
                },
                wgpu::Extent3d { width: *lw, height: *lh, depth_or_array_layers: layers },
            );
        }
        tex
    }

    pub fn write_rgba8(&self, tex: &wgpu::Texture, w: u32, h: u32, data: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    pub fn target(&self, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, extra: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | extra,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    pub fn sampler(&self, address: wgpu::AddressMode, aniso: u16) -> wgpu::Sampler {
        self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: aniso,
            border_color: None,
        })
    }

    pub fn shader(&self, label: &str, src: &str) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        })
    }

    /// Blocking readback of an RGBA8 texture whose row size is a multiple of 256 bytes.
    pub fn read_rgba8(&self, tex: &wgpu::Texture, w: u32, h: u32, staging: &wgpu::Buffer) -> Vec<u8> {
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: staging,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        staging.map_async(wgpu::MapMode::Read, .., |r| r.expect("map"));
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("poll");
        let out = staging.get_mapped_range(..).expect("mapped range").to_vec();
        staging.unmap();
        out
    }
}

/// Box-filtered mip chain for RGBA8 data (sRGB-aware when `srgb`).
pub fn mip_chain_rgba8(w: u32, h: u32, layers: u32, data: Vec<u8>, srgb: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let to_lin = |v: u8| -> f32 {
        let c = v as f32 / 255.0;
        if srgb {
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        } else {
            c
        }
    };
    let to_u8 = |c: f32| -> u8 {
        let c = c.clamp(0.0, 1.0);
        let s = if srgb { if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } } else { c };
        (s * 255.0 + 0.5) as u8
    };
    let lut: Vec<f32> = (0..256).map(|i| to_lin(i as u8)).collect();
    let mut levels = vec![(w, h, data)];
    loop {
        let (pw, ph, prev) = levels.last().unwrap();
        if *pw == 1 && *ph == 1 {
            break;
        }
        let (nw, nh) = ((*pw / 2).max(1), (*ph / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4 * layers) as usize];
        for l in 0..layers as usize {
            let src = &prev[l * (*pw * *ph * 4) as usize..(l + 1) * (*pw * *ph * 4) as usize];
            let dst = &mut next[l * (nw * nh * 4) as usize..(l + 1) * (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let mut acc = 0.0;
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let sx = (x * 2 + dx).min(pw - 1);
                            let sy = (y * 2 + dy).min(ph - 1);
                            let v = src[((sy * pw + sx) * 4 + c) as usize];
                            acc += if c == 3 { v as f32 / 255.0 } else { lut[v as usize] };
                        }
                        acc *= 0.25;
                        dst[((y * nw + x) * 4 + c) as usize] = if c == 3 { (acc * 255.0 + 0.5) as u8 } else { to_u8(acc) };
                    }
                }
            }
        }
        levels.push((nw, nh, next));
    }
    levels
}
