//! AppKit's backing layer doubles as the wgpu presentation surface.

use anyhow::Result;
use gpui::{DevicePixels, GpuSpecs, RequestFrameOptions, Scene, Size, size};
use gpui_renderer_wgpu::{GpuContext, WgpuAtlas, WgpuRenderer, WgpuSurfaceConfig};
use objc2::rc::Retained;
use objc2_quartz_core::{CAAutoresizingMask, CAMetalLayer};
use std::rc::Rc;

pub(super) type Context = GpuContext;

pub(super) struct Renderer {
    // Drop the surface before releasing the backing layer it borrows.
    gpu: WgpuRenderer,
    layer: Retained<CAMetalLayer>,
    retry: Option<Retry>,
    #[cfg(any(test, feature = "test-support"))]
    capture_needs_redraw: bool,
}

enum Retry {
    Present,
    Redraw,
}

pub(super) fn new_renderer(
    context: Context,
    transparent: bool,
    use_display_p3: bool,
) -> Result<Renderer> {
    let layer = CAMetalLayer::new();
    layer.setNeedsDisplayOnBoundsChange(true);
    layer.setAutoresizingMask(
        CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
    );
    // AppKit requests the layer during view creation. The view's backing
    // scale and pixel dimensions become available once it joins the window.
    let config = WgpuSurfaceConfig {
        size: size(DevicePixels(1), DevicePixels(1)),
        transparent,
        preferred_present_mode: None,
    };
    // SAFETY: The renderer retains this CAMetalLayer for the surface's entire
    // lifetime. AppKit creates, uses and destroys it on the main thread.
    let gpu = unsafe {
        WgpuRenderer::new_from_layer(
            context,
            Retained::as_ptr(&layer).cast_mut().cast(),
            config,
            use_display_p3,
        )?
    };
    Ok(Renderer {
        gpu,
        layer,
        retry: None,
        #[cfg(any(test, feature = "test-support"))]
        capture_needs_redraw: false,
    })
}

impl Renderer {
    pub(super) fn layer(&self) -> Option<&CAMetalLayer> {
        Some(&self.layer)
    }

    pub(super) fn layer_ptr(&self) -> *mut CAMetalLayer {
        Retained::as_ptr(&self.layer).cast_mut()
    }

    pub(super) fn presents_with_transaction(&self) -> bool {
        self.layer.presentsWithTransaction()
    }

    pub(super) fn set_presents_with_transaction(&mut self, enabled: bool) {
        self.layer.setPresentsWithTransaction(enabled);
    }

    pub(super) fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        self.gpu.update_drawable_size(size);
    }

    pub(super) fn update_transparency(&mut self, transparent: bool) {
        self.gpu.update_transparency(transparent);
    }

    pub(super) fn sprite_atlas(&self) -> &Rc<WgpuAtlas> {
        self.gpu.sprite_atlas()
    }

    pub(super) fn gpu_specs(&self) -> Option<GpuSpecs> {
        let mut specs = self.gpu.gpu_specs()?;
        // The backing layer uses the system Metal driver. Its version ships with macOS.
        specs.driver_name = "Metal".into();
        specs.driver_info = objc2_foundation::NSProcessInfo::processInfo()
            .operatingSystemVersionString()
            .to_string();
        Some(specs)
    }

    pub(super) fn device_lost(&self) -> bool {
        self.gpu.device_lost()
    }

    pub(super) fn recover(&mut self) -> Result<()> {
        let layer = self.layer_ptr();
        // SAFETY: This is the same retained layer as in new_renderer, and
        // recovery runs on the window's foreground executor.
        unsafe { self.gpu.recover_from_layer(layer.cast())? };
        self.retry = Some(Retry::Redraw);
        #[cfg(any(test, feature = "test-support"))]
        {
            self.capture_needs_redraw = true;
        }
        Ok(())
    }

    pub(super) fn take_frame_options(&mut self) -> RequestFrameOptions {
        let retry = self.retry.take();
        RequestFrameOptions {
            require_presentation: retry.is_some(),
            force_render: matches!(retry, Some(Retry::Redraw)),
            ..Default::default()
        }
    }

    pub(super) fn draw(&mut self, scene: &Scene) -> bool {
        // An input or AppKit transaction can present before the next display
        // link tick. Never replay stale atlas entries while awaiting a redraw.
        if matches!(self.retry, Some(Retry::Redraw)) {
            return false;
        }
        let presented = self.gpu.draw(scene);
        self.retry = if self.gpu.needs_redraw() {
            Some(Retry::Redraw)
        } else {
            (!presented).then_some(Retry::Present)
        };
        #[cfg(any(test, feature = "test-support"))]
        {
            self.capture_needs_redraw = matches!(self.retry, Some(Retry::Redraw))
                || (self.capture_needs_redraw && !presented);
        }
        presented
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn render_to_image(
        &mut self,
        scene: &Scene,
        background: gpui::WindowBackgroundAppearance,
    ) -> Result<gpui::BgraImage> {
        // Requesting a fresh frame does not replace the window's last scene.
        anyhow::ensure!(!self.capture_needs_redraw, "waiting for a fresh scene");
        self.gpu.render_to_image(scene, background)
    }

    pub(super) fn destroy(&mut self) {
        self.gpu.destroy();
    }
}
