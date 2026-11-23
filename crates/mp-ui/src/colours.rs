//! The colour list mp-theme writes (`~/.config/mp-theme/colours.toml`): `mode`,
//! then one `[dark]` and one `[light]` section of `name = "#rrggbb"` lines. mp-theme
//! taps every M&P program that holds SIGUSR2 once it has written new ones (`hold` +
//! `changes`; the shell waits for it among its own signals).

use std::{fs, path::PathBuf};

use iced::futures::channel::mpsc;
use iced::{Color, Subscription};

/// The desktop's colours, a light and a dark set mp-theme writes: since 2026-11-21
/// Caelestia's, made from the wallpaper by its own helper, each place the colour
/// Caelestia paints its twin with (`crates/mp-theme`); the places and their names are
/// the Search browser's (Search Look, 2026-11-20). Two grounds: `ground`, every card (a
/// window, a pop-up, a menu, the music box), and `frame` round them (the top bar, the
/// gaps); the `side_` colours are for parts lying on the frame. Never put a frame
/// colour on a card.
#[derive(Debug, Clone, Copy)]
pub struct Colours {
    /// Every card: windows, pop-ups, menus (Search's page and popovers).
    pub ground: Color,
    /// Round the cards: the top bar, the gaps.
    pub frame: Color,
    /// Text.
    pub ink: Color,
    /// Quiet text; the pictures and words not picked.
    pub muted: Color,
    /// The faintest text; what is off.
    pub faint: Color,
    /// Lines only.
    pub hairline: Color,
    /// On a card: the picked one's block; a pill's track.
    pub wash: Color,
    /// On a card: a row one shade off it (Caelestia's `surfaceContainerHigh`: its
    /// settings window's rows, the day's hours; `mp_ui::press`).
    pub raised: Color,
    /// On a card: under the pointer.
    pub hover: Color,
    /// On a card: the live one among squares already in `wash`.
    pub pin_live: Color,
    /// On the frame: the picked one's block.
    pub side_wash: Color,
    /// On the frame: under the pointer.
    pub side_hover: Color,
    /// On the frame: a box or a resting square.
    pub side_tile: Color,
    /// On the frame: the live one among `side_tile` squares.
    pub side_pin_live: Color,
    /// Green, Search's only colour but one.
    pub safe: Color,
    /// Errors and warnings (Caelestia's `error`; Search's amber `unsafe` before).
    pub warn: Color,
    /// A mark of where you are: a slider's or progress bar's fill, a ring, the current
    /// workspace, today, a switch that is on (Caelestia's highlight, `primary`; his
    /// pick 2026-11-21); a main button's face (Rename, Create, Replace, the music
    /// wall's play, a connected Bluetooth device's button).
    pub accent: Color,
    /// Words and pictures on `accent` (Caelestia's `onPrimary`).
    pub on_accent: Color,
    /// Caelestia's one shadow under the frame, the top bar and its menus: black at
    /// this strength, blurred as Qt's `blurMax` (`shadow`, `shadow-blur`, before the
    /// first section; the frame's own in mp-wallpaper reads the same two). 0 = none.
    pub shadow: f32,
    pub shadow_blur: f32,
}

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config_dir() -> PathBuf {
    crate::desktop::xdg("XDG_CONFIG_HOME", ".config")
}

pub fn load() -> Colours {
    let path = config_dir().join("mp-theme/colours.toml");
    let file = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("{}: {e} (run mp-theme)", path.display());
        String::new()
    });
    let mode = value(&file, None, "mode").unwrap_or("dark");
    let get = |name| value(&file, Some(mode), name).and_then(hex).unwrap_or(Color::from_rgb8(0x80, 0x80, 0x80));
    let number = |name| value(&file, None, name).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    Colours {
        ground: get("ground"),
        frame: get("frame"),
        ink: get("ink"),
        muted: get("muted"),
        faint: get("faint"),
        hairline: get("hairline"),
        wash: get("wash"),
        raised: get("raised"),
        hover: get("hover"),
        pin_live: get("pin-live"),
        side_wash: get("side-wash"),
        side_hover: get("side-hover"),
        side_tile: get("side-tile"),
        side_pin_live: get("side-pin-live"),
        safe: get("safe"),
        warn: get("warn"),
        accent: get("accent"),
        on_accent: get("on-accent"),
        shadow: number("shadow"),
        shadow_blur: number("shadow-blur"),
    }
}

/// `name = "value"` in `section` (None = before the first section).
fn value<'a>(file: &'a str, section: Option<&str>, name: &str) -> Option<&'a str> {
    let mut current = None;
    for line in file.lines() {
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(s);
        } else if current == section
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == name
        {
            return Some(v.trim().trim_matches('"'));
        }
    }
    None
}

fn hex(s: &str) -> Option<Color> {
    let v = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    Some(Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn usr2() -> libc::sigset_t {
    // SAFETY: the set is emptied before it is filled and read.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGUSR2);
        set
    }
}

/// Keeps SIGUSR2 (which would end the program) off every thread started after
/// this, so `changes` takes it and mp-theme knows this program listens: first
/// thing in `main`, before any thread starts.
pub fn hold() {
    // SAFETY: changes this thread's signal mask only; new threads inherit it.
    unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &usr2(), std::ptr::null_mut()) };
}

/// One message each time mp-theme has written new colours: read them with `load`.
/// A thread waits in `sigwait`, so nothing runs in between.
pub fn changes() -> Subscription<()> {
    Subscription::run(|| {
        let (mut tx, rx) = mpsc::channel(1);
        std::thread::spawn(move || {
            let set = usr2();
            let mut signal = 0;
            // SAFETY: sigwait reads the set and writes the signal's number.
            while unsafe { libc::sigwait(&set, &mut signal) } == 0 && !tx.is_closed() {
                let _ = tx.try_send(());
            }
        });
        rx
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_reads_its_own_section_only() {
        let file = "mode = \"dark\"\n[dark]\nink = \"#ffffff\"\n[light]\nink = \"#000000\"\n";
        assert_eq!(value(file, None, "mode"), Some("dark"));
        assert_eq!(value(file, Some("light"), "ink"), Some("#000000"));
        assert_eq!(value(file, Some("dark"), "mode"), None);
        assert_eq!(value(file, Some("dim"), "ink"), None);
    }

    #[test]
    fn hex_reads_six_digits() {
        assert_eq!(hex("#ff8000"), Some(Color::from_rgb8(255, 128, 0)));
        assert_eq!(hex("ff8000"), None);
        assert_eq!(hex("#nothex"), None);
    }
}
