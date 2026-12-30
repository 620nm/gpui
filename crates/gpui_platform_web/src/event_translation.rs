use gpui::{Modifiers, ScrollDelta, TouchId, point, px};
use gpui_util::collections::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(crate) struct TouchIds {
    next: u64,
    active: FxHashMap<i32, TouchId>,
}

impl TouchIds {
    pub(crate) fn start(&mut self, pointer_id: i32) -> Option<TouchId> {
        let next = self.next.checked_add(1)?;
        let touch_id = TouchId(self.next);
        self.next = next;
        self.active.insert(pointer_id, touch_id);
        Some(touch_id)
    }

    pub(crate) fn active(&self, pointer_id: i32) -> Option<TouchId> {
        self.active.get(&pointer_id).copied()
    }

    pub(crate) fn end(&mut self, pointer_id: i32) -> Option<TouchId> {
        self.active.remove(&pointer_id)
    }
}

/// Drops Shift from symbol keystrokes, as GPUI's Linux platform does.
pub(crate) fn keystroke_modifiers(key: &str, mut modifiers: Modifiers) -> Modifiers {
    // Browsers report the shifted character as the key (Shift+1 arrives as `!`),
    // so keeping Shift would produce `shift-!`, which never matches a `!`
    // binding. Shift stays on letters, where it distinguishes case, and on named
    // keys such as `tab` and `enter`.
    if modifiers.shift && key.chars().count() == 1 && key.to_lowercase() == key.to_uppercase() {
        modifiers.shift = false;
    }
    modifiers
}

/// Converts a DOM `WheelEvent`'s deltas, which are positive when scrolling down
/// or right, using its `deltaMode` as the unit.
pub(crate) fn wheel_scroll_delta(delta_mode: u32, delta_x: f32, delta_y: f32) -> ScrollDelta {
    const DOM_DELTA_LINE: u32 = 1;
    const DOM_DELTA_PAGE: u32 = 2;

    match delta_mode {
        DOM_DELTA_LINE => ScrollDelta::Lines(point(-delta_x, -delta_y)),
        DOM_DELTA_PAGE => ScrollDelta::Pages(point(-delta_x, -delta_y)),
        _ => ScrollDelta::Pixels(point(px(-delta_x), px(-delta_y))),
    }
}

pub(crate) fn release_key(keys: &mut FxHashSet<String>, code: &str, command_released: bool) {
    keys.remove(code);
    // macOS browsers can omit keyup for keys released while Command is held.
    // Forget those keys so a later release in another element stays there.
    if command_released {
        keys.retain(|code| {
            matches!(
                code.as_str(),
                "ShiftLeft"
                    | "ShiftRight"
                    | "ControlLeft"
                    | "ControlRight"
                    | "AltLeft"
                    | "AltRight"
                    | "MetaLeft"
                    | "MetaRight"
                    | "CapsLock"
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_release_preserves_other_held_keys() {
        let mut keys = FxHashSet::default();
        keys.insert("KeyW".to_owned());
        keys.insert("ShiftLeft".to_owned());
        release_key(&mut keys, "KeyW", false);
        assert!(!keys.contains("KeyW"));
        assert!(keys.contains("ShiftLeft"));
        release_key(&mut keys, "KeyW", false);
        release_key(&mut keys, "ShiftLeft", false);
        assert!(keys.is_empty());
    }

    #[test]
    fn command_release_forgets_missing_keyups_but_preserves_modifiers() {
        let mut keys = FxHashSet::default();
        for code in ["KeyW", "ShiftLeft", "MetaLeft"] {
            keys.insert(code.to_owned());
        }
        release_key(&mut keys, "MetaLeft", true);
        assert!(!keys.contains("KeyW"));
        assert!(!keys.contains("MetaLeft"));
        assert!(keys.contains("ShiftLeft"));
    }

    #[test]
    fn browser_pointer_id_reuse_gets_a_new_touch_id() {
        let mut touch_ids = TouchIds::default();
        let first = touch_ids.start(7).expect("first touch id");
        let concurrent = touch_ids.start(8).expect("concurrent touch id");

        assert_ne!(first, concurrent);
        assert_eq!(touch_ids.active(7), Some(first));
        assert_eq!(touch_ids.end(7), Some(first));
        assert_eq!(touch_ids.active(7), None);

        let reused = touch_ids.start(7).expect("reused pointer touch id");
        assert_ne!(reused, first);
        assert_ne!(reused, concurrent);
    }

    #[test]
    fn wheel_delta_mode_selects_the_scroll_unit() {
        assert!(matches!(
            wheel_scroll_delta(0, 3., -4.),
            ScrollDelta::Pixels(delta) if delta == point(px(-3.), px(4.))
        ));
        assert!(matches!(
            wheel_scroll_delta(1, 3., -4.),
            ScrollDelta::Lines(delta) if delta == point(-3., 4.)
        ));
        assert!(matches!(
            wheel_scroll_delta(2, 0.5, -1.),
            ScrollDelta::Pages(delta) if delta == point(-0.5, 1.)
        ));
    }

    #[test]
    fn shift_is_dropped_only_from_symbol_keys() {
        let shift = Modifiers::shift();
        assert_eq!(keystroke_modifiers("!", shift), Modifiers::none());
        assert_eq!(keystroke_modifiers("?", shift), Modifiers::none());
        assert_eq!(keystroke_modifiers("a", shift), shift);
        assert_eq!(keystroke_modifiers("tab", shift), shift);
        let control_shift = Modifiers::control_shift();
        assert_eq!(
            keystroke_modifiers("!", control_shift),
            Modifiers::control()
        );
    }
}
