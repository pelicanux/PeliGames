use super::*;
use crate::{ContentMask, CornerClip, Corners, point, size};
fn effect(bounds: [f32; 4]) -> BackdropBlur {
    BackdropBlur {
        order: 0,
        bounds: Bounds::new(
            point(ScaledPixels(bounds[0]), ScaledPixels(bounds[1])),
            size(ScaledPixels(bounds[2]), ScaledPixels(bounds[3])),
        ),
        content_mask: ContentMask {
            bounds: Bounds::new(
                point(ScaledPixels(0.), ScaledPixels(0.)),
                size(ScaledPixels(128.), ScaledPixels(96.)),
            ),
        },
        corner_radii: Corners::all(ScaledPixels(12.)),
        corner_clip: Default::default(),
        radius: ScaledPixels(20.),
        opacity: 1.,
        saturation: 1.,
    }
}
#[test]
fn backdrop_gpu_filters_only_the_region_and_preserves_rounded_corners() {
    check_backdrop(effect([24., 16., 80., 64.]));
}

#[test]
fn square_backdrop_is_cut_at_the_corners_of_its_ancestor_on_gpu() {
    let mut effect = effect([0., 0., 128., 96.]);
    effect.corner_clip = CornerClip {
        bounds: Bounds::new(
            point(ScaledPixels(24.), ScaledPixels(16.)),
            size(ScaledPixels(80.), ScaledPixels(64.)),
        ),
        corner_radii: std::mem::take(&mut effect.corner_radii),
        ..Default::default()
    };
    effect.content_mask.bounds = effect.corner_clip.bounds;
    check_backdrop(effect);
}

