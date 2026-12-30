//! Pixel regression: every primitive is cut at the rounded corners of the clipping ancestor.
use super::*;
use crate::{
    AtlasTextureId, AtlasTextureKind, AtlasTile, ContentMask, Corners, TileId,
    TransformationMatrix, point, size, white,
};

const SIZE: [u32; 2] = [128, 96];
const TILE: [u32; 2] = [4, 4];

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<ScaledPixels> {
    Bounds::new(
        point(ScaledPixels(x), ScaledPixels(y)),
        size(ScaledPixels(w), ScaledPixels(h)),
    )
}

/// The layer spreads past the panel; only the panel's own mask and corners may cut it.
fn layer() -> Bounds<ScaledPixels> {
    rect(0., 0., 128., 96.)
}

fn mask() -> ContentMask<ScaledPixels> {
    ContentMask {
        bounds: rect(24., 16., 80., 64.),
    }
}

fn clip() -> CornerClip<ScaledPixels> {
    CornerClip {
        bounds: mask().bounds,
        corner_radii: Corners::all(ScaledPixels(12.)),
        ..Default::default()
    }
}

fn tile(kind: AtlasTextureKind) -> AtlasTile {
    AtlasTile {
        texture_id: AtlasTextureId { index: 0, kind },
        tile_id: TileId(0),
        padding: 0,
        bounds: Bounds::new(
            point(DevicePixels(0), DevicePixels(0)),
            size(DevicePixels(TILE[0] as i32), DevicePixels(TILE[1] as i32)),
        ),
    }
}

/// Draws one white instance over a cleared target, in both alpha modes used by the compositors.
fn check<T, D: gpu::ShaderData>(
    instances: &[T],
    vertices: u32,
    pipeline: fn(&BladePipelines) -> &gpu::RenderPipeline,
    data: impl Fn(GlobalParams, gpu::BufferPiece, gpu::TextureView, gpu::Sampler) -> D,
) {
    for alpha in [
        gpu::AlphaMode::PostMultiplied,
        gpu::AlphaMode::PreMultiplied,
    ] {
        check_alpha(alpha, instances, vertices, pipeline, &data, corners_are_cut);
    }
}

fn corners_are_cut(pixel: &dyn Fn(usize, usize) -> [u8; 4]) {
    for (x, y) in [
        (64, 48),
        (64, 17),
        (64, 78),
        (25, 48),
        (102, 48),
        (30, 22),
        (97, 73),
    ] {
        assert!(
            pixel(x, y)[3] > 200,
            "missing at {x},{y}: {:?}",
            pixel(x, y)
        );
    }
    for (x, y) in [
        (24, 16),
        (103, 16),
        (24, 79),
        (103, 79),
        (26, 77),
        (101, 18),
        (64, 90),
    ] {
        assert_eq!(pixel(x, y), [0; 4], "leaked at {x},{y}");
    }
}

