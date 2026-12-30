gpui: When constructing `PaintSurface`, replace `image_buffer` with `source: SurfaceSource::Surface(image_buffer)` on Apple platforms and set `opacity` to `1.0` for full opacity on all platforms.
