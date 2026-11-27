//! The desktop's parts a switch in Settings turns off (Calendar Panel step 6; voice typing,
//! Voice Notes step 3; the music player next, Music Window step 3). Each is on unless its
//! `<name>-off` file sits in `~/.config/mp-ui/` (on by default: his zero-setup rule).
//! Settings' Panels page writes it, then taps (`mp-theme tap`); mp-shell reads it at start
//! and on each tap (`colours::changes`). A shortcut under `// Part: <name>` in
//! `keys/desktop.kdl` is left out of niri's file while its part is off (`keys::niri_file`).

use std::io;
use std::path::PathBuf;

/// The left panel: its edge strips, Super+C, the clock menu's days and the reminders.
pub const CALENDAR: &str = "calendar";
/// Voice typing (Settings' Voice page): off, Super+V leaves niri's file and `mp-voice` ends
/// at once (it reads `voice-off` itself: it has no window kit, so no mp-ui).
pub const VOICE: &str = "voice";
/// The right panel (Right Panel Split step 3): off, its band opens nothing and one showing
/// shuts.
pub const RIGHT: &str = "right-panel";

fn file(part: &str) -> PathBuf {
    crate::colours::config_dir().join(format!("mp-ui/{part}-off"))
}

pub fn on(part: &str) -> bool {
    !file(part).exists()
}

pub fn set(part: &str, on: bool) -> io::Result<()> {
    let file = file(part);
    if on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        };
    }
    mp_save::save(file, "")
}
