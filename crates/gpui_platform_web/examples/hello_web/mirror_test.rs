use gpui::{
    AccessibleAction, App, Bounds, Context, FocusHandle, InputHandler, Pixels, Point, Role,
    TextInputConfiguration, UTF16Selection, Window, WindowOptions, canvas, div, prelude::*,
};
use std::ops::Range;

#[derive(Clone, Copy)]
struct Field {
    text: &'static str,
    secret: bool,
}

impl InputHandler for Field {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        let end = self.text.len();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        // The fixture uses ASCII so UTF-16 offsets are also byte offsets.
        let range = range.start..range.end.min(self.text.len());
        *adjusted = Some(range.clone());
        self.text.get(range).map(str::to_owned)
    }

    fn text_input_configuration(&mut self, _: &mut Window, _: &mut App) -> TextInputConfiguration {
        TextInputConfiguration {
            secret: self.secret,
            ..Default::default()
        }
    }

    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut App) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
}

struct MirrorTest {
    fields: Vec<(FocusHandle, Field)>,
}

impl Render for MirrorTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let fields = self.fields.iter().cloned().map(|(focus, field)| {
            div()
                .id(field.text)
                .track_focus(&focus)
                .role(if field.secret {
                    Role::PasswordInput
                } else {
                    Role::TextInput
                })
                .aria_label(field.text)
                .on_a11y_action(AccessibleAction::Click, {
                    let focus = focus.clone();
                    move |_, window, cx| window.focus(&focus, cx)
                })
                .h_8()
                .child(canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| window.handle_input(&focus, field, cx),
                ))
        });
        div().size_full().children(fields)
    }
}

fn main() {
    gpui_platform::web_init();
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| {
                let fields: Vec<_> = [
                    ("one", false),
                    ("second", false),
                    ("third", true),
                    ("four", true),
                ]
                .into_iter()
                .map(|(text, secret)| (cx.focus_handle(), Field { text, secret }))
                .collect();
                if let Some((first, _)) = fields.first() {
                    window.focus(first, cx);
                }
                MirrorTest { fields }
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
