use super::*;

/// What a producer was handed for one frame.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, PartialEq)]
struct SurfaceFrameInfo {
    bounds: Bounds<DevicePixels>,
    visible: Bounds<DevicePixels>,
    size: Size<DevicePixels>,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
type SurfaceFrames = std::rc::Rc<std::cell::RefCell<Vec<SurfaceFrameInfo>>>;

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn create_surface_texture(
    device: &wgpu::Device,
    size: Size<DevicePixels>,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test_surface"),
        size: wgpu::Extent3d {
            width: size.width.0 as u32,
            height: size.height.0 as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn clear_view(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, color: wgpu::Color) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("test_surface_clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        ..Default::default()
    });
}

/// A producer that clears a `size`d texture of `format` to `color`, a
/// premultiplied clear value (linear for sRGB formats), recording each frame
/// it is handed into `frames`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cleared_surface(
    format: wgpu::TextureFormat,
    color: wgpu::Color,
    frames: SurfaceFrames,
) -> gpui::CustomSurface {
    crate::WgpuSurfaceProducer::new(move |frame| {
        frames.borrow_mut().push(SurfaceFrameInfo {
            bounds: frame.bounds,
            visible: frame.visible,
            size: frame.size,
        });
        let view = create_surface_texture(
            frame.device,
            frame.size,
            format,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&wgpu::TextureViewDescriptor::default());
        clear_view(frame.encoder, &view, color);
        Some(crate::WgpuSurfaceTexture { view, format })
    })
}

