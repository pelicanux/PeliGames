//! Pixel regression for cover images whose plane extends outside a rounded panel.
use super::{BladePipelines, GlobalParams, ShaderPolySpritesData};
use crate::{
    AtlasTextureId, AtlasTextureKind, AtlasTile, Bounds, ContentMask, Corners, DevicePixels,
    PolychromeSprite, ScaledPixels, TileId, point, size,
};
use blade_graphics as gpu;
#[test]
fn expanded_image_is_clipped_at_panel_corners_on_gpu() {
    check_rounded_image(true, 0);
}

#[test]
fn image_edges_do_not_sample_neighbouring_atlas_tiles_on_gpu() {
    check_rounded_image(false, 0);
}

#[test]
fn backdrop_veil_covers_the_image_edges_in_the_same_gpu_primitive() {
    check_rounded_image(false, 1);
}

fn check_rounded_image(expanded: bool, backdrop_shade: u32) {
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
        alpha: gpu::AlphaMode::PostMultiplied,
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
    let (source, source_view) = target("white tile with contrasting neighbours", [6, 6]);
    let (output, output_view) = target("rounded output", [128, 96]);
    let upload = gpu.create_buffer(gpu::BufferDesc {
        name: "atlas pixels",
        size: 6 * 6 * 4,
        memory: gpu::Memory::Shared,
    });
    let download = gpu.create_buffer(gpu::BufferDesc {
        name: "corner pixels",
        size: 128 * 96 * 4,
        memory: gpu::Memory::Shared,
    });
    let instances = gpu.create_buffer(gpu::BufferDesc {
        name: "cover sprite",
        size: std::mem::size_of::<PolychromeSprite>() as u64,
        memory: gpu::Memory::Shared,
    });
    let rect = |x, y, w, h| {
        Bounds::new(
            point(ScaledPixels(x), ScaledPixels(y)),
            size(ScaledPixels(w), ScaledPixels(h)),
        )
    };
    let sprite = PolychromeSprite {
        order: 0,
        backdrop_shade,
        grayscale: false,
        opacity: 1.,
        bounds: if expanded {
            rect(-30., -20., 190., 140.)
        } else {
            rect(24., 16., 80., 64.)
        },
        content_mask: ContentMask {
            bounds: rect(24., 16., 80., 64.),
        },
        corner_radii: Corners::all(ScaledPixels(12.)),
        rounded_clip_bounds: rect(24., 16., 80., 64.),
        tile: AtlasTile {
            texture_id: AtlasTextureId {
                index: 0,
                kind: AtlasTextureKind::Polychrome,
            },
            tile_id: TileId(0),
            padding: 0,
            bounds: Bounds::new(
                point(DevicePixels(2), DevicePixels(2)),
                size(DevicePixels(2), DevicePixels(2)),
            ),
        },
        corner_clip: Default::default(),
    };
    unsafe {
        // The tested 2x2 white tile is surrounded by a magenta neighbour.
        let mut pixels = vec![0u8; 6 * 6 * 4];
        for y in 0..6 {
            for x in 0..6 {
                let pixel = if (2..4).contains(&x) && (2..4).contains(&y) {
                    [255, 255, 255, 255]
                } else {
                    [255, 0, 255, 255]
                };
                pixels[(y * 6 + x) * 4..(y * 6 + x + 1) * 4].copy_from_slice(&pixel);
            }
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), upload.data(), pixels.len());
        std::ptr::copy_nonoverlapping(
            (&sprite as *const PolychromeSprite).cast::<u8>(),
            instances.data(),
            std::mem::size_of::<PolychromeSprite>(),
        );
    }
    let sampler = gpu.create_sampler(gpu::SamplerDesc {
        name: "cover sampler",
        mag_filter: gpu::FilterMode::Linear,
        min_filter: gpu::FilterMode::Linear,
        ..Default::default()
    });
    let mut encoder = gpu.create_command_encoder(gpu::CommandEncoderDesc {
        name: "rounded image regression",
        buffer_count: 1,
    });
    encoder.start();
    encoder.init_texture(source);
    encoder.init_texture(output);
    encoder.transfer("upload").copy_buffer_to_texture(
        upload.into(),
        24,
        source.into(),
        gpu::Extent {
            width: 6,
            height: 6,
            depth: 1,
        },
    );
    {
        let mut pass = encoder.render(
            "rounded cover",
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: output_view,
                    init_op: gpu::InitOp::Clear(gpu::TextureColor::OpaqueBlack),
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );
        let mut draw = pass.with(&pipelines.poly_sprites);
        draw.bind(
            0,
            &ShaderPolySpritesData {
                globals: GlobalParams {
                    viewport_size: [128., 96.],
                    premultiplied_alpha: 0,
                    pad: 0,
                },
                t_sprite: source_view,
                s_sprite: sampler,
                b_poly_sprites: instances.into(),
            },
        );
        draw.draw(0, 4, 0, 1);
    }
    encoder.transfer("readback").copy_texture_to_buffer(
        output.into(),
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
    let bytes = unsafe { std::slice::from_raw_parts(download.data(), 128 * 96 * 4) };
    let pixel = |x: usize, y: usize| &bytes[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4];
    if backdrop_shade == 0 {
        assert_eq!(pixel(64, 48), &[255, 255, 255, 255]);
    } else {
        let center = pixel(64, 48);
        assert!(center[0] < 100 && center[1] < 100 && center[2] < 100);
        assert_eq!(center[3], 255);
    }
    for (x, y) in [(24, 16), (103, 16), (24, 79), (103, 79), (0, 0), (127, 95)] {
        assert_eq!(
            pixel(x, y),
            &[0, 0, 0, 255],
            "expanded image leaked at {x},{y}"
        );
    }
    if backdrop_shade == 0 {
        assert_eq!(
            pixel(64, 16),
            &[255, 255, 255, 255],
            "top edge should stay visible"
        );
    } else {
        for (x, y) in [(64, 16), (24, 48), (103, 48), (64, 79)] {
            let edge = pixel(x, y);
            assert!(
                edge[0] < 110 && edge[1] < 110 && edge[2] < 110,
                "unshaded edge at {x},{y}"
            );
            assert_eq!(edge[3], 255);
        }
    }
    eprintln!("Rounded cover verified on {:?}", gpu.device_information());
    gpu.destroy_buffer(upload);
    gpu.destroy_buffer(download);
    gpu.destroy_buffer(instances);
    gpu.destroy_sampler(sampler);
    gpu.destroy_texture_view(source_view);
    gpu.destroy_texture_view(output_view);
    gpu.destroy_texture(source);
    gpu.destroy_texture(output);
    gpu.destroy_command_encoder(&mut encoder);
    pipelines.destroy(&gpu);
}

