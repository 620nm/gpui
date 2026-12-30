mod dispatcher;
mod display_connection;
mod keyboard;
mod platform;
#[cfg(any(feature = "wayland", feature = "x11"))]
mod power;
mod system_notifications;
#[cfg(feature = "text-system")]
mod text_system;
#[cfg(feature = "wayland")]
mod wayland;
#[cfg(feature = "x11")]
mod x11;

#[cfg(any(feature = "wayland", feature = "x11"))]
mod xdg_desktop_portal;

pub(crate) use dispatcher::*;
pub(crate) use display_connection::{Backend, DisplayConnection, select_backend};
pub(crate) use keyboard::*;
pub(crate) use platform::*;
#[cfg(feature = "text-system")]
pub(crate) use text_system::*;
#[cfg(feature = "wayland")]
pub(crate) use wayland::*;
#[cfg(feature = "x11")]
pub(crate) use x11::*;

use std::rc::Rc;

use gpui::WindowingModes;

/// Returns the default platform implementation for the current OS.
///
/// A windowed platform connects to the display server the process environment names, or starts
/// headless when it names none, and can switch between those modes later. A headless platform
/// stays headless.
pub fn current_platform(headless: bool) -> Rc<dyn gpui::Platform> {
    if headless || std::env::var_os("GPUI_HEADLESS").is_some() {
        linux_platform(WindowingModes::HEADLESS)
    } else {
        linux_platform(WindowingModes::all())
    }
}

/// Returns a platform for `gpui::VisualTestAppContext`, already connected to a display server.
///
/// # Panics
///
/// Panics if the process environment names no supported display server or it can't be reached.
#[cfg(feature = "test-support")]
pub fn visual_test_platform() -> Rc<dyn gpui::Platform> {
    Rc::new(LinuxPlatform::connected_for_visual_test())
}

/// Returns a platform that may switch among `allowed_modes`.
///
/// It starts windowed in the process's own environment, or headless if that names no allowed
/// display server. Set another initial mode with [`gpui::Application::with_windowing`].
pub fn linux_platform(allowed_modes: WindowingModes) -> Rc<dyn gpui::Platform> {
    Rc::new(LinuxPlatform::new(allowed_modes))
}

#[cfg(any(feature = "wayland", feature = "x11"))]
fn filter_window_input(input: gpui::PlatformInput, blocked: bool) -> Option<gpui::PlatformInput> {
    use gpui::{PlatformInput, TouchPhase};

    if !blocked {
        return Some(input);
    }

    // A touch may have started before the dialog opened. Retire its ID
    // without letting a release trigger a tap behind the dialog.
    let PlatformInput::Touch(mut touch) = input else {
        return None;
    };
    match touch.phase {
        TouchPhase::Started | TouchPhase::Moved => None,
        TouchPhase::Ended | TouchPhase::Cancelled => {
            touch.phase = TouchPhase::Cancelled;
            Some(PlatformInput::Touch(touch))
        }
    }
}

#[cfg(all(test, any(feature = "wayland", feature = "x11")))]
mod tests {
    use super::filter_window_input;
    use gpui::{
        PlatformInput, TestAppContext, TouchEvent, TouchId, TouchPhase, Window, div, point,
        prelude::*, px,
    };

    struct TapTarget(usize);

    impl Render for TapTarget {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .id("target")
                .on_click(cx.listener(|this, _, _, _| this.0 += 1))
        }
    }

    #[gpui::test]
    fn a_touch_ending_behind_a_dialog_does_not_block_the_next_tap(cx: &mut TestAppContext) {
        let (target, mut cx) = cx.add_window_view(|_, _| TapTarget(0));
        cx.update(|window, cx| {
            window.draw(cx);
            for (index, termination) in [TouchPhase::Ended, TouchPhase::Cancelled]
                .into_iter()
                .enumerate()
            {
                let first = TouchId(index as u64 * 2);
                let next = TouchId(first.0 + 1);
                for (id, phase, blocked) in [
                    (first, TouchPhase::Started, false),
                    (first, termination, true),
                    (next, TouchPhase::Started, false),
                    (next, TouchPhase::Ended, false),
                ] {
                    let input = PlatformInput::Touch(TouchEvent {
                        id,
                        phase,
                        position: point(px(10.), px(10.)),
                        predicted_position: None,
                        force: None,
                        timestamp: None,
                    });
                    if let Some(input) = filter_window_input(input, blocked) {
                        window.dispatch_event(input, cx);
                    }
                    if blocked {
                        assert_eq!(target.read(cx).0, index, "blocked touch produced a tap");
                    }
                }
                assert_eq!(target.read(cx).0, index + 1, "next tap was lost");
            }
        });
    }
}
