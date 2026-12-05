//! iced's keys -> the engine's two key numbers (Windows key code, XKB key code), so a
//! site sees the right `keyCode` and `code`. Generated 2026-11-21 from Chromium's own
//! tables, read at its source: `ui/events/keycodes/dom/dom_code_data.inc` (the XKB
//! column, matched to iced's `Code` by its DOM name) and `dom_us_layout_data.h` +
//! `keyboard_codes_posix.h` (the US layout's Windows code). 163 of iced's 194 codes;
//! the rest (F25-F35, memory keys, Hiragana...) send nothing.
use iced::keyboard::key::{Code, Physical};

/// (Windows key code, XKB key code), or None for a key the engine has no number for.
pub fn codes(key: Physical) -> Option<(i32, i32)> {
    let Physical::Code(code) = key else { return None };
    Some(match code {
        Code::Backquote => (0xc0, 0x31),
        Code::Backslash => (0xdc, 0x33),
        Code::BracketLeft => (0xdb, 0x22),
        Code::BracketRight => (0xdd, 0x23),
        Code::Comma => (0xbc, 0x3b),
        Code::Digit0 => (0x30, 0x13),
        Code::Digit1 => (0x31, 0x0a),
        Code::Digit2 => (0x32, 0x0b),
        Code::Digit3 => (0x33, 0x0c),
        Code::Digit4 => (0x34, 0x0d),
        Code::Digit5 => (0x35, 0x0e),
        Code::Digit6 => (0x36, 0x0f),
        Code::Digit7 => (0x37, 0x10),
        Code::Digit8 => (0x38, 0x11),
        Code::Digit9 => (0x39, 0x12),
        Code::Equal => (0xbb, 0x15),
        Code::IntlBackslash => (0xe2, 0x5e),
        Code::IntlRo => (0xe2, 0x61),
        Code::IntlYen => (0xdc, 0x84),
        Code::KeyA => (0x41, 0x26),
        Code::KeyB => (0x42, 0x38),
        Code::KeyC => (0x43, 0x36),
        Code::KeyD => (0x44, 0x28),
        Code::KeyE => (0x45, 0x1a),
        Code::KeyF => (0x46, 0x29),
        Code::KeyG => (0x47, 0x2a),
        Code::KeyH => (0x48, 0x2b),
        Code::KeyI => (0x49, 0x1f),
        Code::KeyJ => (0x4a, 0x2c),
        Code::KeyK => (0x4b, 0x2d),
        Code::KeyL => (0x4c, 0x2e),
        Code::KeyM => (0x4d, 0x3a),
        Code::KeyN => (0x4e, 0x39),
        Code::KeyO => (0x4f, 0x20),
        Code::KeyP => (0x50, 0x21),
        Code::KeyQ => (0x51, 0x18),
        Code::KeyR => (0x52, 0x1b),
        Code::KeyS => (0x53, 0x27),
        Code::KeyT => (0x54, 0x1c),
        Code::KeyU => (0x55, 0x1e),
        Code::KeyV => (0x56, 0x37),
        Code::KeyW => (0x57, 0x19),
        Code::KeyX => (0x58, 0x35),
        Code::KeyY => (0x59, 0x1d),
        Code::KeyZ => (0x5a, 0x34),
        Code::Minus => (0xbd, 0x14),
        Code::Period => (0xbe, 0x3c),
        Code::Quote => (0xde, 0x30),
        Code::Semicolon => (0xba, 0x2f),
        Code::Slash => (0xbf, 0x3d),
        Code::AltLeft => (0xa4, 0x40),
        Code::AltRight => (0xa5, 0x6c),
        Code::Backspace => (0x08, 0x16),
        Code::CapsLock => (0x14, 0x42),
        Code::ContextMenu => (0x5d, 0x87),
        Code::ControlLeft => (0xa2, 0x25),
        Code::ControlRight => (0xa3, 0x69),
        Code::Enter => (0x0d, 0x24),
        Code::SuperLeft => (0x5b, 0x85),
        Code::SuperRight => (0x5c, 0x86),
        Code::ShiftLeft => (0xa0, 0x32),
        Code::ShiftRight => (0xa1, 0x3e),
        Code::Space => (0x20, 0x41),
        Code::Tab => (0x09, 0x17),
        Code::Convert => (0x1c, 0x64),
        Code::KanaMode => (0x15, 0x65),
        Code::Lang1 => (0x15, 0x82),
        Code::Lang2 => (0x19, 0x83),
        Code::Lang3 => (0x00, 0x62), // no Windows code
        Code::Lang4 => (0x00, 0x63), // no Windows code
        Code::Lang5 => (0x00, 0x5d), // no Windows code
        Code::NonConvert => (0x1d, 0x66),
        Code::Delete => (0x2e, 0x77),
        Code::End => (0x23, 0x73),
        Code::Help => (0x2f, 0x92),
        Code::Home => (0x24, 0x6e),
        Code::Insert => (0x2d, 0x76),
        Code::PageDown => (0x22, 0x75),
        Code::PageUp => (0x21, 0x70),
        Code::ArrowDown => (0x28, 0x74),
        Code::ArrowLeft => (0x25, 0x71),
        Code::ArrowRight => (0x27, 0x72),
        Code::ArrowUp => (0x26, 0x6f),
        Code::NumLock => (0x90, 0x4d),
        Code::Numpad0 => (0x60, 0x5a),
        Code::Numpad1 => (0x61, 0x57),
        Code::Numpad2 => (0x62, 0x58),
        Code::Numpad3 => (0x63, 0x59),
        Code::Numpad4 => (0x64, 0x53),
        Code::Numpad5 => (0x65, 0x54),
        Code::Numpad6 => (0x66, 0x55),
        Code::Numpad7 => (0x67, 0x4f),
        Code::Numpad8 => (0x68, 0x50),
        Code::Numpad9 => (0x69, 0x51),
        Code::NumpadAdd => (0x6b, 0x56),
        Code::NumpadComma => (0xbc, 0x81),
        Code::NumpadDecimal => (0x6e, 0x5b),
        Code::NumpadDivide => (0x6f, 0x6a),
        Code::NumpadEnter => (0x0d, 0x68),
        Code::NumpadEqual => (0x00, 0x7d), // no Windows code
        Code::NumpadMultiply => (0x6a, 0x3f),
        Code::NumpadParenLeft => (0x00, 0xbb),  // no Windows code
        Code::NumpadParenRight => (0x00, 0xbc), // no Windows code
        Code::NumpadSubtract => (0x6d, 0x52),
        Code::Escape => (0x1b, 0x09),
        Code::Fn => (0xff, 0x1d8),
        Code::PrintScreen => (0x2c, 0x6b),
        Code::ScrollLock => (0x91, 0x4e),
        Code::Pause => (0x13, 0x7f),
        Code::BrowserBack => (0xa6, 0xa6),
        Code::BrowserFavorites => (0xab, 0xa4),
        Code::BrowserForward => (0xa7, 0xa7),
        Code::BrowserHome => (0xac, 0xb4),
        Code::BrowserRefresh => (0xa8, 0xb5),
        Code::BrowserSearch => (0xaa, 0xe1),
        Code::BrowserStop => (0xa9, 0x88),
        Code::Eject => (0x00, 0xa9), // no Windows code
        Code::LaunchApp1 => (0xb6, 0x98),
        Code::LaunchApp2 => (0xb7, 0x94),
        Code::LaunchMail => (0xb4, 0xa3),
        Code::MediaPlayPause => (0xb3, 0xac),
        Code::MediaSelect => (0xb5, 0xb3),
        Code::MediaStop => (0xb2, 0xae),
        Code::MediaTrackNext => (0xb0, 0xab),
        Code::MediaTrackPrevious => (0xb1, 0xad),
        Code::Power => (0x98, 0x7c),
        Code::Sleep => (0x5f, 0x96),
        Code::AudioVolumeDown => (0xae, 0x7a),
        Code::AudioVolumeMute => (0xad, 0x79),
        Code::AudioVolumeUp => (0xaf, 0x7b),
        Code::WakeUp => (0x00, 0x97), // no Windows code
        Code::Again => (0x00, 0x89),  // no Windows code
        Code::Copy => (0x00, 0x8d),   // no Windows code
        Code::Cut => (0x00, 0x91),    // no Windows code
        Code::Find => (0x00, 0x90),   // no Windows code
        Code::Open => (0x2b, 0x8e),
        Code::Paste => (0x00, 0x8f), // no Windows code
        Code::Select => (0x29, 0x8c),
        Code::Undo => (0x00, 0x8b), // no Windows code
        Code::F1 => (0x70, 0x43),
        Code::F2 => (0x71, 0x44),
        Code::F3 => (0x72, 0x45),
        Code::F4 => (0x73, 0x46),
        Code::F5 => (0x74, 0x47),
        Code::F6 => (0x75, 0x48),
        Code::F7 => (0x76, 0x49),
        Code::F8 => (0x77, 0x4a),
        Code::F9 => (0x78, 0x4b),
        Code::F10 => (0x79, 0x4c),
        Code::F11 => (0x7a, 0x5f),
        Code::F12 => (0x7b, 0x60),
        Code::F13 => (0x7c, 0xbf),
        Code::F14 => (0x7d, 0xc0),
        Code::F15 => (0x7e, 0xc1),
        Code::F16 => (0x7f, 0xc2),
        Code::F17 => (0x80, 0xc3),
        Code::F18 => (0x81, 0xc4),
        Code::F19 => (0x82, 0xc5),
        Code::F20 => (0x83, 0xc6),
        Code::F21 => (0x84, 0xc7),
        Code::F22 => (0x85, 0xc8),
        Code::F23 => (0x86, 0xc9),
        Code::F24 => (0x87, 0xca),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_arrows_match_chromium() {
        // VKEY_A 0x41 / XKB 38; VKEY_1 0x31 / 10; VKEY_LEFT 0x25 / 113; VKEY_RETURN 0x0d / 36.
        assert_eq!(codes(Physical::Code(Code::KeyA)), Some((0x41, 0x26)));
        assert_eq!(codes(Physical::Code(Code::Digit1)), Some((0x31, 0x0a)));
        assert_eq!(codes(Physical::Code(Code::ArrowLeft)), Some((0x25, 0x71)));
        assert_eq!(codes(Physical::Code(Code::Enter)), Some((0x0d, 0x24)));
    }
}
