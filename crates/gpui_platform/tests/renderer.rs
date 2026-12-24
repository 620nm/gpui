//! Rendering behavior that every platform's renderer must share.
//!
//! These tests draw scenes with [`gpui_platform::current_headless_renderer`]: Metal on macOS,
//! Direct3D 11 or wgpu on Windows and wgpu on Linux, and read back the pixels.

use anyhow::{Context as _, Result};
use gpui::{
    BorderStyle, Bounds, ColorSpace, ContentMask, Corners, DevicePixels, Edges, Hsla,
    PlatformHeadlessRenderer, Point, Quad, Scene, Size, linear_color_stop, linear_gradient,
};

/// Channels may differ by this much from the expected value, so the assertions hold across
/// drivers and gradient dithering without pinning exact rasterizer output.
const TOLERANCE: u8 = 3;

fn headless_renderer() -> Result<Box<dyn PlatformHeadlessRenderer>> {
    gpui_platform::current_headless_renderer()?.context("this platform has no headless renderer")
}

/// Draws a horizontal gradient from `from` to `to` and returns the pixel halfway along it.
fn gradient_midpoint(
    renderer: &mut dyn PlatformHeadlessRenderer,
    from: Hsla,
    to: Hsla,
    color_space: ColorSpace,
) -> Result<[u8; 4]> {
    // An odd width puts the middle pixel's center exactly halfway along the gradient.
    let (width, height) = (65, 4);
    let bounds = Bounds {
        origin: Point::default(),
        size: Size {
            width: (width as f32).into(),
            height: (height as f32).into(),
        },
    };
    let mut scene = Scene::default();
    scene.insert_primitive(Quad {
        order: 0,
        border_style: BorderStyle::Solid,
        bounds,
        content_mask: ContentMask::new(bounds),
        background: linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
            .color_space(color_space),
        border_color: from,
        corner_radii: Corners::default(),
        border_widths: Edges::default(),
        transformation: gpui::TransformationMatrix::unit(),
        local_content_mask: ContentMask::new(bounds),
        pad: [0; 2],
    });
    scene.finish();
    let size = Size {
        width: DevicePixels(width),
        height: DevicePixels(height),
    };
    let image = renderer.render_scene_to_image(&scene, size)?;
    Ok(image.get_pixel(width as u32 / 2, height as u32 / 2).0)
}

#[track_caller]
fn assert_color(actual: [u8; 4], expected: [u8; 4]) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(actual, expected)| actual.abs_diff(expected) <= TOLERANCE),
        "pixel was {actual:?}, expected {expected:?}"
    );
}

#[test]
fn gradients_interpolate_in_their_color_space() -> Result<()> {
    let mut renderer = headless_renderer()?;
    let renderer = renderer.as_mut();

    // Halfway between red and blue, as CSS `color-mix()` gives it in each space.
    let (red, blue) = (gpui::red(), gpui::blue());
    let midpoint = gradient_midpoint(renderer, red, blue, ColorSpace::Srgb)?;
    assert_color(midpoint, [128, 0, 128, 255]);
    let midpoint = gradient_midpoint(renderer, red, blue, ColorSpace::Oklab)?;
    assert_color(midpoint, [140, 83, 162, 255]);

    // Red and blue have only 0 and 1 channels, which every transfer function leaves alone.
    // Mid-tone stops check that the stops are read in the right space: mixing them as linear
    // values gives 118 in sRGB and 117 in Oklab.
    let dark: Hsla = gpui::rgb(0x404040).into();
    let light: Hsla = gpui::rgb(0xc0c0c0).into();
    let midpoint = gradient_midpoint(renderer, dark, light, ColorSpace::Srgb)?;
    assert_color(midpoint, [128, 128, 128, 255]);
    let midpoint = gradient_midpoint(renderer, dark, light, ColorSpace::Oklab)?;
    assert_color(midpoint, [125, 125, 125, 255]);
    Ok(())
}

