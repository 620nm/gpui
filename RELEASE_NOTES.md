# Release Notes

This file records changes that affect applications using GPUI's published
crates. Each release's notes are copied from here into the
[GitHub release](https://github.com/zed-industries/gpui/releases).

## Adding an entry

Add an entry under **Unreleased** in the same pull request as any change that
an application using GPUI could notice:

- Public API additions, removals, and signature changes.
- Behavior changes, including on a single platform or display backend.
- Bug fixes that applications could observe.
- New platform support, or changes to system requirements or dependencies.

Changes to CI, tests, benchmarks, examples, internal refactoring, and
documentation don't need an entry. Neither do changes to benchmark and test
tooling, such as APIs behind the `bench-support` and `test-support` features.

Write one line per change, prefixed with the main crate, in the section that
fits:

- **Breaking changes**: anything that can stop existing code from compiling or
  change its behavior. Say how to migrate.
- **Added**: new APIs and features.
- **Changed**: other changes to existing behavior.
- **Fixed**: bug fixes.

```markdown
- gpui_platform_windows: Apply mouse wheel setting changes without restarting the app. ([#123](https://github.com/zed-industries/gpui/pull/123))
```

Link the pull request once it's open. When a release is cut, the maintainer
renames **Unreleased** to the version and date, and starts a new empty
**Unreleased** section above it.

## Unreleased

### Breaking changes

- gpui: `Window::paint_image` takes a final `Option<Hsla>` to multiply the image color and alpha. Pass `None` for untinted images and set `tint: gpui::white()` in existing `PolychromeSprite` literals. With `None` and opacity below 1, the order of alpha multiplication on the general shader path can change the result by one unit in the last place.
- gpui: Paths and surfaces now respect rotated and non-uniformly scaled clips. For untransformed `PathPaint`, `PaintSurface` and Metal `SurfaceBounds` literals, set `transformation` to `TransformationMatrix::unit()` and `local_content_mask` to `ContentMask::default()`.
- gpui: Add `CursorStyle::Move` for `cursor_move()`. Handle the new variant in exhaustive matches and use `cursor_grabbing()` for a closed hand.
- gpui: Add `physical_key` to `KeyDownEvent` and `KeyUpEvent`. Pass `None` when constructing events without a known keyboard position.
- gpui: Add `TextInputConfiguration::secret` to request password entry, including secure text entry on iOS. Set it to `false` in existing struct literals or use `..Default::default()`.
- gpui: Use `TextSystem::remove_fonts` to unload added families and restore platform fonts. Custom text backends must implement `PlatformTextSystem::remove_fonts` and keep previously issued font IDs safe to use.
- gpui: `TextSystem::add_fonts` and `PlatformTextSystem::add_fonts` return `Result<AddedFonts>`. Match `Ok(_)` to ignore the report. Custom backends can return `AddedFonts::NotReported`. On Linux, FreeBSD and the web, added faces take precedence over installed families of the same name.
- gpui: When constructing `PaintSurface`, replace `image_buffer` with `source: SurfaceSource::Surface(image_buffer)` on Apple platforms and set `opacity` to `1.0` for full opacity on all platforms.
- gpui: Rounded overflow clips now apply to painting and hit testing. Replace `ContentMask { bounds }` with `ContentMask::new(bounds)` or use `ContentMask::rounded(bounds, corner_radii)`.
- gpui: Remove screen capture. The `screen-capture` feature of `gpui`, `gpui_platform`, `gpui_platform_macos`, `gpui_platform_windows` and `gpui_platform_linux` is gone, along with `App::screen_capture_sources`, `App::is_screen_capture_supported`, `ScreenCaptureSource`, `ScreenCaptureStream`, `ScreenCaptureFrame`, `SourceMetadata`, `TestScreenCaptureSource`, `TestScreenCaptureStream` and `TestAppContext::set_screen_capture_sources`. Nothing else in GPUI depended on it. Applications that share screens should capture with ScreenCaptureKit on macOS and a capture library such as `scap` or `windows-capture` elsewhere; [zed-industries/zed#68151](https://github.com/zed-industries/zed/pull/68151) moves GPUI's implementation into Zed as an example. `gpui::surface()` still draws a `CVPixelBuffer` on macOS. ([#401](https://github.com/zed-industries/gpui/pull/401))
- gpui_platform: Rename the platform backend and renderer crates: `gpui_macos`, `gpui_windows`, `gpui_linux`, `gpui_ios`, `gpui_web` and `gpui_apple` are now `gpui_platform_macos`, `gpui_platform_windows`, `gpui_platform_linux`, `gpui_platform_ios`, `gpui_platform_web` and `gpui_platform_apple`; `gpui_wgpu` and `gpui_d3d11` are now `gpui_renderer_wgpu` and `gpui_renderer_d3d11`; and `scheduler` is now `gpui_scheduler`. Update dependencies and `use` paths that name these crates directly. ([#284](https://github.com/zed-industries/gpui/pull/284))
- gpui: Update the re-exported `accesskit` crate from 0.24 to 0.25. Applications that build `accesskit` values directly should follow the [accesskit 0.25 changelog](https://github.com/AccessKit/accesskit/blob/main/common/CHANGELOG.md); `accesskit::Tree` is now a deprecated alias for `accesskit::TreeInfo`. ([#336](https://github.com/zed-industries/gpui/pull/336))
- gpui: `#[gpui::test]` and `#[gpui::property_test]` install `env_logger` before running the test, unless the process already has a logger, so a failing test's output includes what it logged. `RUST_LOG` sets the filter; without it only errors are logged. A test body that installs its own logger with a call that panics when one is already set, such as `env_logger::init()`, now panics: use `try_init()` or drop the call and set `RUST_LOG`. ([#340](https://github.com/zed-industries/gpui/pull/340))
- gpui: Remove `guess_compositor` and `GraphicalEnvironment::guess_compositor` on Linux and FreeBSD. Use `App::compositor_name` for the compositor the platform connected to, or read the `GraphicalEnvironment` fields to see which display variables are set. ([#345](https://github.com/zed-industries/gpui/pull/345))
- gpui: `WindowParams::bounds` is replaced by `window_bounds: WindowBounds`, so a platform backend knows when it creates a window whether it opens windowed, maximized or fullscreen. Backends now apply that state themselves; `Window::new` no longer calls `zoom` or `toggle_fullscreen` after `Platform::open_window`. A backend outside this repository should read the bounds with `window_bounds.get_bounds()` and call its own `zoom` or `toggle_fullscreen` when opening a maximized or fullscreen window. ([#350](https://github.com/zed-industries/gpui/pull/350))

### Added

- gpui: Use `PhysicalKey`, `Window::is_key_pressed` and `Window::pressed_keys` to track layout-independent keys on Windows, macOS, Wayland, X11 and the web.
- gpui_platform_linux: X11 delivers touchscreen input to touch listeners and the gesture recognizer on servers supporting XInput 2.2 or later.
- gpui_platform_linux: Wayland delivers touchscreen input to touch listeners and the gesture recognizer.
- gpui_platform_linux: Request the Wayland password purpose and hidden-text and sensitive-data hints for secret text fields.
- gpui_platform_web: Expose the canvas accessibility tree and supported actions to screen readers through an “Enable accessibility” button.
- gpui_renderer_wgpu: Draw custom GPU textures in paint order using `gpui::surface` or `Window::paint_custom_surface` with a `WgpuSurfaceProducer`. Metal and DirectX skip custom sources.
- gpui_renderer_wgpu: Paint a `WgpuFrameObserver` with `gpui::surface` to copy a completed window frame before presentation or receive a submission notification without copying pixels.
- gpui: Expose `Window::with_element_transformation` and `Transformation::into_matrix` for custom elements.
- gpui: Add `Styled::transform` to rotate, scale and translate elements and their hitboxes after layout.
- gpui_platform: Enable `macos-wgpu` to use wgpu for macOS windows and headless rendering, including custom GPU surfaces painted with `Window::paint_custom_surface`. The default Metal renderer remains required for embedded native views and Core Video pixel buffers.
- gpui_platform: Select the wgpu renderer on Windows with the `windows-wgpu` feature for both native windows and headless rendering. Direct3D 11 remains the default.
- gpui: `gpui::queue` and its `PriorityQueueSender` and `PriorityQueueReceiver` re-exports are available on every target. They were limited to Windows, Linux, FreeBSD and the web unless the `test-support` or `bench-support` feature was on. ([#398](https://github.com/zed-industries/gpui/pull/398))
- gpui: Add `MissingGlyph::for_text_indices`, which turns the text indices of glyphs that exhausted font fallback into one report per grapheme cluster, for platform text systems that implement `set_missing_glyph_sink`. ([#385](https://github.com/zed-industries/gpui/pull/385))
- gpui_platform_macos, gpui_platform_windows: `App::on_missing_glyphs` reports graphemes no font covers, as it already did on Linux and the web. Core Text counts glyphs drawn from its LastResort placeholder font as missing. ([#385](https://github.com/zed-industries/gpui/pull/385))
- gpui: Add `StatefulInteractiveElement::aria_disabled` to mark elements disabled in the accessibility tree. ([#321](https://github.com/zed-industries/gpui/pull/321))
- gpui: With `test-support`, use `TestAppContext::a11y_window_bounds_updates` to count bounds updates sent to a window's accessibility adapter.
- gpui_platform: `current_headless_renderer` returns a Direct3D 11 renderer on Windows, so headless screenshot tests and GPU benchmarks run there with the same pipelines that draw windows. ([#282](https://github.com/zed-industries/gpui/pull/282))
- gpui_platform_windows: Files can be dragged out of a window into other apps, as on macOS and Wayland. ([#316](https://github.com/zed-industries/gpui/pull/316))
- gpui_scheduler: Add `dedicated()` to `BackgroundExecutor` and `LocalExecutor`, returning a `DedicatedBuilder` that names the thread dedicated work runs on: `executor.dedicated().name("worker").spawn(f)`. `Scheduler` implementations that create threads can override the new `Scheduler::spawn_dedicated_with` to honor the name. ([#352](https://github.com/zed-industries/gpui/pull/352))

### Changed

- gpui_platform_web: Use a native password input for secret text fields and clear the previous input when switching between ordinary and secret text.
- gpui: Fail to load images that would decode to more than 512 MiB, or to more than 128 MiB per animation frame, instead of allocating memory for them. ([#291](https://github.com/zed-industries/gpui/pull/291))
- gpui_platform_apple: Debug builds that compile `test-support` no longer turn off `framebufferOnly` on window layers, so they present windows the same way release builds do. `Window::render_to_image` renders offscreen and never needed it. ([#354](https://github.com/zed-industries/gpui/pull/354))
- gpui: No longer depends on `regex`. SVG text picks an emoji font using `icu_properties`, already a dependency through `url`, which also recognizes the emoji added in Unicode 17.
- gpui_platform_linux: No longer depends on `smol`, and `gpui`'s `hot-reload` feature uses `async-io` directly instead of `smol`. The Linux sleep and wake listener now runs on GPUI's background executor instead of smol's global executor. ([#297](https://github.com/zed-industries/gpui/pull/297))
- gpui: `FileDragPaths::new` resolves relative paths against the current working directory and leaves out paths that can't be resolved, such as empty ones, so a file dragged out of a window is the same file on every platform. On Wayland, relative paths were previously left out of the drag. ([#316](https://github.com/zed-industries/gpui/pull/316))
- gpui: The profiler and hang detector read the time from the app's scheduler clock instead of the system clock, so under `TestAppContext` they measure the deterministic test clock: work only takes time when the test advances the clock. ([#288](https://github.com/zed-industries/gpui/pull/288))
- gpui: `paint_line` skips lines that lie entirely above or below the content mask and works out glyph paint state once per line instead of once per glyph, so text paints faster. A background appearance set while text is being painted, such as from an underline handler, may apply to that text only from the next frame. ([#309](https://github.com/zed-industries/gpui/pull/309))
- gpui: Replaying cached views is faster: a layer without nested layers is re-inserted with the bounds recorded when it was painted instead of being rebuilt, and fewer copies are made of each primitive added to the scene. ([#310](https://github.com/zed-industries/gpui/pull/310))

### Fixed

- gpui_platform_macos: Skip pending focus notifications after AppKit closes a window or the app removes it.
- gpui: Keep rounded clips on paths and window-space surfaces inside translated and uniformly scaled elements.
- gpui_platform_web: Link the focused browser input to the accessibility tree containing its active descendant.
- gpui_platform_web: Refresh IME text and selection when focus moves between fields with identical input settings.
- gpui: Preserve rounded parent clips through nested transforms and smooth rotated corners in local coordinates.
- gpui: Preserve rounded overflow clips between nested translations and positive uniform scales when painting and hit testing.
- gpui_platform_linux: Preserve rapid X11 key releases and suppress only adjacent legacy repeat pairs.
- gpui_platform_web: Deliver key and modifier releases after focus moves elsewhere on the page, including physical positions for keys pressed in GPUI.
- gpui_platform_linux: Report repeated key presses through `KeyDownEvent::is_held` on X11 and forget held keys on focus loss.
- gpui_platform_linux: Apply incremental XIM edits and position the caret or selected clause within composed text on X11.
- gpui_platform_linux: Remove leftover marked text when an X11 input method cancels composition.
- gpui_platform_linux: Keep the X11 candidate window anchored to the composition when the view scrolls or changes layout.
- gpui: A second finger cancels a tap, pan, long press or touch drag. Gesture recognition resumes when all fingers lift.
- gpui_platform_linux: Keep taps working on X11 and Wayland after a touch ends while a dialog blocks the window.
- gpui_platform_linux: Report window extents to assistive technology on Wayland and X11 and correct screen coordinates with X11 client-side decorations.
- gpui_platform_linux: Apply Wayland input method deletions around the selection before inserting corrected text.
- gpui_platform_linux: Keep the Wayland input method from intercepting keys when the focused window does not accept text input.
- gpui_platform_web: Position desktop IME candidate windows at the reported caret without intercepting clicks on the canvas.
- gpui_platform_web: Refresh the hidden IME text when an editable input loses focus so the keyboard no longer sees stale text.
- gpui_platform_web: Preserve fractional pointer coordinates for hit testing and touch predictions.
- gpui_platform_linux: Retry failed Wayland renders with increasing delays so windows recover without waiting for another resize.
- gpui_platform_linux: Retry a failed Wayland frame as soon as the window is configured, and treat a lost or outdated surface as a failed frame, so a window recovers without waiting out the retry delay.
- gpui_renderer_wgpu: Recover when the GPU fails to allocate a depth texture so a window can draw again without another resize.
- gpui_renderer_wgpu: Fetch custom surface texels directly when the texture matches its visible device size to prevent color bleed between adjacent pixels.
- gpui_renderer_wgpu: Report custom surface allocation failures before GPU validation errors caused by the failed allocation.
- gpui: Keep text, emoji and SVGs sharp when an element is scaled up.
- gpui: Clip primitives to the rotated edges of their element as well as the window clip.
- gpui: Keep nested clips inside rounded corners when masks intersect or adjacent border widths differ.
- gpui: Refresh primary and fallback font selections after adding faces on Apple platforms and Windows, and reuse restored system fonts after repeated replacements on Linux, FreeBSD and the web.
- gpui: Include the disabled state of controls in `Window::debug_a11y_tree_json`.
- gpui: Allow applications that require ICU Properties 2.3 to depend on GPUI alongside it.
- gpui: Fix the FreeBSD dispatcher build.
- gpui_platform_apple: Shape characters a font lacks with the fonts it lists as fallbacks on macOS and iOS when the app added those fonts with `add_fonts`. Core Text looked fallback families up only among installed fonts and used a system font instead. ([#380](https://github.com/zed-industries/gpui/pull/380))
- gpui_renderer_wgpu: Shape characters a font lacks with the fonts it lists as fallbacks on Linux and the web. ASCII characters went to a system font instead, and so did characters only a fallback family's other faces cover, such as a glyph only its Bold face has. ([#380](https://github.com/zed-industries/gpui/pull/380))
- gpui_platform_apple: Keep a byte order mark (U+FEFF) that starts a font run on macOS and iOS. gpui dropped it before Core Text shaped the line, so every glyph after it in the line reported the index of the character before it, and hit testing and cursor positions there were off by one character. ([#383](https://github.com/zed-industries/gpui/pull/383))
- gpui_platform_windows: Break ligatures between two runs of one font that have an empty run between them, as between any other runs. DirectWrite shaped such runs as one, so a ligature such as `>>` formed across them. ([#383](https://github.com/zed-industries/gpui/pull/383))
- gpui_platform_windows: Kern text and position marks like macOS and Linux. DirectWrite applied only the ligature features gpui listed, so pairs such as "AV" and "To" kept their unkerned spacing, and fonts lost their `curs`, `abvm` and `blwm` positioning outside the scripts DirectWrite applies them to. Setting one of these font features to 0 still turns it off, except where DirectWrite requires it, such as `curs` in Arabic. ([#377](https://github.com/zed-industries/gpui/pull/377))
- gpui_platform_linux: `Window::request_attention` asks the compositor to mark the window as wanting attention on Wayland, where it did nothing. ([#307](https://github.com/zed-industries/gpui/pull/307))
- gpui_platform_windows: Omit the hidden native `TitleBar` from the Windows UI Automation tree when a window draws its own titlebar (`appears_transparent: true` or `titlebar: None`), so offscreen native Minimize/Maximize/Close buttons no longer duplicate custom caption buttons. ([#322](https://github.com/zed-industries/gpui/pull/322))
- gpui: `gpui::block_on` no longer deadlocks when called re-entrantly, by updating `pollster` to 1.0. ([#336](https://github.com/zed-industries/gpui/pull/336))
- gpui: Cached views redraw when the rem size changes through `Window::set_rem_size` or `Window::with_rem_size`, instead of replaying output laid out with the old rem size. ([#345](https://github.com/zed-industries/gpui/pull/345))
- gpui_platform_macos: `primary_display` returns `None` and windows open without a display when AppKit lists no screens, instead of panicking. ([#345](https://github.com/zed-industries/gpui/pull/345))
- gpui_platform_windows: Looking up a font that isn't installed no longer blocks the UI thread for a forced refresh of the system font collection. Fonts installed while the app runs are still found. ([#352](https://github.com/zed-industries/gpui/pull/352))
- gpui_platform_windows: Showing and dismissing system notifications no longer blocks the UI thread. Toasts are posted from a worker thread, as on macOS and Linux. ([#352](https://github.com/zed-industries/gpui/pull/352))
- gpui_platform_linux: Wayland layer-shell windows keep explicitly requested dimensions and use compositor suggestions only for dimensions requested as zero.
- gpui_platform_windows: A font's fallback families are found among the fonts added with `add_fonts` too, not only the system's, so a bundled fallback font such as an icon font is used. ([#312](https://github.com/zed-industries/gpui/pull/312))
- gpui_platform_windows: `all_font_names` lists typographic family names too, such as `Segoe UI Variable`, which DirectWrite knows only as `Segoe UI Variable Text`, `Segoe UI Variable Display` and others. ([#312](https://github.com/zed-industries/gpui/pull/312))
- gpui_platform_windows: A fallback family is used for every character any of its faces covers, not only the characters its regular face covers, so a fallback whose bold face has extra glyphs draws them in bold text. ([#341](https://github.com/zed-industries/gpui/pull/341))
- gpui: `#[gpui::bench]`, `bench_group!`, and `bench_main!` reach Criterion through gpui, so a benchmark crate no longer needs its own `criterion` dependency to use them. ([#286](https://github.com/zed-industries/gpui/pull/286))
- gpui: `actions!` and the code generated by gpui's derive and attribute macros name gpui by absolute path, so a local item called `gpui` no longer breaks them. ([#286](https://github.com/zed-industries/gpui/pull/286))
- gpui_util: `debug_panic!` no longer requires the calling crate to depend on `log`. ([#286](https://github.com/zed-industries/gpui/pull/286))
- gpui: A file dropped onto a window from another application is no longer ignored when the last input before the drag was a key press. ([#323](https://github.com/zed-industries/gpui/pull/323))
- gpui_platform_linux: On X11, `window_min_size` is converted to device pixels, so a window with a scale factor above 1 can no longer be resized smaller than its minimum size. ([#302](https://github.com/zed-industries/gpui/pull/302))
- gpui_renderer_wgpu: Typing or deleting a character drawn with a fallback font, such as an emoji, a symbol or CJK text, no longer moves the line up or down on Linux and the web. A line's ascent and descent come from the fonts its runs ask for, as on macOS. ([#319](https://github.com/zed-industries/gpui/pull/319))
- gpui_platform_windows: Typing or deleting a character drawn with a fallback font no longer moves the line up or down. A line's ascent and descent come from the fonts its runs ask for, as on macOS and Linux, so a run in a taller font set explicitly now counts towards them too. ([#319](https://github.com/zed-industries/gpui/pull/319))
- gpui_platform_windows: Windows open at their requested position instead of a few pixels off (frameless windows 4 px too high, windows with a system title bar 12 px too low at 100% scale), because the window frame is no longer assumed to be split evenly on each side. ([#318](https://github.com/zed-industries/gpui/pull/318))
- gpui_platform_windows: Fonts with no family name in the user's locale or in English are listed under their first name instead of being left out with an error. ([#327](https://github.com/zed-industries/gpui/pull/327))
- gpui: `Window::layout_bounds` no longer panics with "parent absolute outer origin should be cached". ([#333](https://github.com/zed-industries/gpui/pull/333))
- gpui_platform_apple: A variable font added with `add_fonts` now provides each of its named instances, so asking for bold draws its Bold instance instead of the default one. Font collections added from bytes provide each of their fonts too. ([#313](https://github.com/zed-industries/gpui/pull/313))
- gpui_renderer_wgpu: A variable font is now loaded once per named instance, and glyphs are measured and drawn at the instance's weight, so asking for bold draws bold instead of the default instance. ([#313](https://github.com/zed-industries/gpui/pull/313))
- gpui_platform_windows: A font whose extra variation axes give it a different weight-stretch-style family name, such as a variable font with a `MONO` axis, can now be selected by its typographic family name. ([#313](https://github.com/zed-industries/gpui/pull/313))
- gpui_platform_windows: Send `MouseExited` when the pointer leaves a window, so hover listeners and tooltips end as they do on other platforms. Moving the pointer between a window's content and its title bar or frame no longer counts as leaving it. ([#326](https://github.com/zed-industries/gpui/pull/326))
- gpui_platform_windows: Windows are shown for the first time only after their first frame is presented, whether they open with `show: true` or are shown later by `activate_window`, so they no longer appear empty or fully transparent for a frame while opening. ([#350](https://github.com/zed-industries/gpui/pull/350))
- gpui_platform_windows: Windows opened maximized or fullscreen appear in that state straight away instead of at their restore size first, and their first frame is drawn at the final size. A window opened maximized with `focus: false` no longer takes focus. ([#350](https://github.com/zed-industries/gpui/pull/350))
- gpui_platform_windows: Windows with a hidden title bar now have the same resize areas along the top edge and corners as windows with a system title bar. The top corners were too wide, and resizing from the sides didn't reach as far up. ([#350](https://github.com/zed-industries/gpui/pull/350))
- gpui_platform_windows: When the display scale changes, maximized windows with a system title bar keep the right size instead of drawing past the bottom of the window, and windows whose size in pixels doesn't change still update to the new scale. ([#350](https://github.com/zed-industries/gpui/pull/350))
- gpui_platform_macos: A window opened with `WindowBounds::Maximized` is maximized at once instead of animating the zoom from its restore bounds, an animation that held the main thread, and every task queued on it, for about 350 ms. A zoom asked for later still animates. ([#364](https://github.com/zed-industries/gpui/pull/364))
- gpui_platform: An image drawn larger than its pixel size no longer shows a faint line of what's next to it in the sprite atlas along its edges, on every renderer. ([#370](https://github.com/zed-industries/gpui/pull/370))
- gpui: A mouse click still fires when a key is pressed or auto-repeats between pressing and releasing the button. ([#356](https://github.com/zed-industries/gpui/pull/356))
- gpui_renderer_wgpu: Linear gradients mix their colors in the color space they ask for, as on macOS and Windows. An sRGB gradient was darker towards its middle, and an Oklab one was mixed from the wrong values. ([#353](https://github.com/zed-industries/gpui/pull/353))
- gpui_renderer_wgpu: Draw colors correctly on surfaces that support only sRGB texture formats. Every color was gamma-encoded twice and came out too light. On backends that can't reinterpret a surface's format, such as OpenGL and WebGL, gpui logs a warning instead. ([#353](https://github.com/zed-industries/gpui/pull/353))
