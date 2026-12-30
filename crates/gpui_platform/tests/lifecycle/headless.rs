//! Windows of an app started with [`gpui_platform::headless`].

use std::{borrow::Cow, cell::Cell, rc::Rc};

use futures::{
    StreamExt,
    channel::{mpsc, oneshot},
};
use gpui::{
    AppContext, AsyncApp, BgraImage, Bounds, Context, DevicePixels, Entity, HeadlessAtlas,
    IntoElement, ParentElement, Pixels, PlatformAtlas, PlatformHeadlessRenderer, QuitMode, Render,
    ScaledPixels, Scene, Size, StyleRefinement, Styled, TextRun, Window, WindowBounds,
    WindowHandle, WindowOptions, black, div, font, point, px, size, white,
};

const IBM_PLEX: &[u8] =
    include_bytes!("../../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");

/// Reports the viewport size of every render.
struct HeadlessView {
    renders: mpsc::UnboundedSender<Size<Pixels>>,
    label: Entity<Label>,
}

impl Render for HeadlessView {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.unbounded_send(window.viewport_size()).ok();
        div().size_full().bg(black()).text_color(white()).child(
            self.label
                .clone()
                .cached(StyleRefinement::default().size(px(100.))),
        )
    }
}

struct Label;

impl Render for Label {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().font_family("IBM Plex Sans").child("A")
    }
}

/// Inspect the submitted tiles without requiring a graphics device in the lifecycle suite.
struct InspectTiles {
    atlas: Rc<HeadlessAtlas>,
    submit: Box<dyn FnMut(Size<DevicePixels>) -> anyhow::Result<()>>,
}

impl PlatformHeadlessRenderer for InspectTiles {
    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> anyhow::Result<()> {
        let background = scene.quads.first().expect("missing window background");
        assert_eq!(
            background.bounds.size,
            size.map(ScaledPixels::from),
            "submitted a scene laid out at the previous size"
        );
        assert!(!scene.monochrome_sprites.is_empty(), "missing label");
        for sprite in &scene.monochrome_sprites {
            assert!(
                self.atlas.texture_bytes(sprite.tile.texture_id) > 0,
                "glyph came from the previous atlas"
            );
        }
        (self.submit)(size)
    }

    fn render_scene_to_image(
        &mut self,
        _: &Scene,
        _: Size<DevicePixels>,
    ) -> anyhow::Result<BgraImage> {
        panic!("presenting a frame must not request a readback")
    }

    fn sprite_atlas(&self) -> Rc<dyn PlatformAtlas> {
        self.atlas.clone()
    }
}

pub(crate) fn run_child(completed: &'static str) {
    gpui_platform::headless()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.spawn(async move |cx| {
                exercise(cx).await;
                cx.update(|cx| {
                    let ran_before_quit = std::rc::Rc::new(std::cell::Cell::new(false));
                    cx.foreground_executor()
                        .spawn({
                            let ran_before_quit = ran_before_quit.clone();
                            async move {
                                ran_before_quit.set(true);
                            }
                        })
                        .detach();
                    cx.on_app_quit(move |cx| {
                        assert!(
                            ran_before_quit.get(),
                            "foreground work spawned before quit must run before shutdown"
                        );
                        assert_eq!(cx.windows().len(), 1);
                        let executor = cx.background_executor().clone();
                        async move {
                            // Shutdown must wait for the observer, not only call it.
                            executor.spawn(async {}).await;
                            println!("{completed}");
                        }
                    })
                    .detach();
                    cx.quit();
                });
            })
            .detach();
        });
}

