//! Pictures as letters (Notes Icons plan, step 1): the makers' filled Boxicons as one
//! font, each picture a letter from U+F101 on (`assets/boxicons/make.py`), its middle at
//! half Rubik's x-height and Rubik's line measures, so a picture sits in a line of words
//! like a letter: it wraps with them, takes their colour and leaves their line where it
//! was. Names as `:name:` codes take them (`fire`, no `bx-`), in `names`' order.

use iced::Font;

pub const FONT_TTF: &[u8] = include_bytes!("../assets/boxicons/boxicons-filled.ttf");
/// The font's own family name (its `name` table).
pub const FONT: Font = Font::with_name("boxicons-filled");
const NAMES: &str = include_str!("../assets/boxicons/names");
const FIRST: u32 = 0xF101;

/// Obsidian's picture after a web link (`public/external-link.svg`, a box with an arrow
/// out of it): Boxicons' nearest.
pub const WEB: &str = "arrow-out-up-right-square";

/// The letter of picture `name`; none for a name Boxicons doesn't have.
pub fn letter(name: &str) -> Option<char> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        return None;
    }
    NAMES.lines().position(|n| n == name).and_then(|i| char::from_u32(FIRST + i as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_to_letters() {
        assert_eq!(letter("8-ball"), Some('\u{f101}'), "the first");
        assert_eq!(letter("fire"), Some('\u{f424}'));
        assert!(letter(WEB).is_some());
        assert_eq!(NAMES.lines().count(), 1884);
        for no in ["", "Fire", "bx-fire", "fire ", "30", "no-such-picture"] {
            assert_eq!(letter(no), None, "{no:?}");
        }
    }
}
