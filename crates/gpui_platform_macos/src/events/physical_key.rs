//! AppKit virtual key codes (HIToolbox/Events.h) to W3C KeyboardEvent.code positions.

use core_graphics::event::{CGKeyCode, KeyCode};
use gpui::PhysicalKey;

const ISO_SECTION: CGKeyCode = 0x0a;
const ANSI_GRAVE: CGKeyCode = 0x32;
const KEYBOARD_ISO: u32 = u32::from_be_bytes(*b"ISO ");

// Carbon, HIToolbox/Keyboards.h
unsafe extern "C" {
    fn KBGetLayoutType(keyboard_type: i16) -> u32;
}

pub(super) fn from_key_code(code: CGKeyCode) -> Option<PhysicalKey> {
    Some(match code {
        KeyCode::RETURN => PhysicalKey::Enter,
        KeyCode::TAB => PhysicalKey::Tab,
        KeyCode::SPACE => PhysicalKey::Space,
        KeyCode::DELETE => PhysicalKey::Backspace,
        KeyCode::ESCAPE => PhysicalKey::Escape,
        KeyCode::COMMAND => PhysicalKey::MetaLeft,
        KeyCode::RIGHT_COMMAND => PhysicalKey::MetaRight,
        KeyCode::SHIFT => PhysicalKey::ShiftLeft,
        KeyCode::RIGHT_SHIFT => PhysicalKey::ShiftRight,
        KeyCode::CAPS_LOCK => PhysicalKey::CapsLock,
        KeyCode::OPTION => PhysicalKey::AltLeft,
        KeyCode::RIGHT_OPTION => PhysicalKey::AltRight,
        KeyCode::CONTROL => PhysicalKey::ControlLeft,
        KeyCode::RIGHT_CONTROL => PhysicalKey::ControlRight,
        KeyCode::FUNCTION => PhysicalKey::Fn,
        KeyCode::VOLUME_UP => PhysicalKey::AudioVolumeUp,
        KeyCode::VOLUME_DOWN => PhysicalKey::AudioVolumeDown,
        KeyCode::MUTE => PhysicalKey::AudioVolumeMute,
        KeyCode::F1 => PhysicalKey::F1,
        KeyCode::F2 => PhysicalKey::F2,
        KeyCode::F3 => PhysicalKey::F3,
        KeyCode::F4 => PhysicalKey::F4,
        KeyCode::F5 => PhysicalKey::F5,
        KeyCode::F6 => PhysicalKey::F6,
        KeyCode::F7 => PhysicalKey::F7,
        KeyCode::F8 => PhysicalKey::F8,
        KeyCode::F9 => PhysicalKey::F9,
        KeyCode::F10 => PhysicalKey::F10,
        KeyCode::F11 => PhysicalKey::F11,
        KeyCode::F12 => PhysicalKey::F12,
        KeyCode::F13 => PhysicalKey::F13,
        KeyCode::F14 => PhysicalKey::F14,
        KeyCode::F15 => PhysicalKey::F15,
        KeyCode::F16 => PhysicalKey::F16,
        KeyCode::F17 => PhysicalKey::F17,
        KeyCode::F18 => PhysicalKey::F18,
        KeyCode::F19 => PhysicalKey::F19,
        KeyCode::F20 => PhysicalKey::F20,
        KeyCode::HELP => PhysicalKey::Insert,
        KeyCode::HOME => PhysicalKey::Home,
        KeyCode::PAGE_UP => PhysicalKey::PageUp,
        KeyCode::FORWARD_DELETE => PhysicalKey::Delete,
        KeyCode::END => PhysicalKey::End,
        KeyCode::PAGE_DOWN => PhysicalKey::PageDown,
        KeyCode::LEFT_ARROW => PhysicalKey::ArrowLeft,
        KeyCode::RIGHT_ARROW => PhysicalKey::ArrowRight,
        KeyCode::DOWN_ARROW => PhysicalKey::ArrowDown,
        KeyCode::UP_ARROW => PhysicalKey::ArrowUp,
        0x6e => PhysicalKey::ContextMenu,
        ISO_SECTION | ANSI_GRAVE => {
            // SAFETY: Carbon accepts the hardware keyboard type returned by LMGetKbdType.
            let layout = unsafe { KBGetLayoutType(i16::try_from(crate::LMGetKbdType()).ok()?) };
            section_or_grave(code, layout)
        }
        _ => return typing_key(code),
    })
}

// The ISO keyboard driver swaps the key left of 1 with the key right of left Shift.
fn section_or_grave(code: CGKeyCode, layout: u32) -> PhysicalKey {
    let backquote = if layout == KEYBOARD_ISO {
        ISO_SECTION
    } else {
        ANSI_GRAVE
    };
    if code == backquote {
        PhysicalKey::Backquote
    } else {
        PhysicalKey::IntlBackslash
    }
}

