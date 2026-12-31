use super::{BLEED_MARGIN, CoverPose};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};
use wgpu::util::DeviceExt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverArt {
    Local(PathBuf),
    Generic(&'static super::GenericArt, Option<Arc<super::CoverLabel>>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum CoverPlatform {
    #[default]
    None,
    Windows,
    Linux,
}

impl CoverPlatform {
    pub fn from_kind(kind: Option<&str>) -> Self {
        match kind {
            Some("proton") => Self::Windows,
            Some("native") => Self::Linux,
            _ => Self::None,
        }
    }
}

/// How the border, the glow and the controls of the cover are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum CoverFinish {
    #[default]
    Standard,
    NeonWave,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverAppearance {
    /// Radii relative to the card width: top left, top right, bottom right and bottom left.
    pub corner_fractions: [f32; 4],
    pub finish: CoverFinish,
    pub card_width: f32,
    pub accent: [f32; 3],
    pub ui_scale: f32,
    pub platform: CoverPlatform,
    pub overlay: CoverOverlay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoverOverlay(u32);

impl CoverOverlay {
    /// From the bottom and from the right of the cover to the middle of the key of `with_mods`.
    pub const MODS: [f32; 2] = [27., 75.];

    pub fn library(
        launcher: &str,
        favorite_visible: bool,
        favorite: bool,
        play_visible: bool,
        running: bool,
        stopping: bool,
    ) -> Self {
        let launcher = match launcher {
            "Steam" => 1,
            "PeliGames" => 2,
            "Heroic" => 3,
            "Lutris" => 4,
            "Faugus" => 5,
            "Bottles" => 6,
            "Epic Games" => 7,
            "Manual" => 8,
            "Custom" => 9,
            // The rows between them hold the icons of the controls.
            "Battle.net" => 16,
            _ => 0,
        };
        Self(launcher
            | (u32::from(favorite_visible) << 8)
            | (u32::from(favorite) << 9)
            | (u32::from(play_visible) << 10)
            | (u32::from(running) << 11)
            | (u32::from(stopping) << 12))
    }

    /// The key that plays with mods, over the one that plays.
    pub fn with_mods(self, enabled: bool, pointed: bool) -> Self {
        Self(self.0 | 1 << 13 | (u32::from(enabled) << 14) | (u32::from(pointed) << 15))
    }

    /// Leaves the launcher label to the interface, for finishes the atlas does not have.
    pub fn without_launcher(self) -> Self {
        Self(self.0 & !255)
    }

    pub fn has_launcher(self) -> bool {
        self.0 & 255 != 0
    }
}
impl Default for CoverAppearance {
    fn default() -> Self {
        Self {
            corner_fractions: [16. / 150.; 4],
            finish: CoverFinish::Standard,
            card_width: 150.,
            accent: [0.086, 0.608, 1.0],
            ui_scale: 1.,
            platform: CoverPlatform::None,
            overlay: CoverOverlay::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    viewport: [f32; 2],
    tilt: [f32; 2],
    corner_radii: [f32; 4],
    scale: f32,
    hover: f32,
    perspective_z: f32,
    border_texels: f32,
    accent: [f32; 3],
    card_width: f32,
    ui_scale: f32,
    platform_id: u32,
    overlay: u32,
    finish: u32,
}
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// The current GPUI public image API requires CPU bytes. This adapter is a
/// bounded experimental readback, not zero-copy composition or a final engine.
pub struct CoverRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    badge_view: wgpu::TextureView,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback: wgpu::Buffer,
    textures: Vec<(CoverArt, wgpu::TextureView)>,
    width: u32,
    height: u32,
    stride: u32,
}
impl CoverRenderer {
    pub fn new() -> Result<Self, String> {
        pollster::block_on(Self::create())
    }
    async fn create() -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                ..Default::default()
            })
            .await
            .ok_or("No GPU adapter for cover rendering")?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("PeliGames cover scene"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cover perspective"),
            source: wgpu::ShaderSource::Wgsl(include_str!("cover.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let mut badge_rgba = image::load_from_memory_with_format(
            include_bytes!("cover_badges.png"),
            image::ImageFormat::Png,
        )
        .expect("embedded cover badge atlas")
        .to_rgba8();
        for pixel in badge_rgba.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel.0[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
        let badge_size = wgpu::Extent3d {
            width: badge_rgba.width(),
            height: badge_rgba.height(),
            depth_or_array_layers: 1,
        };
        let badge_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cover badge atlas"),
            size: badge_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &badge_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &badge_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(badge_size.width * 4),
                rows_per_image: Some(badge_size.height),
            },
            badge_size,
        );
        let badge_view = badge_tex.create_view(&Default::default());

        let width = 384;
        let height = 576;
        let stride = width * 4;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&Default::default());
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (stride * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&Params {
                viewport: [width as f32, height as f32],
                tilt: [0., 0.],
                corner_radii: [0.; 4],
                scale: 1.,
                hover: 0.,
                perspective_z: 900.,
                accent: [0.086, 0.608, 1.0],
                border_texels: 1.5,
                card_width: 150.,
                ui_scale: 1.,
                platform_id: 0,
                overlay: 0,
                finish: 0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            layout,
            uniform,
            sampler,
            badge_view,
            target,
            target_view,
            readback,
            textures: Vec::with_capacity(48),
            width,
            height,
            stride,
        })
    }
    fn ensure_texture_view(&mut self, source: &CoverArt) -> Result<wgpu::TextureView, String> {
        if let Some(pos) = self.textures.iter().position(|(loaded, _)| loaded == source) {
            let entry = self.textures.remove(pos);
            let view = entry.1.clone();
            self.textures.push(entry);
            return Ok(view);
        }
        let (art_w, art_h, raw_rgba) = match source {
            CoverArt::Local(path) => {
                if let Some(cached) = super::load_cached_cover(path) {
                    cached
                } else {
                    let mut reader = image::ImageReader::open(path)
                        .map_err(|e| e.to_string())?
                        .with_guessed_format()
                        .map_err(|e| e.to_string())?;
                    let mut limits = image::Limits::default();
                    limits.max_alloc = Some(64 * 1024 * 1024);
                    reader.limits(limits);
                    let art = reader
                        .decode()
                        .map_err(|e| e.to_string())?
                        .resize_to_fill(320, 480, image::imageops::FilterType::Triangle)
                        .to_rgba8();
                    let (width, height) = art.dimensions();
                    let bytes = art.into_raw();
                    super::store_cached_cover(path.clone(), width, height, bytes.clone());
                    (width, height, Arc::new(bytes))
                }
            }
            CoverArt::Generic(art, label) => {
                let mut art = art.picture(false).map_err(|e| e.to_string())?;
                if let Some(label) = label {
                    label.draw(&mut art);
                }
                (art.width(), art.height(), Arc::new(art.into_raw()))
            }
        };
        let size = wgpu::Extent3d {
            width: art_w,
            height: art_h,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &raw_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(art_w * 4),
                rows_per_image: Some(art_h),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        if self.textures.len() >= 48 {
            self.textures.remove(0);
        }
        self.textures.push((source.clone(), view.clone()));
        Ok(view)
    }
    pub fn render(
        &mut self,
        source: &CoverArt,
        pose: CoverPose,
        appearance: CoverAppearance,
    ) -> Result<Frame, String> {
        let artwork = self.ensure_texture_view(source)?;
        let span = 1. + 2. * BLEED_MARGIN;
        let base_width = self.width as f32 / span;
        let card_width = if appearance.card_width.is_finite() && appearance.card_width > 1. {
            appearance.card_width
        } else {
            150.
        };
        let ui_scale = if appearance.ui_scale.is_finite() && appearance.ui_scale > 0.1 {
            appearance.ui_scale
        } else {
            1.
        };
        let texels_per_px = base_width / card_width;
        let accent = if appearance.accent.iter().all(|c| c.is_finite()) {
            appearance.accent.map(|c| c.clamp(0., 1.))
        } else {
            [0.086, 0.608, 1.0]
        };
        self.queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&Params {
                viewport: [self.width as f32, self.height as f32],
                tilt: [pose.horizontal, pose.vertical],
                corner_radii: appearance
                    .corner_fractions
                    .map(|fraction| super::corner_radius_pixels(fraction, base_width)),
                scale: if pose.scale.is_finite() && pose.scale > 0.1 {
                    pose.scale
                } else {
                    1.
                },
                hover: if pose.hover.is_finite() {
                    pose.hover.clamp(0., 1.)
                } else {
                    0.
                },
                perspective_z: 900. * texels_per_px,
                accent,
                border_texels: texels_per_px.max(1.),
                card_width,
                ui_scale,
                platform_id: appearance.platform as u32,
                overlay: appearance.overlay.0,
                finish: appearance.finish as u32,
            }),
        );
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&artwork),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.badge_view),
                },
            ],
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.stride),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let (send, recv) = mpsc::sync_channel(1);
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |value| {
                let _ = send.send(value);
            });
        self.device.poll(wgpu::Maintain::Wait);
        recv.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = self.readback.slice(..).get_mapped_range();
        let bgra = mapped.to_vec();
        drop(mapped);
        self.readback.unmap();
        Ok(Frame {
            width: self.width,
            height: self.height,
            bgra,
        })
    }
}
