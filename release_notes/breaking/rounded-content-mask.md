gpui: Rounded overflow clips now apply to painting and hit testing. Replace `ContentMask { bounds }` with `ContentMask::new(bounds)` or use `ContentMask::rounded(bounds, corner_radii)`.
