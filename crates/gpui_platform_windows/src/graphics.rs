use std::rc::Rc;

use anyhow::Result;
use gpui::{DevicePixels, GpuSpecs, PlatformAtlas, Scene, Size, WindowBackgroundAppearance};
use windows::Win32::Foundation::HWND;

pub(crate) const WINDOWING_REQUIRES_RENDERER: &str =
    "Windows windowing requires the `d3d11` or `wgpu` feature";

#[cfg(feature = "wgpu")]
mod wgpu;

cfg_select! {
    feature = "wgpu" => {
        pub(crate) use wgpu::GraphicsSession;
        use wgpu::GraphicsRenderer as NativeRenderer;
    }
    feature = "d3d11" => {
        pub(crate) use gpui_renderer_d3d11::D3D11Session as GraphicsSession;
        use gpui_renderer_d3d11::D3D11Renderer as NativeRenderer;
    }
    _ => {
        #[derive(Clone)]
        pub(crate) enum GraphicsSession {}
    }
}

#[cfg(not(any(feature = "d3d11", feature = "wgpu")))]
impl GraphicsSession {
    pub(crate) fn new(_disable_direct_composition: bool) -> Result<Self> {
        anyhow::bail!(WINDOWING_REQUIRES_RENDERER)
    }

    pub(crate) fn device_monitor(
        &self,
        _on_recovered: impl Fn(&Self) + Send + 'static,
    ) -> fn() -> Result<()> {
        match *self {}
    }

    fn uses_direct_composition(&self) -> bool {
        match *self {}
    }
}

/// Hidden Win32 tests use the real window procedure without creating a swap chain.
#[derive(Clone)]
pub(crate) enum WindowGraphics {
    Rendered(GraphicsSession),
    #[cfg(test)]
    Unrendered,
}

impl WindowGraphics {
    pub(crate) fn uses_direct_composition(&self) -> bool {
        match *self {
            Self::Rendered(ref session) => session.uses_direct_composition(),
            #[cfg(test)]
            Self::Unrendered => false,
        }
    }

    pub(crate) fn create_renderer(&self, _hwnd: HWND) -> Result<GraphicsRenderer> {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref session) => {
                let params = crate::direct_write::system_font_rendering_params();
                let renderer = cfg_select! {
                    feature = "wgpu" => {
                        // WM_NCCREATE runs before the client rectangle is known.
                        // sync_geometry sizes the surface before the window is shown.
                        session.create_renderer(_hwnd, gpui::size(DevicePixels(1), DevicePixels(1)), params)?
                    }
                    _ => session.create_renderer(_hwnd, params.into())?,
                };
                Ok(GraphicsRenderer::Rendered(renderer))
            }
            #[cfg(not(any(feature = "d3d11", feature = "wgpu")))]
            Self::Rendered(ref session) => match *session {},
            #[cfg(test)]
            Self::Unrendered => Ok(GraphicsRenderer::Unrendered),
        }
    }
}

pub(crate) enum GraphicsRenderer {
    #[cfg(any(feature = "d3d11", feature = "wgpu"))]
    Rendered(NativeRenderer),
    #[cfg(test)]
    Unrendered,
}

impl GraphicsRenderer {
    #[cfg(all(feature = "d3d11", not(feature = "wgpu")))]
    pub(crate) fn recover(&mut self, session: &GraphicsSession) -> Option<Result<()>> {
        match self {
            Self::Rendered(renderer) => Some(session.recover_renderer(renderer)),
            #[cfg(test)]
            Self::Unrendered => None,
        }
    }

    #[cfg(feature = "wgpu")]
    pub(crate) fn destroy(&mut self) {
        match self {
            Self::Rendered(renderer) => renderer.destroy(),
            #[cfg(test)]
            Self::Unrendered => {}
        }
    }

    #[cfg(feature = "wgpu")]
    pub(crate) fn supports_dual_source_blending(&self) -> bool {
        match self {
            Self::Rendered(renderer) => renderer.supports_dual_source_blending(),
            #[cfg(test)]
            Self::Unrendered => false,
        }
    }

    #[cfg(not(feature = "wgpu"))]
    pub(crate) fn mark_drawable(&mut self) {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref mut renderer) => renderer.mark_drawable(),
            #[cfg(test)]
            Self::Unrendered => {}
        }
    }

    pub(crate) fn resize(&mut self, _size: Size<DevicePixels>) {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref mut renderer) => renderer.resize(_size),
            #[cfg(test)]
            Self::Unrendered => {}
        }
    }

    pub(crate) fn draw(
        &mut self,
        _scene: &Scene,
        _background: WindowBackgroundAppearance,
        _force_render_pending: &std::cell::Cell<bool>,
    ) -> gpui::DrawOutcome {
        match *self {
            #[cfg(feature = "wgpu")]
            Self::Rendered(ref mut renderer) => {
                renderer.draw(_scene, _background, _force_render_pending)
            }
            #[cfg(all(feature = "d3d11", not(feature = "wgpu")))]
            Self::Rendered(ref mut renderer) => {
                gpui_util::ResultExt::log_err(renderer.draw(_scene, _background));
                gpui::DrawOutcome::Presented
            }
            #[cfg(test)]
            Self::Unrendered => gpui::DrawOutcome::Presented,
        }
    }

    #[cfg(feature = "test-support")]
    pub(crate) fn render_to_image(
        &mut self,
        _scene: &Scene,
        _background: WindowBackgroundAppearance,
    ) -> Result<gpui::BgraImage> {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref mut renderer) => renderer.render_to_image(_scene, _background),
            #[cfg(test)]
            Self::Unrendered => anyhow::bail!("Cannot capture an unrendered test window"),
        }
    }

    pub(crate) fn sprite_atlas(&self) -> Rc<dyn PlatformAtlas> {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref renderer) => renderer.sprite_atlas(),
            #[cfg(test)]
            Self::Unrendered => Rc::new(gpui::HeadlessAtlas::default()),
        }
    }

    pub(crate) fn gpu_specs(&self) -> Option<GpuSpecs> {
        match *self {
            #[cfg(any(feature = "d3d11", feature = "wgpu"))]
            Self::Rendered(ref renderer) => gpui_util::ResultExt::log_err(renderer.gpu_specs()),
            #[cfg(test)]
            Self::Unrendered => None,
        }
    }
}
