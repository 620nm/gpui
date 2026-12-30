//! The layer renderer must run on the process main thread, outside libtest's worker pool.

#[cfg(target_os = "macos")]
#[path = "../src/wgpu.rs"]
mod wgpu;

fn main() {
    #[cfg(target_os = "macos")]
    {
        objc2::MainThreadMarker::new().expect("Metal layer test requires the main thread");
        objc2::rc::autoreleasepool(|_| recovery_requires_a_fresh_scene())
            .expect("Metal layer recovery");
    }
}

#[cfg(target_os = "macos")]
fn recovery_requires_a_fresh_scene() -> anyhow::Result<()> {
    use gpui::{DevicePixels, Scene, size};
    use std::rc::Rc;

    let context = wgpu::Context::default();
    let mut renderer = wgpu::new_renderer(context.clone(), false, false)?;
    let layer = renderer.layer_ptr();
    let atlas = Rc::clone(renderer.sprite_atlas());
    let scene = Scene::default();
    let background = gpui::WindowBackgroundAppearance::Transparent;
    renderer.update_drawable_size(size(DevicePixels(96), DevicePixels(64)));
    renderer.update_transparency(true);
    renderer.set_presents_with_transaction(true);
    assert!(renderer.presents_with_transaction());
    assert!(renderer.draw(&scene));
    renderer.set_presents_with_transaction(false);
    assert!(!renderer.take_frame_options().require_presentation);

    // Release GPU resources to exercise a missed presentation without resetting the system GPU.
    renderer.destroy();
    assert!(renderer.gpu_specs().is_none());
    assert!(!renderer.draw(&scene));
    let retry = renderer.take_frame_options();
    assert!(retry.require_presentation);
    assert!(!retry.force_render);

    renderer.update_drawable_size(size(DevicePixels(43), DevicePixels(27)));
    context.borrow_mut().take();
    renderer.recover()?;
    assert!(!renderer.device_lost());
    assert_eq!(renderer.layer_ptr(), layer);
    assert!(!renderer.layer().expect("backing layer").isOpaque());
    assert!(Rc::ptr_eq(renderer.sprite_atlas(), &atlas));

    // An input-triggered presentation can race the display link's first refresh.
    assert!(!renderer.draw(&scene));
    assert!(renderer.render_to_image(&scene, background).is_err());
    let refresh = renderer.take_frame_options();
    assert!(refresh.require_presentation);
    assert!(refresh.force_render);
    assert!(renderer.render_to_image(&scene, background).is_err());
    let rebuilt = Scene::default();
    assert!(renderer.draw(&rebuilt));
    assert!(!renderer.take_frame_options().require_presentation);
    assert_eq!(
        renderer.render_to_image(&rebuilt, background)?.size(),
        size(DevicePixels(43), DevicePixels(27))
    );
    Ok(())
}