/// Opaque green at linear 0.214, which an sRGB texture stores as byte 128.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const SURFACE_GREEN: wgpu::Color = wgpu::Color {
    r: 0.0,
    g: 0.214_041_14,
    b: 0.0,
    a: 1.0,
};

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn scaled_bounds(x: f32, width: f32) -> Bounds<ScaledPixels> {
    Bounds {
        origin: Point {
            x: x.into(),
            y: 0.0.into(),
        },
        size: Size {
            width: width.into(),
            height: 32.0.into(),
        },
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn device_bounds(x: i32, y: i32, width: i32, height: i32) -> Bounds<DevicePixels> {
    Bounds {
        origin: Point {
            x: DevicePixels(x),
            y: DevicePixels(y),
        },
        size: device_size(width, height),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn custom_surface(
    x: f32,
    width: f32,
    mask_width: f32,
    opacity: f32,
    surface: gpui::CustomSurface,
) -> gpui::PaintSurface {
    gpui::PaintSurface {
        order: 0,
        bounds: scaled_bounds(x, width),
        content_mask: ContentMask::new(scaled_bounds(x, mask_width)),
        transformation: TransformationMatrix::unit(),
        local_content_mask: ContentMask::default(),
        opacity,
        source: gpui::SurfaceSource::Custom(surface),
    }
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    feature = "test-support"
))]
#[test]
fn paths_and_surfaces_respect_rotated_clips() -> anyhow::Result<()> {
    use gpui::{
        AppContext, Context, IntoElement, Radians, Render, Styled, Window, canvas, point, px, size,
    };

    fn with_rotated_clip(
        window: &mut Window,
        x: f32,
        radius: f32,
        paint: impl FnOnce(&mut Window),
    ) {
        let matrix = TransformationMatrix::unit()
            .translate(point(ScaledPixels(x), ScaledPixels(32.)))
            .rotate(Radians(std::f32::consts::FRAC_PI_4));
        let square = Bounds::new(point(px(-16.), px(-16.)), size(px(32.), px(32.)));
        let mask = ContentMask::rounded(square, Corners::all(px(radius)));
        window.with_element_transformation(Some(matrix), |window| {
            window.with_content_mask(Some(mask), paint);
        });
    }

    fn paint_red_path(window: &mut Window) {
        let rect = Bounds::new(point(px(-32.), px(-32.)), size(px(64.), px(64.)));
        let mut path = gpui::PathBuilder::fill();
        path.move_to(rect.origin);
        path.line_to(rect.top_right());
        path.line_to(rect.bottom_right());
        path.line_to(rect.bottom_left());
        path.close();
        window.paint_path(path.build().expect("valid rectangle"), gpui::red());
    }

    fn with_scaled_clip(
        window: &mut Window,
        translation: [f32; 2],
        paint: impl FnOnce(&mut Window),
    ) {
        let matrix = TransformationMatrix {
            rotation_scale: [[1.5, 0.], [0., 1.5]],
            translation,
        };
        let mask = ContentMask::new(Bounds::new(Point::default(), size(px(11.), px(11.))));
        window.with_element_transformation(Some(matrix), |window| {
            window.with_content_mask(Some(mask), paint);
        });
    }

    struct ClippedContent;

    impl Render for ClippedContent {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            canvas(
                |_, _, _| {},
                |bounds, _, window, _| {
                    window.paint_quad(gpui::fill(bounds, gpui::blue()));
                    // Both fills extend beyond their identical 16.5 px clips.
                    with_scaled_clip(window, [0., 0.], paint_red_path);
                    with_scaled_clip(window, [64., 0.], |window| {
                        window.paint_quad(gpui::fill(bounds, gpui::red()));
                    });
                    with_scaled_clip(window, [128.75, 0.75], paint_red_path);
                    let outer = Bounds::new(point(px(0.), px(18.)), size(px(384.), px(46.)));
                    window.with_content_mask(Some(ContentMask::new(outer)), |window| {
                        for (x, radius) in [(32., 0.), (160., 12.)] {
                            with_rotated_clip(window, x, radius, paint_red_path);
                        }
                        for (x, radius) in [(96., 12.), (224., 0.)] {
                            with_rotated_clip(window, x, radius, |window| {
                                let surface = cleared_surface(
                                    wgpu::TextureFormat::Rgba8Unorm,
                                    wgpu::Color::GREEN,
                                    SurfaceFrames::default(),
                                );
                                window.paint_custom_surface(bounds, surface);
                            });
                        }
                        // Only the rectangular clip can be handled entirely by vertex clipping.
                        for (x, radius) in [(275., 0.), (339., 8.)] {
                            let matrix = TransformationMatrix {
                                rotation_scale: [[2., 0.], [0., 1.5]],
                                translation: [x, 20.],
                            };
                            let square = Bounds::new(Point::default(), size(px(16.), px(16.)));
                            let mask = ContentMask::rounded(square, Corners::all(px(radius)));
                            window.with_element_transformation(Some(matrix), |window| {
                                window.with_content_mask(Some(mask), paint_red_path);
                            });
                        }
                    });
                },
            )
            .size_full()
        }
    }

    // Exercise the WebGL2 texture decoder even on a device with storage buffers.
    // The second path uses a different mask, so its readback also checks the paint stride.
    for uses_texture_instance_data in [false, true] {
        let (context, target_format) = WgpuContext::new_headless()?;
        if !uses_texture_instance_data && context.uses_texture_instance_data() {
            continue;
        }
        let mut cx = gpui::TestAppContext::builder()
            .with_text_system(std::sync::Arc::new(
                crate::CosmicTextSystem::new_without_system_fonts("sans-serif"),
            ))
            .with_renderer_factory(move || {
                Ok(Some(Box::new(WgpuHeadlessRenderer::from_context(
                    context.clone(),
                    target_format,
                    uses_texture_instance_data,
                ))))
            })
            .build();
        let window =
            cx.open_headless_window(size(px(384.), px(64.)), |_, cx| cx.new(|_| ClippedContent))?;
        let platform_window = cx
            .platform()
            .window(window.into())
            .expect("test window is open");
        for scale in [1., 1.25, 2.] {
            platform_window.simulate_scale_factor_change(scale);
            cx.update_window(window.into(), |_, window, cx| window.draw(cx))?;
            let image = cx.capture_screenshot(window.into())?;
            let check = |x: u32, y: u32, color| {
                assert_pixel(
                    &image,
                    (x as f32 * scale) as u32,
                    (y as f32 * scale) as u32,
                    color,
                )
            };
            let green = [0, 255, 0, 255];
            for (x, color, tip) in [
                (32, RED, RED),
                (96, green, BLUE),
                (160, RED, BLUE),
                (224, green, green),
            ] {
                check(x, 32, color);
                check(x, 16, BLUE); // Above the outer window clip.
                // Inside the bounding box of the rotated square, outside the diamond.
                check(x + 15, 47, BLUE);
                // Near the lower tip of the diamond only the rounded mask cuts it off.
                check(x, 51, tip);
            }
            check(276, 21, RED);
            check(340, 21, BLUE);
            check(355, 32, RED);
            if scale == 1. {
                // The right edge, bottom edge and corner run through pixel centers.
                let edges = |x: u32| {
                    [(16, 8), (8, 16), (16, 16)].map(|(dx, y)| rgba_pixel(&image, x + dx, y))
                };
                assert_eq!(edges(64), [RED; 3]);
                assert_eq!(edges(0), edges(64));
                check(17, 8, BLUE);
                check(8, 17, BLUE);
                // The shifted clip ends at (145.25, 17.25), short of the next centers.
                check(145, 8, BLUE);
                check(136, 17, BLUE);
            }
            if scale == 1.25 {
                // The local left edge lands at 343.75, inside the outward-snapped window mask.
                assert_pixel(&image, 343, 40, BLUE);
                assert_pixel(&image, 344, 40, RED);
            }
        }
    }
    Ok(())
}

/// A custom surface draws in paint order between two quads, clipped to its
/// content mask, with an sRGB source re-encoded to its stored bytes, and its
/// producer renders only the visible part.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn headless_renderer_draws_custom_surface_in_order() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let frames = SurfaceFrames::default();
    let mut scene = Scene::default();
    scene.insert_primitive(solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red()));
    scene.insert_primitive(custom_surface(
        16.0,
        32.0,
        24.0,
        1.0,
        cleared_surface(
            wgpu::TextureFormat::Rgba8UnormSrgb,
            SURFACE_GREEN,
            frames.clone(),
        ),
    ));
    scene.insert_primitive(solid_quad(28.0, 0.0, 8.0, 32.0, gpui::blue()));
    scene.finish();

    let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
    assert_eq!(
        *frames.borrow(),
        [SurfaceFrameInfo {
            bounds: device_bounds(16, 0, 32, 32),
            visible: device_bounds(16, 0, 24, 32),
            size: device_size(24, 32),
        }]
    );
    assert_pixel(&image, 8, 16, RED);
    assert_pixel(&image, 20, 16, [0, 128, 0, 255]);
    assert_pixel(&image, 32, 16, BLUE);
    assert_pixel(&image, 38, 16, [0, 128, 0, 255]);
    assert_pixel(&image, 44, 16, BLACK);
    renderer.check_gpu_errors()
}

