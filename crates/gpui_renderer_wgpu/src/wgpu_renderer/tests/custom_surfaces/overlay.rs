use super::*;

/// Display-only paint runs after the last pixel copy, including when the
/// destination is render-only. The marker can occur before the capture.
#[test]
fn display_overlay_follows_frame_copies_on_both_targets() -> anyhow::Result<()> {
    use std::{cell::RefCell, rc::Rc};

    let mut renderer = WgpuHeadlessRenderer::new()?;
    let format = renderer.core.target_format;
    let copied = Rc::new(RefCell::new(None));
    let overlay = crate::WgpuFrameObserver::after_frame(move |device, queue, view, target| {
        assert_eq!(target, format);
        let mut encoder = device.create_command_encoder(&Default::default());
        clear_view(&mut encoder, view, wgpu::Color::WHITE);
        queue.submit([encoder.finish()]);
    });
    let capture = crate::WgpuFrameObserver::new(|| true, {
        let copied = copied.clone();
        move |frame, _| {
            assert!(copied.replace(Some(copy_presented_frame(frame))).is_none());
        }
    });
    let mut scene = Scene::default();
    scene.insert_primitive(custom_surface(0.0, 1.0, 1.0, 1.0, overlay));
    scene.insert_primitive(custom_surface(1.0, 1.0, 1.0, 1.0, capture));
    scene.insert_primitive(solid_quad(0.0, 0.0, 8.0, 8.0, gpui::blue()));
    scene.finish();

    let size = device_size(12, 9);
    let display = renderer.render_scene_to_image(&scene, size)?;
    assert_pixel(&display, 3, 3, [255; 4]);
    let pixels = copied.take().expect("direct capture");
    assert_pixel(&read_copy(&renderer.core, &pixels)?, 3, 3, BLUE);
    assert!(renderer.core.frame_copy.is_none());

    let view = create_surface_texture(
        &renderer.core.resources.device,
        size,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    )
    .create_view(&Default::default());
    renderer
        .core
        .render_frame(&scene, &view, size, wgpu::Color::BLACK, None)?;
    let pixels = copied.take().expect("intermediate capture");
    assert_pixel(&read_copy(&renderer.core, &pixels)?, 3, 3, BLUE);
    let device = &renderer.core.resources.device;
    let displayed = renderer.core.create_render_target(size)?;
    let mut encoder = device.create_command_encoder(&Default::default());
    wgpu::util::TextureBlitter::new(device, format).copy(
        device,
        &mut encoder,
        &view,
        &displayed.view,
    );
    renderer.core.resources.queue.submit([encoder.finish()]);
    assert_pixel(&read_copy(&renderer.core, &displayed)?, 3, 3, [255; 4]);
    renderer.check_gpu_errors()
}
