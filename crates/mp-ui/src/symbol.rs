//! Apple's SF Symbols, drawn as letters of Apple's SF Pro (Apple Look step 19, his pick
//! 2026-12-11: "Apple's symbols drawn from the SF Pro font at run time"): the font holds
//! every symbol at a private-use code, its `.medium` glyph by default, and Apple's menu bar
//! draws its status symbols as such letters ("[symbol]" SF Pro Semibold 13 / 16 in a 16
//! box, the Apple Sheet's `Menu Bar`). No picture file: SF Pro is Apple's, fetched by
//! `fonts/fetch.sh`, never in git.
//!
//! The codes: Apple's fonts no longer name their symbols (the name table, `symp`, is
//! sealed). A code is stable across font versions once given (the 2020 list of
//! `@rmccue/sfsymbols` 0.0.2 and the KDE Tahoe project's 2020 font agree on 26 of 27 names
//! and our 2026 file holds each), so each const below is that list's code, or for a newer
//! symbol found by eye on a contact sheet of our file; every one drawn and checked once
//! (2026-12-11). A renamed symbol keeps its code (Apple's `legacy_aliases.strings`:
//! `speaker.3.fill` = `speaker.wave.3.fill`). Bluetooth is not in Apple's current fonts.

use iced::advanced::text::{self, Renderer as _};
use iced::alignment::Vertical;
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size};

use crate::style::Role;

/// `keyboard`
pub const KEYBOARD: char = '\u{1001F3}';
/// `gear` (the KDE project's pick for Settings)
pub const GEAR: char = '\u{10035F}';
/// `bell`
pub const BELL: char = '\u{1002D9}';
/// `wifi`, `wifi.slash`, and the KDE project's wired network (its "network adapter")
pub const WIFI: char = '\u{100647}';
pub const WIFI_SLASH: char = '\u{100648}';
pub const WIRED: char = '\u{10097E}';
/// `speaker.slash.fill`, `speaker.wave.1.fill`, `speaker.wave.3.fill`
pub const SPEAKER_SLASH: char = '\u{1002A3}';
pub const SPEAKER_WAVE_1: char = '\u{1002A5}';
pub const SPEAKER_WAVE_3: char = '\u{1002A9}';
/// The sky: `sun.max.fill`, `moon.fill`, `cloud.sun.fill`, `cloud.moon.fill`,
/// `cloud.fill`, `cloud.fog.fill`, `cloud.rain.fill`, `cloud.snow.fill`, `cloud.bolt.fill`
pub const SUN: char = '\u{1001AE}';
pub const MOON: char = '\u{1001BA}';
pub const CLOUD_SUN: char = '\u{1001D5}';
pub const CLOUD_MOON: char = '\u{1001DB}';
pub const CLOUD: char = '\u{1001C3}';
pub const FOG: char = '\u{1001CB}';
pub const RAIN: char = '\u{1001C7}';
pub const SNOW: char = '\u{1001CF}';
pub const BOLT: char = '\u{1001D3}';
/// Kinds of program: `globe`, `printer.fill`, `shield.fill`, `bubble.left.fill`,
/// `archivebox.fill`, `chevron.left.slash.chevron.right`, `square.and.pencil`,
/// `music.note`, `mic.fill`, `gamecontroller.fill`, `folder.fill`, `terminal.fill`
/// (by eye), `wrench.fill`, `waveform.path.ecg`, `slider.horizontal.3`, `film.fill`,
/// `play.rectangle.fill`, `video.fill`, `hammer.fill`, `photo.fill.on.rectangle.fill`,
/// `tv.fill`, `server.rack` (by eye), `doc.on.clipboard.fill`
pub const GLOBE: char = '\u{1001AA}';
pub const PRINTER: char = '\u{10039B}';
pub const SHIELD: char = '\u{100667}';
pub const BUBBLE: char = '\u{10032B}';
pub const ARCHIVE: char = '\u{10022E}';
pub const CODE: char = '\u{10065A}';
pub const PENCIL: char = '\u{10020E}';
pub const MUSIC: char = '\u{10046A}';
pub const MIC: char = '\u{1002B1}';
pub const GAME: char = '\u{1006F9}';
pub const FOLDER: char = '\u{100216}';
pub const TERMINAL: char = '\u{100A8F}';
pub const WRENCH: char = '\u{100396}';
pub const PULSE: char = '\u{10071F}';
pub const SLIDERS: char = '\u{100306}';
pub const FILM: char = '\u{1003B7}';
pub const PLAY: char = '\u{10029A}';
pub const VIDEO: char = '\u{10034A}';
pub const HAMMER: char = '\u{100645}';
pub const PHOTOS: char = '\u{1003EC}';
pub const TV: char = '\u{1004B6}';
pub const SERVER: char = '\u{100AAC}';
pub const CLIPBOARD: char = '\u{100244}';

