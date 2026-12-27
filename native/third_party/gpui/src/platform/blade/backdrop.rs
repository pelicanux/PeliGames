//! Region-limited GPU backdrop blur for the Blade renderer. No CPU screenshots.
//! Separable Gaussian at half resolution; texture allocations persist across frames.
use crate::{BackdropBlur, Bounds, Corners, ScaledPixels};
use blade_graphics as gpu;
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    viewport: [f32; 4],
    source_region: [f32; 4],
    original_region: [f32; 4],
    destination: [f32; 4],
    clip: [f32; 4],
    corners: [f32; 4],
    outer: [f32; 4],
    outer_corners: [f32; 4],
    effect: [f32; 4],
}
#[derive(blade_macros::ShaderData)]
struct Data {
    blur_params: Params,
    t_blur: gpu::TextureView,
    t_original: gpu::TextureView,
    s_blur: gpu::Sampler,
}
struct Target {
    texture: gpu::Texture,
    view: gpu::TextureView,
    size: [u32; 2],
}
impl Target {
    fn new(gpu: &gpu::Context, format: gpu::TextureFormat, size: [u32; 2]) -> Self {
        let texture = gpu.create_texture(gpu::TextureDesc {
            name: "backdrop blur",
            format,
            size: gpu::Extent {
                width: size[0],
                height: size[1],
                depth: 1,
            },
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            usage: gpu::TextureUsage::TARGET
                | gpu::TextureUsage::RESOURCE
                | gpu::TextureUsage::COPY,
            external: None,
        });
        let view = gpu.create_texture_view(
            texture,
            gpu::TextureViewDesc {
                name: "backdrop blur view",
                format,
                dimension: gpu::ViewDimension::D2,
                subresources: &Default::default(),
            },
        );
        Self {
            texture,
            view,
            size,
        }
    }
    fn destroy(self, gpu: &gpu::Context) {
        gpu.destroy_texture_view(self.view);
        gpu.destroy_texture(self.texture);
    }
}
pub(super) struct Backdrop {
    filter: gpu::RenderPipeline,
    sampler: gpu::Sampler,
    format: gpu::TextureFormat,
    main: Option<Target>,
    scratch: Option<[Target; 2]>,
    original: Option<Target>,
    premultiplied: bool,
}
fn rect(bounds: Bounds<ScaledPixels>) -> [f32; 4] {
    [
        bounds.origin.x.0,
        bounds.origin.y.0,
        bounds.size.width.0,
        bounds.size.height.0,
    ]
}
/// Same order as `rounded_coverage` in the shader.
fn corners(radii: &Corners<ScaledPixels>) -> [f32; 4] {
    [
        radii.top_left.0,
        radii.top_right.0,
        radii.bottom_right.0,
        radii.bottom_left.0,
    ]
}
/// Filtering needs neighboring pixels outside the panel, but never outside the drawable.
fn region(blur: &BackdropBlur, size: [u32; 2]) -> [f32; 4] {
    let pad = (blur.radius.0 * 1.5).ceil();
    let b = rect(blur.bounds);
    let x = (b[0] - pad).floor().clamp(0., size[0] as f32);
    let y = (b[1] - pad).floor().clamp(0., size[1] as f32);
    let right = (b[0] + b[2] + pad).ceil().clamp(x, size[0] as f32);
    let bottom = (b[1] + b[3] + pad).ceil().clamp(y, size[1] as f32);
    [x, y, (right - x).max(1.), (bottom - y).max(1.)]
}
fn half(region: [f32; 4]) -> [u32; 2] {
    [
        (region[2] as u32).div_ceil(2).max(1),
        (region[3] as u32).div_ceil(2).max(1),
    ]
}
impl Backdrop {
    pub fn new(gpu: &gpu::Context, info: gpu::SurfaceInfo) -> Self {
        use gpu::ShaderData as _;
        let shader = gpu.create_shader(gpu::ShaderDesc {
            source: include_str!("backdrop.wgsl"),
        });
        shader.check_struct_size::<Params>();
        let create = |name, blend| {
            gpu.create_render_pipeline(gpu::RenderPipelineDesc {
                name,
                data_layouts: &[&Data::layout()],
                vertex: shader.at("vs_blur"),
                vertex_fetches: &[],
                primitive: gpu::PrimitiveState {
                    topology: gpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                fragment: Some(shader.at("fs_blur")),
                color_targets: &[gpu::ColorTargetState {
                    format: info.format,
                    blend,
                    write_mask: gpu::ColorWrites::default(),
                }],
                multisample_state: Default::default(),
            })
        };
        let premultiplied = info.alpha == gpu::AlphaMode::PreMultiplied;
        let filter = create("backdrop Gaussian/copy", None);
        let sampler = gpu.create_sampler(gpu::SamplerDesc {
            name: "backdrop linear clamp",
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            filter,
            sampler,
            format: info.format,
            main: None,
            scratch: None,
            original: None,
            premultiplied,
        }
    }
    /// Call after completion of the prior GPU frame, before recording any commands.
    pub fn prepare(&mut self, gpu: &gpu::Context, size: [u32; 2], blurs: &[BackdropBlur]) {
        if self.main.as_ref().is_none_or(|t| t.size != size) {
            if let Some(t) = self.main.take() {
                t.destroy(gpu);
            }
            if let Some(pair) = self.scratch.take() {
                for t in pair {
                    t.destroy(gpu);
                }
            }
            if let Some(t) = self.original.take() {
                t.destroy(gpu);
            }
            self.main = Some(Target::new(gpu, self.format, size));
        }
        let full_needed = blurs.iter().map(|b| region(b, size)).fold([1, 1], |a, b| {
            [a[0].max(b[2] as u32), a[1].max(b[3] as u32)]
        });
        if self
            .original
            .as_ref()
            .is_none_or(|t| t.size[0] < full_needed[0] || t.size[1] < full_needed[1])
        {
            if let Some(t) = self.original.take() {
                t.destroy(gpu);
            }
            self.original = Some(Target::new(
                gpu,
                self.format,
                full_needed.map(|n| n.div_ceil(64) * 64),
            ));
        }
        let needed = blurs
            .iter()
            .map(|b| half(region(b, size)))
            .fold([1, 1], |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
        if self
            .scratch
            .as_ref()
            .is_none_or(|p| p[0].size[0] < needed[0] || p[0].size[1] < needed[1])
        {
            let capacity = needed.map(|n| n.div_ceil(64) * 64);
            if let Some(pair) = self.scratch.take() {
                for t in pair {
                    t.destroy(gpu);
                }
            }
            self.scratch = Some([
                Target::new(gpu, self.format, capacity),
                Target::new(gpu, self.format, capacity),
            ]);
        }
    }
    pub fn main_view(&self) -> gpu::TextureView {
        self.main.as_ref().unwrap().view
    }
    pub fn initialize(&self, encoder: &mut gpu::CommandEncoder) {
        encoder.init_texture(self.main.as_ref().unwrap().texture);
        encoder.init_texture(self.original.as_ref().unwrap().texture);
        for t in self.scratch.as_ref().unwrap() {
            encoder.init_texture(t.texture);
        }
    }
    fn pass(
        &self,
        encoder: &mut gpu::CommandEncoder,
        name: &str,
        source: gpu::TextureView,
        target: gpu::TextureView,
        params: Params,
        composite: bool,
    ) {
        let mut pass = encoder.render(
            name,
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target,
                    init_op: if composite {
                        gpu::InitOp::Load
                    } else {
                        gpu::InitOp::DontCare
                    },
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );
        let mut draw = pass.with(&self.filter);
        draw.bind(
            0,
            &Data {
                blur_params: params,
                t_blur: source,
                t_original: if composite {
                    self.original.as_ref().unwrap().view
                } else {
                    source
                },
                s_blur: self.sampler,
            },
        );
        draw.draw(0, 4, 0, 1);
    }
    pub fn apply(&self, encoder: &mut gpu::CommandEncoder, blur: &BackdropBlur) {
        let main = self.main.as_ref().unwrap();
        let scratch = self.scratch.as_ref().unwrap();
        let region = region(blur, main.size);
        let down = half(region);
        let viewport = [
            scratch[0].size[0] as f32,
            scratch[0].size[1] as f32,
            if self.premultiplied { 1. } else { 0. },
            0.,
        ];
        let mut params = Params {
            viewport,
            source_region: region,
            original_region: region,
            destination: [0., 0., down[0] as f32, down[1] as f32],
            clip: [0.; 4],
            corners: [0.; 4],
            outer: [0.; 4],
            outer_corners: [0.; 4],
            effect: [blur.radius.0 * 0.25, 0., 1., 1.],
        };
        let original = self.original.as_ref().unwrap();
        let mut capture = params;
        capture.viewport = [original.size[0] as f32, original.size[1] as f32, 0., 0.];
        capture.destination = [0., 0., region[2], region[3]];
        capture.effect[1] = 3.;
        self.pass(
            encoder,
            "backdrop region snapshot",
            main.view,
            original.view,
            capture,
            false,
        );
        self.pass(
            encoder,
            "backdrop horizontal",
            main.view,
            scratch[0].view,
            params,
            false,
        );
        params.source_region = [0., 0., down[0] as f32, down[1] as f32];
        params.effect[1] = 1.;
        self.pass(
            encoder,
            "backdrop vertical",
            scratch[0].view,
            scratch[1].view,
            params,
            false,
        );
        let b = rect(blur.bounds);
        // Sampling coordinates use only the panel; padding is retained in both filters.
        params.source_region = [
            (b[0] - region[0]) / region[2] * down[0] as f32,
            (b[1] - region[1]) / region[3] * down[1] as f32,
            b[2] / region[2] * down[0] as f32,
            b[3] / region[3] * down[1] as f32,
        ];
        params.viewport = [main.size[0] as f32, main.size[1] as f32, viewport[2], 0.];
        params.destination = b;
        params.clip = rect(blur.content_mask.bounds);
        params.corners = corners(&blur.corner_radii);
        params.outer = rect(blur.corner_clip.bounds);
        params.outer_corners = corners(&blur.corner_clip.corner_radii);
        params.effect = [0., 2., blur.opacity, blur.saturation];
        self.pass(
            encoder,
            "backdrop rounded composite",
            scratch[1].view,
            main.view,
            params,
            true,
        );
    }
    pub fn present(&self, encoder: &mut gpu::CommandEncoder, target: gpu::TextureView) {
        let main = self.main.as_ref().unwrap();
        let rect = [0., 0., main.size[0] as f32, main.size[1] as f32];
        let params = Params {
            viewport: [rect[2], rect[3], 0., 0.],
            source_region: rect,
            original_region: rect,
            destination: rect,
            clip: rect,
            corners: [0.; 4],
            outer: [0.; 4],
            outer_corners: [0.; 4],
            effect: [0., 3., 1., 1.],
        };
        self.pass(
            encoder,
            "backdrop present",
            main.view,
            target,
            params,
            false,
        );
    }
    pub fn destroy(self, gpu: &gpu::Context) {
        if let Some(t) = self.main {
            t.destroy(gpu);
        }
        if let Some(pair) = self.scratch {
            for t in pair {
                t.destroy(gpu);
            }
        }
        gpu.destroy_sampler(self.sampler);
        if let Some(t) = self.original {
            t.destroy(gpu);
        }
        let mut filter = self.filter;
        gpu.destroy_render_pipeline(&mut filter);
    }
}

#[cfg(test)]
#[path = "backdrop_tests.rs"]
mod tests;
