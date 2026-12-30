use gpui::{PlatformKeyboardLayout, SharedString};
#[cfg(feature = "wayland")]
use std::ops::Range;

#[cfg(any(feature = "wayland", feature = "x11"))]
pub(crate) enum ImeInput {
    InsertText(String),
    CommitOnPointerPress(String),
    SetMarkedText(String, Option<std::ops::Range<usize>>),
    UnmarkText,
    DeleteText,
    #[cfg(feature = "wayland")]
    DeleteSurroundingText {
        before_length: usize,
        after_length: usize,
    },
    /// Empties the marked text, and leaves a field without any alone.
    #[cfg(feature = "x11")]
    ClearMarkedText,
}

#[cfg(any(feature = "wayland", feature = "x11"))]
impl ImeInput {
    /// An empty XIM preedit can arrive after a pointer press has ended the
    /// composition. The field may have a selection by then, which an empty
    /// `SetMarkedText` would delete.
    #[cfg(feature = "x11")]
    pub(crate) fn from_xim_preedit(
        text: String,
        selected_range: Option<std::ops::Range<usize>>,
    ) -> Self {
        if text.is_empty() {
            Self::ClearMarkedText
        } else {
            Self::SetMarkedText(text, selected_range)
        }
    }

    pub(crate) fn dispatch(self, handler: &mut gpui::PlatformInputHandler) {
        match self {
            Self::InsertText(text) => handler.replace_text_in_range(None, &text),
            Self::CommitOnPointerPress(text) => handler.commit_text_on_pointer_press(&text),
            Self::SetMarkedText(text, selection) => {
                handler.replace_and_mark_text_in_range(None, &text, selection);
            }
            Self::UnmarkText => handler.unmark_text(),
            #[cfg(feature = "wayland")]
            Self::DeleteSurroundingText {
                before_length,
                after_length,
            } => {
                delete_surrounding_text(handler, before_length, after_length);
            }
            Self::DeleteText => {
                if let Some(marked) = handler.marked_text_range() {
                    handler.replace_text_in_range(Some(marked), "");
                }
            }
            #[cfg(feature = "x11")]
            Self::ClearMarkedText => {
                if handler.marked_text_range().is_some() {
                    handler.replace_and_mark_text_in_range(None, "", None);
                }
            }
        }
    }
}

/// Applies a zwp_text_input_v3 `delete_surrounding_text` request. Its lengths
/// are UTF-8 bytes before the selection's start and after its end, counted
/// once the preedit is removed.
#[cfg(feature = "wayland")]
fn delete_surrounding_text(
    input_handler: &mut gpui::PlatformInputHandler,
    before_length: usize,
    after_length: usize,
) {
    if let Some(marked) = input_handler.marked_text_range() {
        input_handler.replace_text_in_range(Some(marked), "");
    }
    let Some(selection) = input_handler.selected_text_range(false) else {
        return;
    };
    let selection = selection.range;
    // Every UTF-16 code unit takes at least one UTF-8 byte, so reading as
    // many code units as the request has bytes covers it.
    let editable_range = input_handler
        .text_input_editable_range()
        .unwrap_or(0..usize::MAX);
    if selection.start > selection.end
        || selection.start < editable_range.start
        || selection.end > editable_range.end
    {
        return;
    }
    let before_start = selection
        .start
        .saturating_sub(before_length)
        .max(editable_range.start);
    let after_end = selection
        .end
        .saturating_add(after_length)
        .min(editable_range.end);
    let mut adjusted = None;
    let text_before = input_handler.text_for_range(before_start..selection.start, &mut adjusted);
    if adjusted.is_some_and(|range| range.end != selection.start) {
        return;
    }
    let mut adjusted = None;
    let text_after = input_handler.text_for_range(selection.end..after_end, &mut adjusted);
    if adjusted.is_some_and(|range| range.start != selection.end) {
        return;
    }
    let Some((before, after)) = surrounding_text_deletion(
        &selection,
        &text_before.unwrap_or_default(),
        before_length,
        &text_after.unwrap_or_default(),
        after_length,
    ) else {
        return;
    };
    if before.start < editable_range.start || after.end > editable_range.end {
        return;
    }
    if before.is_empty() && after.is_empty() {
        return;
    }
    let new_selection = before.start..selection.end - before.len();
    // Delete after the selection first, so the range before it stays valid.
    if !after.is_empty() {
        input_handler.replace_text_in_range(Some(after), "");
    }
    if !before.is_empty() {
        input_handler.replace_text_in_range(Some(before), "");
    }
    if !selection.is_empty() {
        input_handler.set_selected_text_range(new_selection);
    }
}