/// Submit a copy inside the observer so a callback before composition would
/// capture stale pixels. Only the test's later read_image waits on the GPU.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn copy_presented_frame(frame: crate::WgpuPresentedFrame<'_>) -> OffscreenRenderTarget {
    assert!(
        frame
            .texture
            .usage()
            .contains(wgpu::TextureUsages::COPY_SRC)
    );
    let size = frame.texture.size();
    let texture = create_surface_texture(
        frame.device,
        device_size(size.width as i32, size.height as i32),
        frame.texture.format(),
        wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let mut encoder = frame.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_texture(frame.texture.as_image_copy(), texture.as_image_copy(), size);
    frame.queue.submit([encoder.finish()]);
    let view = texture.create_view(&Default::default());
    OffscreenRenderTarget { texture, view }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn read_copy(
    core: &WgpuRendererCore,
    target: &OffscreenRenderTarget,
) -> anyhow::Result<gpui::BgraImage> {
    let pixels = core.read_render_target(target)?;
    gpui::BgraImage::from_bgra(pixels.width, pixels.height, pixels.bytes)
}

/// A marker before the producer sees its request and the quad above it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn frame_observer_copies_the_submitted_composition() -> anyhow::Result<()> {
    use std::{cell::RefCell, rc::Rc};

    let mut renderer = WgpuHeadlessRenderer::new()?;
    let frames = SurfaceFrames::default();
    let copied = Rc::new(RefCell::new(None));
    let observer = crate::WgpuFrameObserver::new(
        {
            let frames = frames.clone();
            move || !frames.borrow().is_empty()
        },
        {
            let copied = copied.clone();
            move |frame, _| {
                assert!(copied.replace(Some(copy_presented_frame(frame))).is_none());
            }
        },
    );
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(0.0, 1.0, 1.0, 1.0, observer));
    scene.insert_primitive(custom_surface(
        0.0,
        24.0,
        24.0,
        1.0,
        cleared_surface(
            wgpu::TextureFormat::Rgba8UnormSrgb,
            SURFACE_GREEN,
            frames.clone(),
        ),
    ));
    scene.insert_primitive(solid_quad(8.0, 4.0, 10.0, 6.0, gpui::blue()));
    scene.finish();

    let size = device_size(29, 21);
    let image = renderer.render_scene_to_image(&scene, size)?;
    let direct = copied.take().expect("marker received the headless frame");
    assert_eq!(read_copy(&renderer.core, &direct)?, image);
    assert_pixel(&image, 2, 8, [0, 128, 0, 255]);
    assert_pixel(&image, 14, 8, BLUE);
    assert_pixel(&image, 14, 16, [0, 128, 0, 255]);
    assert!(renderer.core.frame_copy.is_none());
    assert_eq!(renderer.core.resources.surface_params.len(), 1);

    // As on WebGL, the display can be rendered into but cannot be copied.
    // Sample it separately to compare the displayed and observed pixels.
    for size in [size, device_size(37, 25)] {
        frames.borrow_mut().clear();
        let device = &renderer.core.resources.device;
        let display = create_surface_texture(
            device,
            size,
            renderer.core.target_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let clear = wgpu::Color {
            r: 0.25,
            g: 0.125,
            b: 0.0,
            a: 0.5,
        };
        renderer
            .core
            .render_frame(&scene, &display, size, clear, None)?;
        let observed = copied
            .take()
            .expect("marker received the intermediate frame");
        let observed = read_copy(&renderer.core, &observed)?;
        assert_eq!(observed.size(), size);
        assert_pixel(&observed, 14, 8, BLUE);
        assert_pixel(&observed, 14, 16, [0, 128, 0, 255]);
        assert_pixel(&observed, 26, 8, [64, 32, 0, 128]);

        let device = &renderer.core.resources.device;
        let displayed = renderer.core.create_render_target(size)?;
        let mut encoder = device.create_command_encoder(&Default::default());
        wgpu::util::TextureBlitter::new(device, renderer.core.target_format).copy(
            device,
            &mut encoder,
            &display,
            &displayed.view,
        );
        renderer.core.resources.queue.submit([encoder.finish()]);
        assert_eq!(read_copy(&renderer.core, &displayed)?, observed);
    }
    renderer.check_gpu_errors()
}

