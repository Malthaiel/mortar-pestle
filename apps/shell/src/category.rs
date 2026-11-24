//! A window's picture by what its program is, as Caelestia picks it
//! (`Icons.getAppCategoryIcon`, `utils/Icons.qml` @0e6da61): its rule first (the one
//! Caelestia ships: Steam and its games are a game controller), else the first of
//! `CATEGORIES`, in Caelestia's order, that its desktop entry's `Categories` holds; else
//! none, and `WINDOW` shows (Caelestia's `terminal`). Boxicons in place of Caelestia's
//! Material Symbols (his call 2026-10-30), each the nearest to Caelestia's picture
//! (named after it in `CATEGORIES`). Back from the strip of 2026-11-04 (`87a3efe8` in the archive)
//! for Caelestia's workspaces on the top bar (his ask 2026-11-21).

use mp_ui::pic;

/// Caelestia's `categoryIcons`, in its order, with its picture's stand-in (a `PICTURES`
/// name).
const CATEGORIES: [(&str, &str); 37] = [
    ("WebBrowser", "globe"),          // web
    ("Printing", "printer"),          // print
    ("Security", "shield"),           // security
    ("Network", "message"),           // chat
    ("Archiving", "archive"),         // archive
    ("Compression", "archive"),       // archive
    ("Development", "code"),          // code
    ("IDE", "code"),                  // code
    ("TextEditor", "edit"),           // edit_note
    ("Audio", "music"),               // music_note
    ("Music", "music"),               // music_note
    ("Player", "music"),              // music_note
    ("Recorder", "microphone"),       // mic
    ("Game", "joystick"),             // sports_esports
    ("FileTools", "folder"),          // files
    ("FileManager", "folder"),        // files
    ("Filesystem", "folder"),         // files
    ("FileTransfer", "folder"),       // files
    ("Settings", "cog"),              // settings
    ("DesktopSettings", "cog"),       // settings
    ("HardwareSettings", "cog"),      // settings
    ("TerminalEmulator", "terminal"), // terminal
    ("ConsoleOnly", "terminal"),      // terminal
    ("Utility", "spanner"),           // build
    ("Monitor", "pulse"),             // monitor_heart
    ("Midi", "equalizer"),            // graphic_eq
    ("Mixer", "equalizer"),           // graphic_eq
    ("AudioVideoEditing", "film"),    // video_settings
    ("AudioVideo", "movie-play"),     // music_video
    ("Video", "video"),               // videocam
    ("Building", "hard-hat"),         // construction
    ("Graphics", "images"),           // photo_library
    ("2DGraphics", "images"),         // photo_library
    ("RasterGraphics", "images"),     // photo_library
    ("TV", "tv"),                     // tv
    ("System", "server"),             // host
    ("Office", "clipboard"),          // content_paste
];

/// Each picture's name and its file in the icon set picked (`pic!`), read when drawn.
pub fn pictures() -> [(&'static str, &'static [u8]); 24] {
    [
        ("globe", pic!("bx-globe")),
        ("printer", pic!("bx-printer")),
        ("shield", pic!("bx-shield")),
        ("message", pic!("bx-message")),
        ("archive", pic!("bx-archive")),
        ("code", pic!("bx-code")),
        ("edit", pic!("bx-edit")),
        ("music", pic!("bx-music")),
        ("microphone", pic!("bx-microphone")),
        ("joystick", pic!("bx-joystick")),
        ("folder", pic!("bx-folder")),
        ("cog", pic!("bx-cog")),
        ("terminal", pic!("bx-terminal")),
        ("spanner", pic!("bx-spanner")),
        ("pulse", pic!("bx-pulse")),
        ("equalizer", pic!("bx-equalizer")),
        ("film", pic!("bx-film")),
        ("movie-play", pic!("bx-movie-play")),
        ("video", pic!("bx-video")),
        ("hard-hat", pic!("bx-hard-hat")),
        ("images", pic!("bx-images")),
        ("tv", pic!("bx-tv")),
        ("server", pic!("bx-server")),
        ("clipboard", pic!("bx-clipboard")),
    ]
}

/// A window with no picture of its own (Caelestia's fallback, `terminal`).
pub const WINDOW: &str = "terminal";

/// A program's picture name, from its niri `app_id` and its entry's `Categories`
/// (`System;TerminalEmulator;`); `WINDOW` when none fits.
pub fn pick(app_id: &str, categories: &str) -> &'static str {
    // Caelestia's `windowIcons`, `steam(_app_(default|[0-9]+))?`, tested as `RegExp.test`
    // does: anywhere in the name.
    if app_id.contains("steam") {
        return "joystick";
    }
    let held: Vec<&str> = categories.split(';').collect();
    CATEGORIES.iter().find(|(key, _)| held.contains(key)).map_or(WINDOW, |&(_, name)| name)
}

/// Where a picture name sits in `pictures()`.
pub fn index(name: &str) -> usize {
    pictures().iter().position(|(n, _)| *n == name).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks() {
        assert_eq!(pick("foot", "System;TerminalEmulator;"), "terminal");
        assert_eq!(pick("steam", "Network;FileTransfer;Game;"), "joystick");
        assert_eq!(pick("steam_app_1091500", ""), "joystick");
        assert_eq!(pick("firefox", "Network;WebBrowser;"), "globe");
        assert_eq!(pick("odd", ""), WINDOW);
        let names = pictures().map(|(n, _)| n);
        assert!(CATEGORIES.iter().all(|(_, name)| names.contains(name)));
    }
}