/// The UTF-16 ranges around `selection` that a `delete_surrounding_text`
/// request removes, given the text just before and just after the selection.
/// Lengths past that text stop at its edge; a length that ends inside a
/// character is rejected.
#[cfg(feature = "wayland")]
fn surrounding_text_deletion(
    selection: &Range<usize>,
    text_before: &str,
    before_length: usize,
    text_after: &str,
    after_length: usize,
) -> Option<(Range<usize>, Range<usize>)> {
    let before = text_before.get(text_before.len().saturating_sub(before_length)..)?;
    let after = text_after.get(..after_length.min(text_after.len()))?;
    let before_start = selection.start.checked_sub(before.encode_utf16().count())?;
    let after_end = selection.end.checked_add(after.encode_utf16().count())?;
    Some((before_start..selection.start, selection.end..after_end))
}

#[derive(Clone)]
pub(crate) struct LinuxKeyboardLayout {
    name: SharedString,
}

impl PlatformKeyboardLayout for LinuxKeyboardLayout {
    fn id(&self) -> &str {
        &self.name
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl LinuxKeyboardLayout {
    pub(crate) fn new(name: SharedString) -> Self {
        Self { name }
    }
}

#[cfg(all(test, feature = "x11"))]
mod tests {
    use super::ImeInput;
    use gpui::{
        App, Bounds, Empty, InputHandler, Pixels, PlatformInputHandler, Point, TestAppContext,
        UTF16Selection, Window,
    };
    use std::{cell::RefCell, ops::Range, rc::Rc};

    /// An ASCII field, so that bytes and UTF-16 units agree.
    #[derive(Clone, Debug, PartialEq)]
    struct Field {
        text: String,
        selected: Range<usize>,
        marked: Option<Range<usize>>,
    }

    #[derive(Debug, PartialEq)]
    enum Edit {
        Replace,
        ReplaceAndMark(Option<Range<usize>>),
    }

    #[derive(Clone)]
    struct Handler {
        field: Rc<RefCell<Field>>,
        edits: Rc<RefCell<Vec<Edit>>>,
    }

    impl Handler {
        fn replace(&self, range: Option<Range<usize>>, text: &str, mark: bool) {
            let mut field = self.field.borrow_mut();
            let range = range
                .or(field.marked.take())
                .unwrap_or(field.selected.clone());
            field.text.replace_range(range.clone(), text);
            let end = range.start + text.len();
            field.selected = end..end;
            field.marked = (mark && !text.is_empty()).then_some(range.start..end);
        }
    }

    impl InputHandler for Handler {
        fn selected_text_range(
            &mut self,
            _: bool,
            _: &mut Window,
            _: &mut App,
        ) -> Option<UTF16Selection> {
            Some(UTF16Selection {
                range: self.field.borrow().selected.clone(),
                reversed: false,
            })
        }

        fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
            self.field.borrow().marked.clone()
        }

        fn text_for_range(
            &mut self,
            range: Range<usize>,
            _: &mut Option<Range<usize>>,
            _: &mut Window,
            _: &mut App,
        ) -> Option<String> {
            self.field.borrow().text.get(range).map(Into::into)
        }

        fn replace_text_in_range(
            &mut self,
            range: Option<Range<usize>>,
            text: &str,
            _: &mut Window,
            _: &mut App,
        ) {
            self.edits.borrow_mut().push(Edit::Replace);
            self.replace(range, text, false);
        }

        fn replace_and_mark_text_in_range(
            &mut self,
            range: Option<Range<usize>>,
            text: &str,
            selected_range: Option<Range<usize>>,
            _: &mut Window,
            _: &mut App,
        ) {
            self.edits
                .borrow_mut()
                .push(Edit::ReplaceAndMark(selected_range));
            self.replace(range, text, true);
        }

        fn unmark_text(&mut self, _: &mut Window, _: &mut App) {
            self.field.borrow_mut().marked = None;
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

    fn handler(cx: &mut TestAppContext, field: Field) -> (PlatformInputHandler, Handler) {
        let handler = Handler {
            field: Rc::new(RefCell::new(field)),
            edits: Rc::default(),
        };
        let window = cx.add_window(|_, _| Empty);
        let cx = window
            .update(cx, |_, window, cx| window.to_async(cx))
            .unwrap();
        (
            PlatformInputHandler::new(cx, Box::new(handler.clone())),
            handler,
        )
    }

    fn composing() -> Field {
        Field {
            text: "kanaABCDE".into(),
            selected: 4..4,
            marked: Some(0..4),
        }
    }

    #[gpui::test]
    fn clearing_the_preedit_after_a_press_keeps_the_selection(cx: &mut TestAppContext) {
        let (mut platform, handler) = handler(cx, composing());
        // A shift-click while composing: the press unmarks, the click selects,
        // and then the input method's answer to the reset arrives.
        ImeInput::UnmarkText.dispatch(&mut platform);
        handler.field.borrow_mut().selected = 4..9;
        ImeInput::from_xim_preedit(String::new(), None).dispatch(&mut platform);
        let expected = Field {
            text: "kanaABCDE".into(),
            selected: 4..9,
            marked: None,
        };
        assert_eq!(*handler.field.borrow(), expected);
        assert_eq!(*handler.edits.borrow(), []);
    }

    /// Fields may report `replace_text_in_range` as an edit of the document,
    /// which cancelling a composition is not.
    #[gpui::test]
    fn clearing_the_preedit_removes_the_marked_text(cx: &mut TestAppContext) {
        let (mut platform, handler) = handler(cx, composing());
        ImeInput::from_xim_preedit("kan".into(), Some(1..2)).dispatch(&mut platform);
        assert_eq!(handler.field.borrow().marked, Some(0..3));
        ImeInput::from_xim_preedit(String::new(), None).dispatch(&mut platform);
        let expected = Field {
            text: "ABCDE".into(),
            selected: 0..0,
            marked: None,
        };
        assert_eq!(*handler.field.borrow(), expected);
        assert_eq!(
            *handler.edits.borrow(),
            [Edit::ReplaceAndMark(Some(1..2)), Edit::ReplaceAndMark(None)]
        );
    }
}

#[cfg(all(test, feature = "wayland"))]
mod surrounding_text_deletion_tests {
    use super::surrounding_text_deletion;

    #[test]
    fn converts_byte_lengths_to_utf16_ranges() {
        assert_eq!(
            surrounding_text_deletion(&(5..5), "hello", 2, " world", 3),
            Some((3..5, 5..8))
        );
        // "é" is two bytes and one code unit, "😀" four bytes and two.
        assert_eq!(
            surrounding_text_deletion(&(3..3), "aé", 2, "😀b", 4),
            Some((2..3, 3..5))
        );
    }

    #[test]
    fn keeps_the_selection() {
        assert_eq!(
            surrounding_text_deletion(&(2..4), "ab", 1, "ef", 1),
            Some((1..2, 4..5))
        );
    }

    #[test]
    fn stops_at_the_edge_of_the_text() {
        assert_eq!(
            surrounding_text_deletion(&(2..2), "ab", 10, "", 10),
            Some((0..2, 2..2))
        );
        assert_eq!(
            surrounding_text_deletion(&(0..0), "", 0, "", 0),
            Some((0..0, 0..0))
        );
    }

    #[test]
    fn rejects_overflowing_offsets() {
        let end = usize::MAX;
        assert_eq!(surrounding_text_deletion(&(end..end), "", 0, "a", 1), None);
        assert_eq!(surrounding_text_deletion(&(0..0), "a", 1, "", 0), None);
    }

    #[test]
    fn rejects_lengths_inside_a_character() {
        assert_eq!(surrounding_text_deletion(&(1..1), "é", 1, "", 0), None);
        assert_eq!(surrounding_text_deletion(&(0..0), "", 0, "😀", 2), None);
    }
}