/// Markers on either side of a producer see the bindings of this draw, even
/// when the same scene is submitted again after clipping or a producer error.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn frame_observers_report_only_bound_surfaces_on_each_draw() -> anyhow::Result<()> {
    use std::{cell::Cell, rc::Rc};

    let mut renderer = WgpuHeadlessRenderer::new()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let stable = cleared_surface(format, wgpu::Color::BLUE, SurfaceFrames::default());
    let mut attempts = 0;
    let producer = crate::WgpuSurfaceProducer::new(move |frame| {
        attempts += 1;
        let usage = match attempts {
            // The view is sampleable but clearing it fails validation.
            2 => wgpu::TextureUsages::TEXTURE_BINDING,
            3 => return None,
            _ => wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        };
        let view = create_surface_texture(frame.device, frame.size, format, usage)
            .create_view(&Default::default());
        clear_view(frame.encoder, &view, wgpu::Color::GREEN);
        Some(crate::WgpuSurfaceTexture { view, format })
    });
    let before = Rc::new(Cell::new(None));
    let after = Rc::new(Cell::new(None));
    let record = |result: Rc<Cell<Option<bool>>>| {
        let stable = stable.clone();
        let producer = producer.clone();
        move |surfaces: crate::WgpuPresentedSurfaces<'_>| {
            assert!(surfaces.contains(&stable));
            assert!(result.replace(Some(surfaces.contains(&producer))).is_none());
        }
    };
    let pixels = crate::WgpuFrameObserver::new(|| true, {
        let record = record(before.clone());
        move |_, surfaces| record(surfaces)
    });
    let present = crate::WgpuFrameObserver::on_present(record(after.clone()));
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(0.0, 16.0, 16.0, 1.0, pixels));
    scene.insert_primitive(custom_surface(0.0, 8.0, 8.0, 1.0, stable));
    scene.insert_primitive(custom_surface(8.0, 8.0, 8.0, 1.0, producer));
    scene.insert_primitive(custom_surface(0.0, 16.0, 16.0, 1.0, present));
    scene.finish();

    // The narrow viewport clips the second producer without calling it.
    for (width, bound) in [(16, true), (8, false), (16, false), (16, false), (16, true)] {
        let image = renderer.render_scene_to_image(&scene, device_size(width, 8))?;
        assert_eq!(before.take(), Some(bound));
        assert_eq!(after.take(), Some(bound));
        assert_pixel(&image, 4, 4, BLUE);
        if width == 16 {
            assert_pixel(&image, 12, 4, if bound { [0, 255, 0, 255] } else { BLACK });
        }
    }
    renderer.check_gpu_errors()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn frame_observer_quantizes_float_drawables_to_display_bytes() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let format = wgpu::TextureFormat::Rgba16Float;
    renderer
        .core
        .rebuild_pipelines(format, wgpu::CompositeAlphaMode::PreMultiplied);
    let copied = std::rc::Rc::new(std::cell::RefCell::new(None));
    let observer = crate::WgpuFrameObserver::new(|| true, {
        let copied = copied.clone();
        move |frame, _| {
            assert_eq!(frame.texture.format(), wgpu::TextureFormat::Rgba8Unorm);
            copied.replace(Some(copy_presented_frame(frame)));
        }
    });
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(0.0, 1.0, 1.0, 1.0, observer));
    scene.finish();
    let size = device_size(13, 7);
    let display = create_surface_texture(
        &renderer.core.resources.device,
        size,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    )
    .create_view(&Default::default());
    let clear = wgpu::Color {
        r: 0.25,
        g: 0.125,
        b: 0.0,
        a: 0.5,
    };
    renderer
        .core
        .render_frame(&scene, &display, size, clear, None)?;
    let observed = copied.take().expect("marker received the converted frame");
    assert_pixel(
        &read_copy(&renderer.core, &observed)?,
        8,
        3,
        [64, 32, 0, 128],
    );
    renderer.check_gpu_errors()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn frame_observer_skips_unrequested_pixels_and_clipped_markers() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let event = crate::WgpuFrameObserver::on_present({
        let calls = calls.clone();
        move |_| calls.set(calls.get() + 1)
    });
    let idle = crate::WgpuFrameObserver::new(|| false, |_, _| panic!("unexpected readback"));
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(0.0, 1.0, 1.0, 1.0, idle));
    scene.insert_primitive(custom_surface(1.0, 1.0, 1.0, 1.0, event.clone()));
    scene.insert_primitive(custom_surface(32.0, 1.0, 1.0, 1.0, event));
    scene.finish();
    let size = device_size(21, 13);
    let display = create_surface_texture(
        &renderer.core.resources.device,
        size,
        renderer.core.target_format,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
    .create_view(&Default::default());
    renderer
        .core
        .render_frame(&scene, &display, size, wgpu::Color::BLACK, None)?;
    assert_eq!(calls.get(), 1);
    assert!(renderer.core.frame_copy.is_none());
    assert!(renderer.core.resources.surface_params.is_empty());
    renderer.check_gpu_errors()
}

