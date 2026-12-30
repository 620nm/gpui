gpui_renderer_wgpu: Paint a `WgpuFrameObserver` with `gpui::surface` to copy
a completed window frame before presentation or receive a submission
notification without copying pixels. The callbacks take `|frame, surfaces|`
for `new` and `|surfaces|` for `on_present`. Use `surfaces.contains(&producer)`
to check whether GPUI bound that producer in this submission.
Use `after_frame` for an indicator that stays visible on the display while
pixel observers capture the underlying scene.