/// `symbol` in `role` (Apple's bar: `style::BAR_TEXT`), centred on a box `wide` across and
/// the role's line tall: Apple's symbol box, the glyph drawn whole even when wider.
pub fn text<'a>(symbol: char, role: Role, wide: f32) -> iced::widget::Text<'a> {
    iced::widget::text(symbol.to_string()).font(role.font()).size(role.size).line_height(text::LineHeight::Absolute(Pixels(role.line))).width(wide).align_x(iced::alignment::Horizontal::Center).wrapping(text::Wrapping::None)
}

/// `text` painted by hand in `ink`, its box at `at` (a self-drawn part: the bar's
/// workspaces).
pub fn paint(renderer: &mut Renderer, symbol: char, role: Role, wide: f32, at: Point, ink: Color, clip: Rectangle) {
    let t = text::Text {
        content: symbol.to_string(),
        bounds: Size::new(wide, role.line),
        size: Pixels(role.size),
        line_height: text::LineHeight::Absolute(Pixels(role.line)),
        font: role.font(),
        align_x: text::Alignment::Center,
        align_y: Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    };
    renderer.fill_text(t, Point::new(at.x + wide / 2.0, at.y), ink, clip);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every code above is a glyph in Apple's file (a wrong code draws a blank box): read
    /// off its `cmap` (format 12, the one holding codes past U+FFFF).
    #[test]
    fn every_symbol_is_in_apples_font() {
        const ALL: [char; 44] = [
            KEYBOARD,
            GEAR,
            BELL,
            WIFI,
            WIFI_SLASH,
            WIRED,
            SPEAKER_SLASH,
            SPEAKER_WAVE_1,
            SPEAKER_WAVE_3,
            SUN,
            MOON,
            CLOUD_SUN,
            CLOUD_MOON,
            CLOUD,
            FOG,
            RAIN,
            SNOW,
            BOLT,
            GLOBE,
            PRINTER,
            SHIELD,
            BUBBLE,
            ARCHIVE,
            CODE,
            PENCIL,
            MUSIC,
            MIC,
            GAME,
            FOLDER,
            TERMINAL,
            WRENCH,
            PULSE,
            SLIDERS,
            FILM,
            PLAY,
            VIDEO,
            HAMMER,
            PHOTOS,
            TV,
            SERVER,
            CLIPBOARD,
            WIFI,
            BELL,
            GEAR,
        ];
        let f = std::fs::read(format!("{}/fonts/out/SF-Pro-Text-Semibold.otf", env!("CARGO_MANIFEST_DIR"))).expect("SF Pro: run crates/mp-ui/fonts/fetch.sh");
        let u16_ = |o: usize| usize::from(u16::from_be_bytes([f[o], f[o + 1]]));
        let u32_ = |o: usize| u32::from_be_bytes([f[o], f[o + 1], f[o + 2], f[o + 3]]) as usize;
        let cmap = (0..u16_(4)).map(|i| 12 + 16 * i).find(|&r| &f[r..r + 4] == b"cmap").map(|r| u32_(r + 8)).expect("cmap");
        let sub = (0..u16_(cmap + 2)).map(|i| cmap + u32_(cmap + 4 + 8 * i + 4)).find(|&s| u16_(s) == 12).expect("format 12");
        let groups: Vec<(usize, usize)> = (0..u32_(sub + 12)).map(|i| sub + 16 + 12 * i).map(|g| (u32_(g), u32_(g + 4))).collect();
        for c in ALL {
            assert!(groups.iter().any(|&(a, b)| (a..=b).contains(&(c as usize))), "U+{:X} is not in SF Pro", c as u32);
        }
        // And a code the font lacks fails (Bluetooth, U+10045B, left Apple's fonts).
        assert!(!groups.iter().any(|&(a, b)| (a..=b).contains(&0x10045B)));
    }
}
