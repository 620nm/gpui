gpui: With the `headless-renderer` feature, `Window::set_headless_renderer`
lets a running headless application start drawing offscreen on demand.
Windows need no graphics device until the application attaches a renderer.
