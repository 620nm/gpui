use std::{sync::Arc, time::Instant};

use anyhow::{Context as _, Result};
use gpui::{DevicePixels, GpuSpecs, PlatformAtlas, Scene, Size, WindowBackgroundAppearance};
use gpui_renderer_wgpu::{GpuContext, WgpuRenderer, WgpuSurfaceConfig};
use raw_window_handle as rwh;

use crate::{FontRenderingParams, HWND, SafeHwnd};

#[derive(Clone, Default)]
pub(crate) struct GraphicsSession {
    context: GpuContext,
}

impl GraphicsSession {
    pub(crate) fn new(_disable_direct_composition: bool) -> Result<Self> {
        Ok(Self::default())
    }

    pub(crate) fn uses_direct_composition(&self) -> bool {
        false
    }

    // wgpu detects device loss on the window thread and recovers against the
    // shared context there. The vsync thread owns no graphics resources.
    pub(crate) fn device_monitor(
        &self,
        _on_recovered: impl Fn(&Self) + Send + 'static,
    ) -> fn() -> Result<()> {
        || Ok(())
    }

    pub(crate) fn create_renderer(
        &self,
        hwnd: HWND,
        size: Size<DevicePixels>,
        font_params: &FontRenderingParams,
    ) -> Result<GraphicsRenderer> {
        let window = SurfaceWindow(hwnd.into());
        let mut renderer = WgpuRenderer::new(
            self.context.clone(),
            &window,
            WgpuSurfaceConfig {
                size,
                transparent: false,
                preferred_present_mode: None,
            },
            None,
        )
        .context("creating the Windows wgpu renderer")?;
        // DirectWrite produces RGB coverage while WgpuAtlas uploads BGRA.
        // Fold that channel swap into the shader's panel-layout selection.
        renderer.set_subpixel_layout(!font_params.is_bgr);
        Ok(GraphicsRenderer {
            renderer,
            window,
            retry: None,
        })
    }
}

// The surface borrows the native window until WM_DESTROY. The display handle
// is process-wide and does not reference the HWND.
#[derive(Debug, Clone)]
struct SurfaceWindow(SafeHwnd);

impl rwh::HasWindowHandle for SurfaceWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        crate::window::window_handle(&self.0)
    }
}

impl rwh::HasDisplayHandle for SurfaceWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::windows())
    }
}

pub(crate) struct GraphicsRenderer {
    renderer: WgpuRenderer,
    window: SurfaceWindow,
    retry: Option<Retry>,
}

enum Retry {
    Present,
    RecoverAt(Instant),
}

impl GraphicsRenderer {
    pub(crate) fn resize(&mut self, size: Size<DevicePixels>) {
        self.renderer.update_drawable_size(size);
    }

    pub(crate) fn needs_present(&self) -> bool {
        match self.retry {
            Some(Retry::Present) => true,
            Some(Retry::RecoverAt(at)) => Instant::now() >= at,
            None => false,
        }
    }

    /// Only a new atlas requires rebuilding the scene. A missed presentation
    /// can replay the current scene on the next vsync.
    pub(crate) fn draw_needs_refresh(
        &mut self,
        scene: &Scene,
        background: WindowBackgroundAppearance,
    ) -> bool {
        if self.renderer.device_lost() {
            let now = Instant::now();
            let Some(Retry::RecoverAt(at)) = self.retry else {
                self.retry = Some(Retry::RecoverAt(now + WgpuRenderer::RECOVERY_DELAY));
                return false;
            };
            if now < at {
                return false;
            }
            if let Err(error) = self.renderer.recover(&self.window) {
                log::warn!("GPU recovery failed, will retry: {error:#}");
                self.retry = Some(Retry::RecoverAt(
                    Instant::now() + WgpuRenderer::RECOVERY_DELAY,
                ));
                return false;
            }
            self.retry = None;
            return true;
        }
        self.renderer
            .update_transparency(background != WindowBackgroundAppearance::Opaque);
        self.retry = (!self.renderer.draw(scene)).then_some(Retry::Present);
        self.renderer.needs_redraw()
    }

    #[cfg(feature = "test-support")]
    pub(crate) fn render_to_image(
        &mut self,
        scene: &Scene,
        background: WindowBackgroundAppearance,
    ) -> Result<image::RgbaImage> {
        self.renderer
            .update_transparency(background != WindowBackgroundAppearance::Opaque);
        self.renderer.render_to_image(scene)
    }

    pub(crate) fn destroy(&mut self) {
        self.renderer.destroy();
    }

    pub(crate) fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.renderer.sprite_atlas().clone()
    }

    pub(crate) fn gpu_specs(&self) -> Result<GpuSpecs> {
        self.renderer.gpu_specs().context("wgpu device released")
    }

    pub(crate) fn supports_dual_source_blending(&self) -> bool {
        self.renderer.supports_dual_source_blending()
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui::size;
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP,
        },
        core::w,
    };

    #[test]
    #[ignore = "requires a Windows desktop with hardware acceleration"]
    fn windowed_renderer_recovers_and_captures_at_the_new_size() -> Result<()> {
        // SAFETY: STATIC is a predefined window class. No user data is passed.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                96,
                64,
                None,
                None,
                None,
                None,
            )?
        };
        let _close = gpui_util::defer(|| {
            // SAFETY: The renderer drops before this guard on the creating thread.
            unsafe { DestroyWindow(hwnd) }.expect("destroy test window");
        });
        let graphics = GraphicsSession::new(false)?;
        let mut window = graphics.create_renderer(
            hwnd,
            size(DevicePixels(96), DevicePixels(64)),
            crate::system_font_rendering_params(),
        )?;
        let scene = Scene::default();
        let background = WindowBackgroundAppearance::Opaque;
        assert_eq!(
            window.render_to_image(&scene, background)?.dimensions(),
            (96, 64)
        );

        assert!(!window.draw_needs_refresh(&scene, background));
        assert!(!window.needs_present());

        // Missing the surface requires another presentation, not a new scene.
        window.renderer.unconfigure_surface();
        assert!(!window.draw_needs_refresh(&scene, background));
        assert!(window.needs_present());

        // Exercise the new-device path without resetting the system GPU.
        window.resize(size(DevicePixels(43), DevicePixels(27)));
        graphics.context.borrow_mut().take();
        window.renderer.recover(&window.window)?;
        assert_eq!(
            window.render_to_image(&scene, background)?.dimensions(),
            (43, 27)
        );
        window.destroy();
        assert!(window.render_to_image(&scene, background).is_err());
        Ok(())
    }
}
