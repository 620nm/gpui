//! Observe the submitted window without retaining a swapchain texture past present.

use super::{SurfaceParams, WgpuRendererCore, WgpuResources, begin_color_pass};
use gpui::{
    Bounds, ContentMask, CustomSurface, ScaledPixels, Scene, SurfaceSource, TransformationMatrix,
};
use smallvec::SmallVec;
use std::sync::Arc;
use wgpu::util::DeviceExt as _;

/// The entire composed drawable in device pixels, just before presentation.
/// The wgpu headless renderer provides the same view of its finished frame.
#[derive(Clone, Copy)]
pub struct WgpuPresentedFrame<'a> {
    /// Rebuild cached resources when `Arc::ptr_eq` detects device replacement.
    pub device: &'a Arc<wgpu::Device>,
    /// Submit copies to this queue before returning. Do not wait for the GPU.
    pub queue: &'a Arc<wgpu::Queue>,
    /// Read-only `COPY_SRC` RGBA8 or BGRA8, with the window's sRGB transfer
    /// function and alpha convention. Copy the stored bytes without applying
    /// another transfer function. The texture is valid only during this call.
    pub texture: &'a wgpu::Texture,
}

const _: () = assert!(size_of::<WgpuPresentedFrame>() <= 24);

/// The custom producers bound for drawing in a single submitted composition.
/// Later paints may cover their pixels. Browser WebGPU can still report errors
/// asynchronously after the observer returns.
#[derive(Clone, Copy)]
pub struct WgpuPresentedSurfaces<'a> {
    scene: &'a Scene,
    bind_groups: &'a [Option<wgpu::BindGroup>],
}

const _: () = assert!(size_of::<WgpuPresentedSurfaces>() <= 24);

impl WgpuPresentedSurfaces<'_> {
    /// Returns true if any paint of this producer or a clone supplied a bound
    /// texture. Fully clipped paints, rejected textures and skipped producers
    /// have no binding. Only this call scans the frame's surface list.
    pub fn contains(&self, producer: &CustomSurface) -> bool {
        self.scene
            .surfaces
            .iter()
            .zip(self.bind_groups)
            .any(|(paint, binding)| {
                binding.is_some()
                    && matches!(&paint.source, SurfaceSource::Custom(source) if source == producer)
            })
    }
}

/// A transparent marker painted with [`gpui::surface`] or
/// [`gpui::Window::paint_custom_surface`]. Each marker intersecting the viewport
/// observes the entire frame, independent of its own paint order or size.
pub struct WgpuFrameObserver(Observation);

type OverlayPaint =
    dyn Fn(&Arc<wgpu::Device>, &Arc<wgpu::Queue>, &wgpu::TextureView, wgpu::TextureFormat);

enum Observation {
    Pixels {
        requested: Box<dyn Fn() -> bool>,
        observe: Box<dyn Fn(WgpuPresentedFrame<'_>, WgpuPresentedSurfaces<'_>)>,
    },
    Present(Box<dyn Fn(WgpuPresentedSurfaces<'_>)>),
    Overlay(Box<OverlayPaint>),
}

impl WgpuFrameObserver {
    /// Check `requested` once after every surface producer has run. If true,
    /// call `observe(frame, surfaces)` after submitting and before presenting.
    /// A skipped or failed frame can leave a request pending for a later draw.
    pub fn new(
        requested: impl Fn() -> bool + 'static,
        observe: impl Fn(WgpuPresentedFrame<'_>, WgpuPresentedSurfaces<'_>) + 'static,
    ) -> CustomSurface {
        CustomSurface::new(Self(Observation::Pixels {
            requested: Box::new(requested),
            observe: Box::new(observe),
        }))
    }

    /// Draw over the destination after every pixel observer has submitted its
    /// copies. Submit a load-preserving render pass before returning. Only
    /// render attachment usage is guaranteed. Never retain the drawable.
    pub fn after_frame(
        paint: impl Fn(&Arc<wgpu::Device>, &Arc<wgpu::Queue>, &wgpu::TextureView, wgpu::TextureFormat)
        + 'static,
    ) -> CustomSurface {
        CustomSurface::new(Self(Observation::Overlay(Box::new(paint))))
    }

    /// Report bound surfaces on submission without requesting a readable texture.
    /// GPU execution and presentation may still be pending.
    pub fn on_present(observe: impl Fn(WgpuPresentedSurfaces<'_>) + 'static) -> CustomSurface {
        CustomSurface::new(Self(Observation::Present(Box::new(observe))))
    }
}

/// Borrow callbacks from this scene only. A producer can request a capture
/// even when its marker came first, so defer filtering until all have run.
/// A receipt, capture and display overlay fit inline together.
#[derive(Default)]
pub(super) struct FrameObservers<'a>(SmallVec<[&'a Observation; 3]>);

const _: () = assert!(size_of::<FrameObservers>() <= 40);

impl<'a> FrameObservers<'a> {
    pub(super) fn collect(&mut self, custom: &'a CustomSurface) {
        if let Some(observer) = custom.downcast_ref::<WgpuFrameObserver>() {
            self.0.push(&observer.0);
        }
    }