fn check_alpha<T, D: gpu::ShaderData>(
    alpha: gpu::AlphaMode,
    instances: &[T],
    vertices: u32,
    pipeline: fn(&BladePipelines) -> &gpu::RenderPipeline,
    data: impl Fn(GlobalParams, gpu::BufferPiece, gpu::TextureView, gpu::Sampler) -> D,
    expected: impl Fn(&dyn Fn(usize, usize) -> [u8; 4]),
) {
    let premultiplied = matches!(alpha, gpu::AlphaMode::PreMultiplied);
    let gpu = unsafe {
        gpu::Context::init(gpu::ContextDesc {
            presentation: false,
            validation: true,
            ..Default::default()
        })
    }
    .expect("Vulkan device");
    let info = gpu::SurfaceInfo {
        format: gpu::TextureFormat::Rgba8Unorm,
        alpha,
    };
    let mut pipelines = BladePipelines::new(&gpu, info, 1);
    let target = |name, size: [u32; 2]| {
        let texture = gpu.create_texture(gpu::TextureDesc {
            name,
            format: info.format,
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
                name,
                format: info.format,
                dimension: gpu::ViewDimension::D2,
                subresources: &Default::default(),
            },
        );
        (texture, view)
    };
    let (atlas, atlas_view) = target("white tile", TILE);
    let (output, output_view) = target("clipped output", SIZE);
    let length = (SIZE[0] * SIZE[1] * 4) as usize;
    let download = gpu.create_buffer(gpu::BufferDesc {
        name: "clipped pixels",
        size: length as u64,
        memory: gpu::Memory::Shared,
    });
    let buffer = gpu.create_buffer(gpu::BufferDesc {
        name: "clipped instance",
        size: std::mem::size_of_val(instances) as u64,
        memory: gpu::Memory::Shared,
    });
    unsafe {
        std::ptr::copy_nonoverlapping(
            instances.as_ptr().cast::<u8>(),
            buffer.data(),
            std::mem::size_of_val(instances),
        );
    }
    let sampler = gpu.create_sampler(gpu::SamplerDesc {
        name: "tile sampler",
        ..Default::default()
    });
    let mut encoder = gpu.create_command_encoder(gpu::CommandEncoderDesc {
        name: "corner clip regression",
        buffer_count: 1,
    });
    encoder.start();
    encoder.init_texture(atlas);
    encoder.init_texture(output);
    let clear = |view, color| gpu::RenderTarget {
        view,
        init_op: gpu::InitOp::Clear(color),
        finish_op: gpu::FinishOp::Store,
    };
    drop(encoder.render(
        "fill tile",
        gpu::RenderTargetSet {
            colors: &[clear(atlas_view, gpu::TextureColor::White)],
            depth_stencil: None,
        },
    ));
    {
        let mut pass = encoder.render(
            "clipped layer",
            gpu::RenderTargetSet {
                colors: &[clear(output_view, gpu::TextureColor::TransparentBlack)],
                depth_stencil: None,
            },
        );
        let globals = GlobalParams {
            viewport_size: [SIZE[0] as f32, SIZE[1] as f32],
            premultiplied_alpha: premultiplied as u32,
            pad: 0,
        };
        let mut draw = pass.with(pipeline(&pipelines));
        draw.bind(0, &data(globals, buffer.into(), atlas_view, sampler));
        draw.draw(0, vertices, 0, 1);
    }
    encoder.transfer("readback").copy_texture_to_buffer(
        output.into(),
        download.into(),
        SIZE[0] * 4,
        gpu::Extent {
            width: SIZE[0],
            height: SIZE[1],
            depth: 1,
        },
    );
    let sync = gpu.submit(&mut encoder);
    assert!(gpu.wait_for(&sync, 10000));
    let bytes = unsafe { std::slice::from_raw_parts(download.data(), length) };
    expected(&|x, y| {
        let start = (y * SIZE[0] as usize + x) * 4;
        bytes[start..start + 4].try_into().unwrap()
    });
    if premultiplied {
        for color in bytes.chunks_exact(4) {
            assert!(
                color[..3]
                    .iter()
                    .all(|channel| *channel <= color[3].saturating_add(1)),
                "color is not premultiplied: {color:?}"
            );
        }
    }
    gpu.destroy_buffer(download);
    gpu.destroy_buffer(buffer);
    gpu.destroy_sampler(sampler);
    for (texture, view) in [(atlas, atlas_view), (output, output_view)] {
        gpu.destroy_texture_view(view);
        gpu.destroy_texture(texture);
    }
    gpu.destroy_command_encoder(&mut encoder);
    pipelines.destroy(&gpu);
}

#[test]
fn quad_is_cut_at_the_corners_on_gpu() {
    let quad = Quad {
        bounds: layer(),
        content_mask: mask(),
        background: white().into(),
        corner_clip: clip(),
        ..Default::default()
    };
    check(
        &[quad],
        4,
        |p| &p.quads,
        |globals, b_quads, _, _| ShaderQuadsData { globals, b_quads },
    );
}

#[test]
fn shadow_is_cut_at_the_corners_on_gpu() {
    let shadow = Shadow {
        order: 0,
        blur_radius: ScaledPixels(2.),
        bounds: rect(-20., -20., 168., 136.),
        corner_radii: Default::default(),
        content_mask: mask(),
        color: white(),
        corner_clip: clip(),
    };
    check(
        &[shadow],
        4,
        |p| &p.shadows,
        |globals, b_shadows, _, _| ShaderShadowsData { globals, b_shadows },
    );
}