/// Windows that paint offscreen exist only here.
#[cfg(all(target_os = "linux", any(feature = "wayland", feature = "x11")))]
mod fractional {
    use super::*;

    /// Four rows of gray, 16 pixels wide.
    const ROWS: [u8; 4] = [200, 100, 40, 240];
    /// Of the test window: a device pixel is half a logical pixel.
    const SCALE: f32 = 2.;

    /// Paints the rows from `y = 10.25` in three columns: snapped, unsnapped, and white through the
    /// same viewport with a plane that covers its antialiased edge. A fourth column is snapped from a
    /// place and a height that only `floor` and `ceil` take to the rows 10 to 13.
    struct FractionalImages;

    impl crate::Render for FractionalImages {
        fn render(
            &mut self,
            _: &mut crate::Window,
            _: &mut crate::Context<Self>,
        ) -> impl crate::IntoElement {
            use crate::{ParentElement, Styled, black, canvas, div, px};
            let image = |row: fn(usize) -> u8| {
                let pixels = image::RgbaImage::from_fn(16, 4, |_, y| {
                    let gray = row(y as usize);
                    image::Rgba([gray, gray, gray, 255])
                });
                std::sync::Arc::new(crate::RenderImage::new(smallvec::smallvec![
                    image::Frame::new(pixels)
                ]))
            };
            let (rows, white) = (image(|y| ROWS[y]), image(|_| 255));
            div().size_full().bg(black()).child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        assert_eq!(window.scale_factor(), SCALE);
                        let place = |x: f32, y: f32, height: f32| {
                            Bounds::new(point(x, y), size(16., height))
                                .map(|value| px(value / SCALE))
                        };
                        let column = |x: f32| place(x, 10.25, 4.);
                        let square = Corners::default();
                        let (first, second, third) = (column(8.), column(32.), column(56.));
                        window
                            .paint_image(first, square, rows.clone(), 0, false)
                            .unwrap();
                        window
                            .paint_image(place(80., 10.75, 3.25), square, rows.clone(), 0, false)
                            .unwrap();
                        window
                            .paint_image_unsnapped(second, second, square, rows, 0, false)
                            .unwrap();
                        let plane = third.dilate(px(0.5 / SCALE));
                        window
                            .paint_image_unsnapped(plane, third, square, white, 0, false)
                            .unwrap();
                    },
                )
                .size_full(),
            )
        }
    }

    #[test]
    fn an_unsnapped_image_keeps_its_fraction_of_a_pixel_on_gpu() {
        let mut app = crate::TestAppContext::rendering(());
        let window = app.add_window(|_, _| FractionalImages);
        app.run_until_parked();
        let picture = window
            .update(&mut app, |_, window, _| window.capture())
            .unwrap()
            .expect("a GPU to draw with");
        let width = picture.size(0).width.0 as usize;
        let bytes = picture.as_bytes(0).unwrap();
        let check = |name: &str, x: usize, expected: [u8; 6]| {
            let drawn: [u8; 6] = std::array::from_fn(|row| bytes[((9 + row) * width + x) * 4]);
            assert!(
                drawn.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3),
                "{name}: {drawn:?} instead of {expected:?}"
            );
        };
        // From row 9 to 14. The viewport covers three quarters of row 10, or one in the last column.
        check("snapped rows are intact", 16, [0, 150, 100, 40, 240, 0]);
        check("unsnapped rows are blended", 40, [0, 150, 125, 55, 190, 0]);
        check(
            "the plane covers both edges",
            64,
            [0, 191, 255, 255, 255, 64],
        );
        check("snapping is floor and ceil", 88, [0, 50, 100, 40, 240, 0]);
    }
}