    /// Select callbacks once, then share a single copy among all pixel readers.
    pub(super) fn needs_intermediate(&mut self, target: &wgpu::Texture) -> bool {
        let mut pixels = false;
        self.0.retain(|callback| match callback {
            Observation::Present(_) | Observation::Overlay(_) => true,
            Observation::Pixels { requested, .. } => {
                let active = requested();
                pixels |= active;
                active
            }
        });
        pixels
            && !(is_rgba8_or_bgra8(target.format())
                && target.usage().contains(wgpu::TextureUsages::COPY_SRC))
    }

    pub(super) fn paint_overlays(
        &self,
        resources: &WgpuResources,
        destination: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) {
        for callback in &self.0 {
            match callback {
                Observation::Overlay(paint) => {
                    paint(&resources.device, &resources.queue, destination, format)
                }
                Observation::Present(_) | Observation::Pixels { .. } => {}
            }
        }
    }

    pub(super) fn notify(
        &self,
        resources: &WgpuResources,
        texture: &wgpu::Texture,
        scene: &Scene,
        bind_groups: &[Option<wgpu::BindGroup>],
    ) {
        for callback in &self.0 {
            let surfaces = WgpuPresentedSurfaces { scene, bind_groups };
            match callback {
                Observation::Overlay(_) => {}
                Observation::Present(observe) => observe(surfaces),
                Observation::Pixels { observe, .. } => observe(
                    WgpuPresentedFrame {
                        device: &resources.device,
                        queue: &resources.queue,
                        texture,
                    },
                    surfaces,
                ),
            }
        }
    }
}

pub(super) fn is_rgba8_or_bgra8(format: wgpu::TextureFormat) -> bool {
    matches!(
        format.remove_srgb_suffix(),
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
    )
}

/// Render-only swapchains need a sampleable composition. The regular GPUI
/// surface pipeline copies it at 1:1 without compiling a shader on first use.
pub(super) struct FrameCopy {
    pub(super) view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    rgba8: Option<ConvertedFrame>,
}

/// Rare non-8-bit surfaces preserve their precision through presentation and
/// quantize just the observer's copy.
struct ConvertedFrame {
    view: wgpu::TextureView,
    blitter: wgpu::util::TextureBlitter,
}

impl WgpuRendererCore {
    pub(super) fn ensure_frame_copy(&mut self, size: wgpu::Extent3d) {
        if let Some(copy) = &self.frame_copy
            && copy.view.texture().size() == size
            && copy.view.texture().format() == self.target_format
        {
            return;
        }
        let resources = &self.resources;
        let device = &resources.device;
        let create_view = |format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("frame_observer_texture"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let rgba8 = (!is_rgba8_or_bgra8(self.target_format)).then(|| {
            let format = wgpu::TextureFormat::Rgba8Unorm;
            ConvertedFrame {
                view: create_view(format, wgpu::TextureUsages::COPY_SRC),
                blitter: wgpu::util::TextureBlitter::new(device, format),
            }
        });
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING;
        if rgba8.is_none() {
            usage |= wgpu::TextureUsages::COPY_SRC;
        }
        let view = create_view(self.target_format, usage);
        let bounds = Bounds::new(
            Default::default(),
            gpui::size(
                ScaledPixels(size.width as f32),
                ScaledPixels(size.height as f32),
            ),
        );
        let mask = ContentMask::new(bounds);
        let transform = TransformationMatrix::unit();
        let params = SurfaceParams {
            bounds: bounds.into(),
            content_mask: mask.into(),
            local_content_mask: mask.into(),
            rotation_scale: transform.rotation_scale,
            translation: transform.translation,
            // Sample the render format as-is. An sRGB target re-encodes it on write.
            kind: 1,
            opacity: 1.0,
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame_observer_bounds"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind_group = resources.surface_bind_group(&buffer, &view);
        self.frame_copy = Some(Box::new(FrameCopy {
            view,
            bind_group,
            rgba8,
        }));
    }
}

impl FrameCopy {
    pub(super) fn finish(
        &self,
        resources: &WgpuResources,
        encoder: &mut wgpu::CommandEncoder,
        display: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> &wgpu::Texture {
        {
            // Premultiplied blending over transparent black copies every channel.
            let mut pass = begin_color_pass(
                encoder,
                "frame_observer_blit",
                display,
                depth,
                wgpu::Color::TRANSPARENT,
                None,
            );
            let size = self.view.texture().size();
            pass.set_viewport(0., 0., size.width as f32, size.height as f32, 1., 1.);
            pass.set_pipeline(&resources.pipelines.surfaces);
            pass.set_bind_group(0, &resources.globals_bind_group, &[]);
            pass.set_bind_group(1, &self.bind_group, &[]);
            pass.draw(0..4, 0..1);
        }
        if let Some(converted) = &self.rgba8 {
            converted
                .blitter
                .copy(&resources.device, encoder, &self.view, &converted.view);
            converted.view.texture()
        } else {
            self.view.texture()
        }
    }
}