fn check_backdrop(effect: BackdropBlur) {
    let gpu = unsafe {
        gpu::Context::init(gpu::ContextDesc {
            presentation: false,
            validation: true,
            ..Default::default()
        })
    }
    .expect("Vulkan device for backdrop verification");
    let info = gpu::SurfaceInfo {
        format: gpu::TextureFormat::Rgba8Unorm,
        alpha: gpu::AlphaMode::PostMultiplied,
    };
    let mut blur = Backdrop::new(&gpu, info);
    blur.prepare(&gpu, [128, 96], &[effect.clone()]);
    let output = Target::new(&gpu, info.format, [128, 96]);
    let mut encoder = gpu.create_command_encoder(gpu::CommandEncoderDesc {
        name: "backdrop test",
        buffer_count: 1,
    });
    let length = 128 * 96 * 4;
    let upload = gpu.create_buffer(gpu::BufferDesc {
        name: "test checkerboard",
        size: length,
        memory: gpu::Memory::Shared,
    });
    let download = gpu.create_buffer(gpu::BufferDesc {
        name: "test readback",
        size: length,
        memory: gpu::Memory::Shared,
    });
    let input: Vec<u8> = (0..96)
        .flat_map(|y| {
            (0..128).flat_map(move |x| {
                let v = if (x / 2 + y / 2) % 2 == 0 { 0 } else { 255 };
                [v, v, v, 255]
            })
        })
        .collect();
    unsafe {
        std::ptr::copy_nonoverlapping(input.as_ptr(), upload.data(), input.len());
    }
    encoder.start();
    blur.initialize(&mut encoder);
    encoder.init_texture(output.texture);
    encoder.transfer("upload").copy_buffer_to_texture(
        upload.into(),
        128 * 4,
        blur.main.as_ref().unwrap().texture.into(),
        gpu::Extent {
            width: 128,
            height: 96,
            depth: 1,
        },
    );
    blur.apply(&mut encoder, &effect);
    blur.present(&mut encoder, output.view);
    encoder.transfer("readback").copy_texture_to_buffer(
        output.texture.into(),
        download.into(),
        128 * 4,
        gpu::Extent {
            width: 128,
            height: 96,
            depth: 1,
        },
    );
    let sync = gpu.submit(&mut encoder);
    assert!(gpu.wait_for(&sync, 10000));
    let result = unsafe { std::slice::from_raw_parts(download.data(), input.len()) }.to_vec();
    let pixel = |x: usize, y: usize| &result[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4];
    assert!(
        (105..=150).contains(&pixel(64, 48)[0]),
        "center should be filtered gray: {:?}",
        pixel(64, 48)
    );
    for (x, y) in [(4, 4), (24, 16), (104, 80), (120, 90)] {
        assert_eq!(
            pixel(x, y),
            &input[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4],
            "outside/corner pixel changed at {x},{y}"
        );
    }
    assert_eq!(pixel(64, 48)[3], 255);
    // Repeated filtering must preserve translucent framebuffer alpha rather than
    // blend the filtered background onto itself and progressively make it opaque.
    let translucent: Vec<u8> = [96, 64, 32, 128].repeat(128 * 96);
    unsafe {
        std::ptr::copy_nonoverlapping(translucent.as_ptr(), upload.data(), translucent.len());
    }
    for _ in 0..2 {
        encoder.start();
        encoder
            .transfer("upload translucent fixture")
            .copy_buffer_to_texture(
                upload.into(),
                128 * 4,
                blur.main.as_ref().unwrap().texture.into(),
                gpu::Extent {
                    width: 128,
                    height: 96,
                    depth: 1,
                },
            );
        blur.apply(&mut encoder, &effect);
        blur.apply(&mut encoder, &effect);
        blur.present(&mut encoder, output.view);
        encoder
            .transfer("read translucent fixture")
            .copy_texture_to_buffer(
                output.texture.into(),
                download.into(),
                128 * 4,
                gpu::Extent {
                    width: 128,
                    height: 96,
                    depth: 1,
                },
            );
        let sync = gpu.submit(&mut encoder);
        assert!(gpu.wait_for(&sync, 10000));
        let bytes = unsafe { std::slice::from_raw_parts(download.data(), translucent.len()) };
        for (x, y) in [(64, 48), (24, 16), (4, 4)] {
            assert_eq!(
                &bytes[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4],
                &[96, 64, 32, 128],
                "filter must preserve uniform color and alpha at {x},{y}"
            );
        }
    }
    eprintln!("Backdrop GPU verified: {:?}", gpu.device_information());
    // Reuse resources, then resize; neither path should sample stale or destroyed textures.
    let before = blur.main.as_ref().unwrap().texture;
    blur.prepare(&gpu, [128, 96], &[effect.clone()]);
    assert_eq!(before, blur.main.as_ref().unwrap().texture);
    blur.prepare(&gpu, [256, 192], &[effect.clone()]);
    assert_eq!(blur.main.as_ref().unwrap().size, [256, 192]);

    // Measure actual GPU submissions at a desktop-sized drawable; no per-frame readback.
    let mut full = effect.clone();
    full.bounds = Bounds::new(
        point(ScaledPixels(0.), ScaledPixels(0.)),
        size(ScaledPixels(264.), ScaledPixels(1030.)),
    );
    full.content_mask.bounds = Bounds::new(
        point(ScaledPixels(0.), ScaledPixels(0.)),
        size(ScaledPixels(1920.), ScaledPixels(1080.)),
    );
    full.radius = ScaledPixels(26.);
    blur.prepare(&gpu, [1920, 1080], &[full.clone()]);
    let full_output = Target::new(&gpu, info.format, [1920, 1080]);
    let mut elapsed = Vec::new();
    for frame in 0..40 {
        let start = std::time::Instant::now();
        encoder.start();
        blur.initialize(&mut encoder);
        encoder.init_texture(full_output.texture);
        {
            let _clear = encoder.render(
                "benchmark backdrop",
                gpu::RenderTargetSet {
                    colors: &[gpu::RenderTarget {
                        view: blur.main_view(),
                        init_op: gpu::InitOp::Clear(gpu::TextureColor::OpaqueBlack),
                        finish_op: gpu::FinishOp::Store,
                    }],
                    depth_stencil: None,
                },
            );
        }
        blur.apply(&mut encoder, &full);
        blur.present(&mut encoder, full_output.view);
        let sync = gpu.submit(&mut encoder);
        assert!(gpu.wait_for(&sync, 10000));
        if frame >= 10 {
            elapsed.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    elapsed.sort_by(f64::total_cmp);
    eprintln!(
        "Backdrop 1920x1080 / panel 264x1030 / blur26: submit+GPU median={:.3}ms p95={:.3}ms",
        elapsed[elapsed.len() / 2],
        elapsed[elapsed.len() * 95 / 100]
    );
    full_output.destroy(&gpu);
    gpu.destroy_buffer(upload);
    gpu.destroy_buffer(download);
    output.destroy(&gpu);
    blur.destroy(&gpu);
    gpu.destroy_command_encoder(&mut encoder);
}