fn typing_key(code: CGKeyCode) -> Option<PhysicalKey> {
    Some(match code {
        0x00 => PhysicalKey::KeyA,
        0x01 => PhysicalKey::KeyS,
        0x02 => PhysicalKey::KeyD,
        0x03 => PhysicalKey::KeyF,
        0x04 => PhysicalKey::KeyH,
        0x05 => PhysicalKey::KeyG,
        0x06 => PhysicalKey::KeyZ,
        0x07 => PhysicalKey::KeyX,
        0x08 => PhysicalKey::KeyC,
        0x09 => PhysicalKey::KeyV,
        0x0b => PhysicalKey::KeyB,
        0x0c => PhysicalKey::KeyQ,
        0x0d => PhysicalKey::KeyW,
        0x0e => PhysicalKey::KeyE,
        0x0f => PhysicalKey::KeyR,
        0x10 => PhysicalKey::KeyY,
        0x11 => PhysicalKey::KeyT,
        0x12 => PhysicalKey::Digit1,
        0x13 => PhysicalKey::Digit2,
        0x14 => PhysicalKey::Digit3,
        0x15 => PhysicalKey::Digit4,
        0x16 => PhysicalKey::Digit6,
        0x17 => PhysicalKey::Digit5,
        0x18 => PhysicalKey::Equal,
        0x19 => PhysicalKey::Digit9,
        0x1a => PhysicalKey::Digit7,
        0x1b => PhysicalKey::Minus,
        0x1c => PhysicalKey::Digit8,
        0x1d => PhysicalKey::Digit0,
        0x1e => PhysicalKey::BracketRight,
        0x1f => PhysicalKey::KeyO,
        0x20 => PhysicalKey::KeyU,
        0x21 => PhysicalKey::BracketLeft,
        0x22 => PhysicalKey::KeyI,
        0x23 => PhysicalKey::KeyP,
        0x25 => PhysicalKey::KeyL,
        0x26 => PhysicalKey::KeyJ,
        0x27 => PhysicalKey::Quote,
        0x28 => PhysicalKey::KeyK,
        0x29 => PhysicalKey::Semicolon,
        0x2a => PhysicalKey::Backslash,
        0x2b => PhysicalKey::Comma,
        0x2c => PhysicalKey::Slash,
        0x2d => PhysicalKey::KeyN,
        0x2e => PhysicalKey::KeyM,
        0x2f => PhysicalKey::Period,
        0x41 => PhysicalKey::NumpadDecimal,
        0x43 => PhysicalKey::NumpadMultiply,
        0x45 => PhysicalKey::NumpadAdd,
        0x47 => PhysicalKey::NumLock,
        0x4b => PhysicalKey::NumpadDivide,
        0x4c => PhysicalKey::NumpadEnter,
        0x4e => PhysicalKey::NumpadSubtract,
        0x51 => PhysicalKey::NumpadEqual,
        0x52 => PhysicalKey::Numpad0,
        0x53 => PhysicalKey::Numpad1,
        0x54 => PhysicalKey::Numpad2,
        0x55 => PhysicalKey::Numpad3,
        0x56 => PhysicalKey::Numpad4,
        0x57 => PhysicalKey::Numpad5,
        0x58 => PhysicalKey::Numpad6,
        0x59 => PhysicalKey::Numpad7,
        0x5b => PhysicalKey::Numpad8,
        0x5c => PhysicalKey::Numpad9,
        0x5d => PhysicalKey::IntlYen,
        0x5e => PhysicalKey::IntlRo,
        0x5f => PhysicalKey::NumpadComma,
        0x66 => PhysicalKey::Lang2,
        0x68 => PhysicalKey::Lang1,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_key_codes_identify_positions_and_reject_unknown_codes() {
        assert_eq!(from_key_code(0x0d), Some(PhysicalKey::KeyW));
        assert_eq!(from_key_code(0x00), Some(PhysicalKey::KeyA));
        assert_eq!(from_key_code(0x01), Some(PhysicalKey::KeyS));
        assert_eq!(from_key_code(0x02), Some(PhysicalKey::KeyD));
        assert_eq!(from_key_code(0x7e), Some(PhysicalKey::ArrowUp));
        assert_eq!(from_key_code(0x35), Some(PhysicalKey::Escape));
        assert_eq!(from_key_code(0x24), Some(PhysicalKey::Enter));
        assert_eq!(from_key_code(0x5e), Some(PhysicalKey::IntlRo));
        assert_eq!(from_key_code(0x010d), None);
    }

    #[test]
    fn iso_keyboard_restores_the_backquote_and_extra_key_positions() {
        let ansi = u32::from_be_bytes(*b"ANSI");
        assert_eq!(section_or_grave(0x32, ansi), PhysicalKey::Backquote);
        assert_eq!(section_or_grave(0x0a, KEYBOARD_ISO), PhysicalKey::Backquote);
        assert_eq!(
            section_or_grave(0x32, KEYBOARD_ISO),
            PhysicalKey::IntlBackslash
        );
    }
}