/// A surface's texels are premultiplied: a half-transparent green texel at
/// half opacity covers a quarter of what is under it, for sRGB and non-sRGB
/// views and for both of the target's alpha modes.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn headless_renderer_blends_translucent_custom_surfaces() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    // Straight full green at alpha 128/255, premultiplied: in sRGB-encoded
    // space for the non-sRGB view, in linear space for the sRGB one (where full
    // green is the same in both).
    let alpha = 128.0 / 255.0;
    let premultiplied_green = wgpu::Color {
        r: 0.0,
        g: alpha,
        b: 0.0,
        a: alpha,
    };
    for alpha_mode in [
        wgpu::CompositeAlphaMode::Opaque,
        wgpu::CompositeAlphaMode::PreMultiplied,
    ] {
        renderer
            .core
            .rebuild_pipelines(renderer.core.target_format, alpha_mode);
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ] {
            let mut scene = Scene::default();
            scene.insert_primitive(solid_quad(0.0, 0.0, 64.0, 32.0, gpui::red()));
            scene.insert_primitive(custom_surface(
                16.0,
                32.0,
                32.0,
                0.5,
                cleared_surface(format, premultiplied_green, SurfaceFrames::default()),
            ));
            scene.finish();

            let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
            assert_pixel(&image, 8, 16, RED);
            let actual = rgba_pixel(&image, 32, 16);
            assert!(
                actual
                    .iter()
                    .zip([191, 64, 0, 255])
                    .all(|(actual, expected)| actual.abs_diff(expected) <= 3),
                "{format:?} surface in {alpha_mode:?} mode drew {actual:?}"
            );
        }
    }
    renderer.check_gpu_errors()
}