#[test]
fn underline_is_cut_at_the_corners_on_gpu() {
    let underline = Underline {
        order: 0,
        pad: 0,
        bounds: layer(),
        content_mask: mask(),
        color: white(),
        thickness: ScaledPixels(96.),
        wavy: 0,
        corner_clip: clip(),
    };
    check(
        &[underline],
        4,
        |p| &p.underlines,
        |globals, b_underlines, _, _| ShaderUnderlinesData {
            globals,
            b_underlines,
        },
    );
}

#[test]
fn glyph_is_cut_at_the_corners_on_gpu() {
    let sprite = MonochromeSprite {
        order: 0,
        pad: 0,
        bounds: layer(),
        content_mask: mask(),
        color: white(),
        tile: tile(AtlasTextureKind::Monochrome),
        transformation: TransformationMatrix::unit(),
        corner_clip: clip(),
    };
    check(
        &[sprite],
        4,
        |p| &p.mono_sprites,
        |globals, b_mono_sprites, t_sprite, s_sprite| ShaderMonoSpritesData {
            globals,
            gamma_ratios: [0.; 4],
            grayscale_enhanced_contrast: 0.,
            t_sprite,
            s_sprite,
            b_mono_sprites,
        },
    );
}

#[test]
fn image_is_cut_at_the_corners_on_gpu() {
    let sprite = PolychromeSprite {
        order: 0,
        backdrop_shade: 0,
        grayscale: false,
        opacity: 1.,
        bounds: layer(),
        content_mask: mask(),
        corner_radii: Default::default(),
        rounded_clip_bounds: layer(),
        tile: tile(AtlasTextureKind::Polychrome),
        corner_clip: clip(),
    };
    check(
        &[sprite],
        4,
        |p| &p.poly_sprites,
        |globals, b_poly_sprites, t_sprite, s_sprite| ShaderPolySpritesData {
            globals,
            t_sprite,
            s_sprite,
            b_poly_sprites,
        },
    );
}

#[test]
fn path_is_cut_at_the_corners_on_gpu() {
    let vertex = |x, y| PathRasterizationVertex {
        xy_position: point(ScaledPixels(x), ScaledPixels(y)),
        st_position: point(0., 1.),
        color: white().into(),
        bounds: mask().bounds,
        corner_clip: clip(),
    };
    // One triangle large enough to hold the whole layer.
    let triangle = [vertex(-10., -10.), vertex(400., -10.), vertex(-10., 400.)];
    check(
        &triangle,
        3,
        |p| &p.path_rasterization,
        |globals, b_path_vertices, _, _| ShaderPathRasterizationData {
            globals,
            b_path_vertices,
        },
    );
}

#[test]
fn a_quad_vanishes_towards_the_edges_on_gpu() {
    let faded = |fade| Quad {
        bounds: layer(),
        content_mask: mask(),
        background: white().into(),
        corner_clip: CornerClip {
            bounds: mask().bounds,
            fade,
            ..Default::default()
        },
        ..Default::default()
    };
    let quad = faded(point(ScaledPixels(20.), ScaledPixels(10.)));
    check_alpha(
        gpu::AlphaMode::PreMultiplied,
        &[quad],
        4,
        |p| &p.quads,
        |globals, b_quads, _, _| ShaderQuadsData { globals, b_quads },
        |pixel| {
            let alpha = |x, y| pixel(x, y)[3];
            assert_eq!(alpha(64, 48), 255, "solid in the middle");
            assert_eq!((alpha(45, 48), alpha(64, 27)), (255, 255));
            for (x, y) in [(24, 48), (103, 48), (64, 16), (64, 79)] {
                assert!(alpha(x, y) < 12, "at the edge {x},{y}: {}", alpha(x, y));
            }
            for (x, y) in [(34, 48), (93, 48), (64, 21), (64, 74)] {
                assert!((100..170).contains(&alpha(x, y)), "halfway {x},{y}: {}", alpha(x, y));
            }
        },
    );
}