async fn exercise(cx: &mut AsyncApp) {
    let initial = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(200.)));
    let (renders, mut rendered) = mpsc::unbounded();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(initial)),
                ..Default::default()
            },
            |_, cx| {
                cx.text_system()
                    .add_fonts(vec![Cow::Borrowed(IBM_PLEX)])
                    .unwrap();
                let label = cx.new(|_| Label);
                cx.new(|_| HeadlessView { renders, label })
            },
        )
        .await
        .expect("headless apps open windows");
    assert_eq!(rendered.next().await, Some(initial.size));

    // Callbacks scheduled from a frame need a frame of their own.
    let (send, second_frame) = oneshot::channel();
    window
        .update(cx, |_, window, _| {
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |_, _| {
                    send.send(()).ok();
                });
            });
        })
        .unwrap();
    second_frame.await.unwrap();

    // Only an invalidation makes the window render again.
    while rendered.try_recv().is_ok() {}
    window.update(cx, |_, _, cx| cx.notify()).unwrap();
    assert_eq!(rendered.next().await, Some(initial.size));

    let resized = size(px(500.), px(400.));
    window
        .update(cx, |_, window, _| window.resize(resized))
        .unwrap();
    assert_eq!(rendered.next().await, Some(resized));

    let moved = Bounds::new(point(px(50.), px(60.)), size(px(640.), px(480.)));
    window
        .update(cx, |_, window, _| window.set_bounds(moved, None))
        .unwrap();
    assert_eq!(rendered.next().await, Some(moved.size));

    window
        .update(cx, |_, window, _| {
            assert_eq!(window.bounds(), moved);

            // The no-op text system gives every character the same width.
            let width = |text: &'static str| {
                let run = TextRun {
                    len: text.len(),
                    font: font("IBM Plex Sans"),
                    color: black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                window
                    .text_system()
                    .shape_line(text.into(), px(16.), &[run], None)
                    .width
            };
            assert!(width("iiii") < width("WWWW"));
        })
        .unwrap();

    check_renderer_replacement(cx, window, moved.size).await;
    check_submission_retries(cx, window).await;
}

async fn check_renderer_replacement(
    cx: &mut AsyncApp,
    window: WindowHandle<HeadlessView>,
    original: Size<Pixels>,
) {
    // Each attachment must wake the idle window and repaint even the cached label.
    let mut previous = std::rc::Weak::new();
    for resize in [None, Some(size(px(390.), px(210.)))] {
        let (frame, submitted) = oneshot::channel();
        let atlas = Rc::new(HeadlessAtlas::default());
        let installed = Rc::downgrade(&atlas);
        let mut first_frame = Some(frame);
        let mut fail_once = resize.is_some();
        let renderer = Box::new(InspectTiles {
            atlas,
            submit: Box::new(move |size| {
                if std::mem::take(&mut fail_once) {
                    anyhow::bail!("simulate a failed submission");
                }
                if let Some(frame) = first_frame.take() {
                    frame.send(size).unwrap();
                }
                Ok(())
            }),
        });
        window
            .update(cx, |_, window, _| {
                if let Some(size) = resize {
                    // This frame starts before the asynchronous resize notification.
                    window.on_next_frame(move |window, _| {
                        window.resize(size);
                        window.set_headless_renderer(renderer).unwrap();
                    });
                } else {
                    window.set_headless_renderer(renderer).unwrap();
                }
            })
            .unwrap();
        let expected = resize.unwrap_or(original).to_device_pixels(1.);
        assert_eq!(submitted.await.unwrap(), expected);
        assert!(previous.upgrade().is_none(), "retained the previous atlas");
        previous = installed;
    }
}

async fn check_submission_retries(cx: &mut AsyncApp, window: WindowHandle<HeadlessView>) {
    let attempts = Rc::new(Cell::new(0));
    let renderer = InspectTiles {
        atlas: Rc::default(),
        submit: Box::new({
            let attempts = attempts.clone();
            move |_| {
                attempts.set(attempts.get() + 1);
                anyhow::bail!("simulate a persistent failure")
            }
        }),
    };
    window
        .update(cx, |_, window, _| {
            window.set_headless_renderer(Box::new(renderer)).unwrap();
        })
        .unwrap();

    for expected in [2, 4] {
        if expected == 4 {
            window.update(cx, |_, window, _| window.refresh()).unwrap();
        }
        // Callback-only frames must stop resubmitting after the first retry.
        for _ in 0..4 {
            let (send, frame) = oneshot::channel();
            window
                .update(cx, |_, window, _| {
                    window.on_next_frame(move |_, _| send.send(()).unwrap());
                })
                .unwrap();
            frame.await.unwrap();
        }
        assert_eq!(attempts.get(), expected, "one retry per new draw");
    }
}