/// A producer whose commands fail validation loses only its surface: GPUI's
/// frames keep drawing without errors, and the producer stops being called.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn headless_renderer_isolates_failing_custom_surface() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let producer = {
        let calls = calls.clone();
        crate::WgpuSurfaceProducer::new(move |frame| {
            calls.set(calls.get() + 1);
            // Rendering to a texture without RENDER_ATTACHMENT usage is invalid.
            let view = create_surface_texture(
                frame.device,
                frame.size,
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&wgpu::TextureViewDescriptor::default());
            clear_view(frame.encoder, &view, SURFACE_GREEN);
            Some(crate::WgpuSurfaceTexture {
                view,
                format: wgpu::TextureFormat::Rgba8Unorm,
            })
        })
    };
    let mut scene = Scene::default();
    scene.insert_primitive(solid_quad(0.0, 0.0, 64.0, 32.0, gpui::red()));
    scene.insert_primitive(custom_surface(16.0, 32.0, 32.0, 1.0, producer));
    scene.insert_primitive(solid_quad(56.0, 0.0, 8.0, 32.0, gpui::blue()));
    scene.finish();

    for _ in 0..12 {
        let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        assert_pixel(&image, 8, 16, RED);
        assert_pixel(&image, 32, 16, RED);
        assert_pixel(&image, 60, 16, BLUE);
    }
    renderer.check_gpu_errors()?;
    assert_eq!(calls.get(), 3);
    Ok(())
}

/// Views GPUI cannot bind, whether it rejects them up front or only bind
/// group creation does, disable only their own surfaces.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn headless_renderer_isolates_unbindable_custom_surface_views() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let unbindable_producer =
        |calls: std::rc::Rc<std::cell::Cell<u32>>,
         usage: wgpu::TextureUsages,
         dimension: wgpu::TextureViewDimension| {
            crate::WgpuSurfaceProducer::new(move |frame| {
                calls.set(calls.get() + 1);
                let view = create_surface_texture(
                    frame.device,
                    frame.size,
                    wgpu::TextureFormat::Rgba8Unorm,
                    usage,
                )
                .create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(dimension),
                    ..Default::default()
                });
                Some(crate::WgpuSurfaceTexture {
                    view,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                })
            })
        };
    let unsampleable_calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let array_view_calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let working_frames = SurfaceFrames::default();
    let mut scene = Scene::default();
    scene.insert_primitive(solid_quad(0.0, 0.0, 64.0, 32.0, gpui::red()));
    scene.insert_primitive(custom_surface(
        0.0,
        16.0,
        16.0,
        1.0,
        unbindable_producer(
            unsampleable_calls.clone(),
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            wgpu::TextureViewDimension::D2,
        ),
    ));
    scene.insert_primitive(custom_surface(
        16.0,
        16.0,
        16.0,
        1.0,
        unbindable_producer(
            array_view_calls.clone(),
            wgpu::TextureUsages::TEXTURE_BINDING,
            wgpu::TextureViewDimension::D2Array,
        ),
    ));
    scene.insert_primitive(custom_surface(
        32.0,
        16.0,
        16.0,
        1.0,
        cleared_surface(
            wgpu::TextureFormat::Rgba8UnormSrgb,
            SURFACE_GREEN,
            working_frames.clone(),
        ),
    ));
    scene.finish();

    for _ in 0..6 {
        let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        assert_pixel(&image, 8, 16, RED);
        assert_pixel(&image, 24, 16, RED);
        assert_pixel(&image, 40, 16, [0, 128, 0, 255]);
        assert_pixel(&image, 56, 16, RED);
    }
    renderer.check_gpu_errors()?;
    assert_eq!(unsampleable_calls.get(), 3);
    assert_eq!(array_view_calls.get(), 3);
    assert_eq!(working_frames.borrow().len(), 6);
    Ok(())
}