#[test]
fn rounded_content_mask_clips_opaque_quads() -> Result<()> {
    let mut renderer = headless_renderer()?;
    let bounds = Bounds::new(Point::default(), Size::new(64.0.into(), 64.0.into()));
    let mut scene = Scene::default();
    for (color, content_mask) in [
        (gpui::blue(), ContentMask::new(bounds)),
        (
            gpui::red(),
            ContentMask::rounded(
                bounds,
                Corners {
                    top_left: 16.0.into(),
                    ..Corners::default()
                },
            ),
        ),
    ] {
        scene.insert_primitive(Quad {
            order: 0,
            border_style: BorderStyle::Solid,
            bounds,
            content_mask,
            background: color.into(),
            border_color: color,
            corner_radii: Corners::default(),
            border_widths: Edges::default(),
            transformation: gpui::TransformationMatrix::unit(),
            local_content_mask: ContentMask::new(bounds),
            pad: [0; 2],
        });
    }
    scene.finish();

    let size = Size::new(DevicePixels(64), DevicePixels(64));
    let image = renderer.render_scene_to_image(&scene, size)?;
    assert_color(image.get_pixel(0, 0).0, [0, 0, 255, 255]);
    assert_color(image.get_pixel(63, 0).0, [255, 0, 0, 255]);
    assert_color(image.get_pixel(32, 32).0, [255, 0, 0, 255]);
    let [red, _, blue, _] = image.get_pixel(4, 4).0;
    assert!(red > 0 && blue > 0, "expected a blended corner edge");
    Ok(())
}

#[test]
fn image_tint_multiplies_color_and_alpha_after_grayscale() -> Result<()> {
    use gpui::{AtlasKey, ImageId, PolychromeSprite, RenderImageParams, ScaledPixels};
    use std::borrow::Cow;

    let mut renderer = headless_renderer()?;
    let key = AtlasKey::Image(RenderImageParams {
        image_id: ImageId(1),
        frame_index: 0,
    });
    // Two BGRA texels with the same color, one opaque and one half-transparent.
    let tile = renderer
        .sprite_atlas()
        .get_or_insert_with(key, &mut || {
            Ok(Some((
                Size::new(DevicePixels(2), DevicePixels(1)),
                Cow::Borrowed(&[80, 120, 200, 255, 80, 120, 200, 128]),
            )))
        })?
        .context("missing image tile")?;
    let mut scene = Scene::default();
    let bounds = Bounds::new(Point::default(), Size::new(64.0.into(), 8.0.into()));
    let content_mask = ContentMask::new(bounds);
    scene.insert_primitive(Quad {
        order: 0,
        border_style: BorderStyle::Solid,
        bounds,
        content_mask,
        background: gpui::black().into(),
        border_color: gpui::black(),
        corner_radii: Corners::default(),
        border_widths: Edges::default(),
        transformation: gpui::TransformationMatrix::unit(),
        local_content_mask: content_mask,
        pad: [0; 2],
    });
    let tint: Hsla = gpui::rgb(0x8040ff).into();
    for (x, tint, grayscale, opacity) in [
        (0., gpui::white(), false, 1.),
        (16., tint, false, 1.),
        (32., tint.opacity(0.5), false, 0.5),
        (48., tint, true, 1.),
    ] {
        scene.insert_primitive(PolychromeSprite {
            order: 0,
            pad: 0,
            tile,
            grayscale: grayscale.into(),
            opacity,
            tint,
            bounds: Bounds::new(
                Point::new(ScaledPixels(x), ScaledPixels(0.)),
                Size::new(16.0.into(), 8.0.into()),
            ),
            content_mask,
            corner_radii: Corners::default(),
            transformation: gpui::TransformationMatrix::unit(),
            local_content_mask: content_mask,
        });
    }
    scene.finish();

    let image =
        renderer.render_scene_to_image(&scene, Size::new(DevicePixels(64), DevicePixels(8)))?;
    assert_color(image.get_pixel(1, 4).0, [200, 120, 80, 255]);
    assert_color(image.get_pixel(17, 4).0, [100, 30, 80, 255]);
    // Half image alpha, half tint alpha and half opacity over black.
    assert_color(image.get_pixel(46, 4).0, [13, 4, 10, 255]);
    assert_color(image.get_pixel(49, 4).0, [67, 34, 134, 255]);
    Ok(())
}