/// A producer disabled on one device is called again once the renderer's
/// device is replaced.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn custom_surface_producer_retries_on_a_new_device() -> anyhow::Result<()> {
    use anyhow::Context as _;

    let renderer = WgpuHeadlessRenderer::new()?;
    let (other_device, other_queue) = gpui::block_on(
        renderer
            .context
            .adapter
            .request_device(&wgpu::DeviceDescriptor::default()),
    )?;
    let other_device = Arc::new(other_device);
    let other_queue = Arc::new(other_queue);
    let devices = [
        (
            &renderer.core.resources.device,
            &renderer.core.resources.queue,
        ),
        (&other_device, &other_queue),
    ];
    let calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let surface = {
        let calls = calls.clone();
        // A texture without TEXTURE_BINDING usage cannot be sampled.
        crate::WgpuSurfaceProducer::new(move |frame| {
            calls.set(calls.get() + 1);
            let view = create_surface_texture(
                frame.device,
                frame.size,
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
            .create_view(&wgpu::TextureViewDescriptor::default());
            Some(crate::WgpuSurfaceTexture {
                view,
                format: wgpu::TextureFormat::Rgba8Unorm,
            })
        })
    };
    let producer = surface
        .downcast_ref::<crate::WgpuSurfaceProducer>()
        .context("custom surface is not a wgpu producer")?;
    let target = crate::wgpu_surface::surface_target(
        scaled_bounds(0.0, 8.0),
        scaled_bounds(0.0, 8.0),
        device_size(8, 32),
    )
    .context("surface should be visible")?;

    let backend = renderer.core.adapter_info.backend;
    for (device, queue) in devices {
        for _ in 0..5 {
            assert!(
                producer
                    .produce(device, queue, backend, &target, |_| ())
                    .is_none()
            );
        }
    }
    assert_eq!(calls.get(), 6);
    Ok(())
}

#[test]
fn surface_target_clips_to_the_mask_and_viewport() {
    let scaled = |x: f32, y: f32, width: f32, height: f32| Bounds {
        origin: Point {
            x: ScaledPixels(x),
            y: ScaledPixels(y),
        },
        size: Size {
            width: ScaledPixels(width),
            height: ScaledPixels(height),
        },
    };
    let device = |x: i32, y: i32, width: i32, height: i32| Bounds {
        origin: Point {
            x: DevicePixels(x),
            y: DevicePixels(y),
        },
        size: Size {
            width: DevicePixels(width),
            height: DevicePixels(height),
        },
    };
    let size = |width: i32, height: i32| Size {
        width: DevicePixels(width),
        height: DevicePixels(height),
    };

    assert_eq!(
        crate::wgpu_surface::surface_target(
            scaled(0.5, 0.25, 10.0, 10.0),
            scaled(0.0, 0.0, 100.0, 100.0),
            size(64, 64),
        ),
        Some(crate::wgpu_surface::SurfaceTarget {
            bounds: device(0, 0, 11, 11),
            visible: device(0, 0, 11, 11),
            size: size(11, 11)
        })
    );
    assert_eq!(
        crate::wgpu_surface::surface_target(
            scaled(-10.0, 0.0, 300.0, 50.0),
            scaled(0.0, 0.0, 200.0, 100.0),
            size(150, 40),
        ),
        Some(crate::wgpu_surface::SurfaceTarget {
            bounds: device(-10, 0, 300, 50),
            visible: device(0, 0, 150, 40),
            size: size(150, 40)
        })
    );
    assert_eq!(
        crate::wgpu_surface::surface_target(
            scaled(0.0, 0.0, 10.0, 10.0),
            scaled(20.0, 0.0, 10.0, 10.0),
            size(64, 64),
        ),
        None
    );
    assert_eq!(
        crate::wgpu_surface::surface_target(
            scaled(70.0, 0.0, 10.0, 10.0),
            scaled(0.0, 0.0, 100.0, 100.0),
            size(64, 64),
        ),
        None
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn custom_surface_preserves_pixels_and_filters_only_when_scaled() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let producer = crate::WgpuSurfaceProducer::new(|frame| {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = create_surface_texture(
            frame.device,
            device_size(2, 1),
            format,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        frame.queue.write_texture(
            texture.as_image_copy(),
            &[255, 0, 0, 255, 0, 0, 255, 255],
            wgpu::TexelCopyBufferLayout::default(),
            texture.size(),
        );
        Some(crate::WgpuSurfaceTexture {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            format,
        })
    });
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(1.0, 2.0, 2.0, 1.0, producer.clone()));
    scene.insert_primitive(custom_surface(4.0, 3.0, 3.0, 1.0, producer));
    scene.finish();

    let image = renderer.render_scene_to_image(&scene, device_size(7, 1))?;
    assert_eq!(rgba_pixel(&image, 1, 0), RED);
    assert_eq!(rgba_pixel(&image, 2, 0), BLUE);
    assert_pixel(&image, 5, 0, [128, 0, 128, 255]);
    renderer.check_gpu_errors()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod overlay;
