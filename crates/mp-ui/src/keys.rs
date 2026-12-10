//! The desktop's shortcuts (Keybinds plan step 2): one owner each, nothing restated.
//! The list as it comes is `keys/desktop.kdl`, built in; his changes are
//! `<config>/mp-ui/keys`, one line a changed row (`Terminal: foot = Mod+Shift+T`, or
//! `= none`), as `mp-ui/icons` holds the picture pick; niri's own file
//! `<config>/mp-ui/binds.kdl` is the list with his changes laid over it, written by
//! Settings, which niri's config includes (it watches it, so a change works at once).
//! A row under `// Part: <name>` belongs to that desktop part (`mp_ui::parts`): while the
//! part is off, niri's file leaves it out, so its keys reach the window under them.

use std::path::PathBuf;

use iced::keyboard::{self, key::Named};

/// The list as it comes (`// Group:` headings, one shortcut a line).
pub const DESKTOP: &str = include_str!("../keys/desktop.kdl");

/// Held modifiers, niri's four (`Mod` is Super outside a nested niri).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub sup: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    /// What iced reports held.
    pub fn held(m: keyboard::Modifiers) -> Self {
        Self { sup: m.logo(), ctrl: m.control(), alt: m.alt(), shift: m.shift() }
    }

    /// Their key boxes' words, in this list's order.
    pub fn caps(&self) -> Vec<String> {
        [(self.sup, "Super"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")].iter().filter(|p| p.0).map(|p| p.1.to_string()).collect()
    }

    pub fn any(&self) -> bool {
        self.sup || self.ctrl || self.alt || self.shift
    }
}

/// One shortcut: the modifiers held and the key (or wheel turn) pressed, in niri's names
/// (`T`, `Slash`, `Page_Down`, `XF86AudioMute`, `WheelScrollDown`); no key = a lone
/// modifier pressed and let go by itself, the one in `alone`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub mods: Mods,
    pub key: Key,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Named(String),
    /// A lone modifier: `Mod`, `Ctrl`, `Alt` or `Shift`.
    Alone(&'static str),
}

impl Combo {
    /// niri's way of writing it (`Mod+Ctrl+Backslash`), any order, any case.
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts: Vec<&str> = s.trim().split('+').map(str::trim).collect();
        let last = parts.pop().filter(|k| !k.is_empty())?;
        let mut mods = Mods::default();
        for part in parts {
            *modifier(&mut mods, part)? = true;
        }
        let key = match alone(last) {
            Some(name) => Key::Alone(name),
            None => Key::Named(last.to_string()),
        };
        Some(Self { mods, key })
    }

    /// The same, written the one way this list writes it: Mod, Ctrl, Alt, Shift, key.
    pub fn niri(&self) -> String {
        let m = self.mods;
        let mut parts: Vec<&str> = [(m.sup, "Mod"), (m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift")].iter().filter(|p| p.0).map(|p| p.1).collect();
        parts.push(match &self.key {
            Key::Named(k) => k,
            Key::Alone(k) => k,
        });
        parts.join("+")
    }

    /// The words on its key boxes, one a box: Super, Ctrl, Alt, Shift, then the key.
    pub fn caps(&self) -> Vec<String> {
        let mut caps = self.mods.caps();
        caps.push(match &self.key {
            Key::Alone("Mod") => "Super".into(),
            Key::Alone(k) => k.to_string(),
            Key::Named(k) => shown(k),
        });
        caps
    }

    /// A lone modifier fires on its release (niri's `release { }`).
    pub fn on_release(&self) -> bool {
        matches!(self.key, Key::Alone(_))
    }

    /// The same shortcut, whatever case or order it was written in.
    fn same(&self, other: &Self) -> bool {
        self.mods == other.mods
            && match (&self.key, &other.key) {
                (Key::Named(a), Key::Named(b)) => a.eq_ignore_ascii_case(b),
                (a, b) => a == b,
            }
    }
}

/// A key pressed, as niri names it (`T`, `Slash`, `Page_Down`, `XF86AudioMute`), with the
/// modifiers held: none for a key niri's list can't hold or this one doesn't name. The
/// key's place on a US board (`to_latin`), so Shift+1 is `Shift+1`, as niri reads it.
pub fn pressed(key: &keyboard::Key, physical: keyboard::key::Physical, held: keyboard::Modifiers) -> Option<Combo> {
    let name = match key {
        keyboard::Key::Named(named) => match named {
            Named::ArrowLeft => "Left",
            Named::ArrowRight => "Right",
            Named::ArrowUp => "Up",
            Named::ArrowDown => "Down",
            Named::PageUp => "Page_Up",
            Named::PageDown => "Page_Down",
            Named::Home => "Home",
            Named::End => "End",
            Named::Insert => "Insert",
            Named::Delete => "Delete",
            Named::Enter => "Return",
            Named::Tab => "Tab",
            Named::Space => "space",
            Named::Escape => "Escape",
            Named::Backspace => "BackSpace",
            Named::PrintScreen => "Print",
            Named::Pause => "Pause",
            Named::AudioVolumeUp => "XF86AudioRaiseVolume",
            Named::AudioVolumeDown => "XF86AudioLowerVolume",
            Named::AudioVolumeMute => "XF86AudioMute",
            Named::MicrophoneVolumeMute => "XF86AudioMicMute",
            Named::MediaPlayPause | Named::MediaPlay => "XF86AudioPlay",
            Named::MediaPause => "XF86AudioPause",
            Named::MediaTrackNext => "XF86AudioNext",
            Named::MediaTrackPrevious => "XF86AudioPrev",
            Named::F1 => "F1",
            Named::F2 => "F2",
            Named::F3 => "F3",
            Named::F4 => "F4",
            Named::F5 => "F5",
            Named::F6 => "F6",
            Named::F7 => "F7",
            Named::F8 => "F8",
            Named::F9 => "F9",
            Named::F10 => "F10",
            Named::F11 => "F11",
            Named::F12 => "F12",
            _ => return None,
        }
        .to_string(),
        keyboard::Key::Character(_) => {
            let ch = key.to_latin(physical)?;
            match ch {
                'a'..='z' => ch.to_ascii_uppercase().to_string(),
                'A'..='Z' | '0'..='9' => ch.to_string(),
                _ => match ch {
                    '-' => "Minus",
                    '=' => "Equal",
                    '[' => "BracketLeft",
                    ']' => "BracketRight",
                    '\\' => "Backslash",
                    ';' => "Semicolon",
                    '\'' => "Apostrophe",
                    ',' => "Comma",
                    '.' => "Period",
                    '/' => "Slash",
                    '`' => "Grave",
                    ' ' => "space",
                    _ => return None,
                }
                .to_string(),
            }
        }
        keyboard::Key::Unidentified => return None,
    };
    Some(Combo { mods: Mods::held(held), key: Key::Named(name) })
}

/// A modifier key itself, as this list writes it alone (`Mod`, `Ctrl`, `Alt`, `Shift`).
pub fn modifier_key(key: &keyboard::Key) -> Option<&'static str> {
    match key {
        keyboard::Key::Named(Named::Super | Named::Meta) => Some("Mod"),
        keyboard::Key::Named(Named::Control) => Some("Ctrl"),
        keyboard::Key::Named(Named::Alt) => Some("Alt"),
        keyboard::Key::Named(Named::Shift) => Some("Shift"),
        _ => None,
    }
}

/// The modifier a word names (`niri-config` `Key::from_str`'s words), as a field to set.
fn modifier<'m>(mods: &'m mut Mods, word: &str) -> Option<&'m mut bool> {
    let w = word.to_ascii_lowercase();
    Some(match w.as_str() {
        "mod" | "super" | "win" => &mut mods.sup,
        "ctrl" | "control" => &mut mods.ctrl,
        "alt" => &mut mods.alt,
        "shift" => &mut mods.shift,
        _ => return None,
    })
}

/// A key that is itself a modifier, as this list writes it.
fn alone(key: &str) -> Option<&'static str> {
    Some(match key.to_ascii_lowercase().as_str() {
        "mod" | "super" | "win" => "Mod",
        "ctrl" | "control" => "Ctrl",
        "alt" => "Alt",
        "shift" => "Shift",
        _ => return None,
    })
}

/// A key's name on its box: niri's keysym names in plain words (the font has no arrows).
fn shown(key: &str) -> String {
    let words = match key.to_ascii_lowercase().as_str() {
        "minus" => "-",
        "equal" => "=",
        "slash" => "/",
        "backslash" => "\\",
        "bracketleft" => "[",
        "bracketright" => "]",
        "comma" => ",",
        "period" => ".",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "space" => "Space",
        "return" => "Enter",
        "escape" => "Esc",
        "print" => "Print Screen",
        "page_up" => "Page Up",
        "page_down" => "Page Down",
        "wheelscrollup" => "Wheel Up",
        "wheelscrolldown" => "Wheel Down",
        "wheelscrollleft" => "Wheel Left",
        "wheelscrollright" => "Wheel Right",
        "xf86audioraisevolume" => "Volume Up",
        "xf86audiolowervolume" => "Volume Down",
        "xf86audiomute" => "Mute",
        "xf86audiomicmute" => "Mic Mute",
        "xf86audioplay" => "Play",
        "xf86audiopause" => "Pause",
        "xf86audionext" => "Next",
        "xf86audioprev" => "Previous",
        _ => return key.trim_start_matches("XF86").replace('_', " "),
    };
    words.to_string()
}

/// One row: a shortcut's name (its `hotkey-overlay-title`), its group, the keys it came
/// with and the keys it has now (none = no key), and the rest of its line for niri.
#[derive(Debug, Clone, PartialEq)]
pub struct Bind {
    pub group: String,
    pub name: String,
    pub default: Option<Combo>,
    pub keys: Option<Combo>,
    /// The desktop part it belongs to (`// Part:` over it), left out of niri's file while
    /// that part is off.
    pub part: Option<String>,
    /// The line after the keys: options, title, `{ action; }`.
    rest: String,
}

impl Bind {
    pub fn changed(&self) -> bool {
        match (&self.keys, &self.default) {
            (Some(a), Some(b)) => !a.same(b),
            (a, b) => a.is_some() != b.is_some(),
        }
    }

    /// Its line in niri's file, or none when it has no key. A lone modifier's action
    /// goes inside `release { };` (KDL ends a node with children on one line by `;`),
    /// unless the row has its own `press { }` and `release { }` (Voice typing).
    fn line(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        let whole = || Some(format!("    {} {}", keys.niri(), self.rest));
        if !keys.on_release() {
            return whole();
        }
        let open = brace(&self.rest)?;
        let (head, action) = self.rest.split_at(open);
        if action[1..].trim_start().starts_with("press {") {
            return whole();
        }
        Some(format!("    {} {head}{{ release {action}; }}", keys.niri()))
    }
}

/// Where the action's `{` sits: the first one outside quotes.
fn brace(rest: &str) -> Option<usize> {
    let mut quoted = false;
    let mut escaped = false;
    for (i, ch) in rest.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => return Some(i),
            _ => {}
        }
    }
    None
}

/// The `hotkey-overlay-title="..."` value on a line.
fn title(rest: &str) -> Option<String> {
    let start = rest.find("hotkey-overlay-title=\"")? + "hotkey-overlay-title=\"".len();
    let end = rest[start..].find('"')?;
    Some(rest[start..start + end].to_string())
}

/// The list as it comes, parsed: every line that isn't blank or a comment is a row.
pub fn defaults(list: &str) -> Vec<Bind> {
    let mut group = String::new();
    let mut part = None;
    let mut binds = Vec::new();
    for line in list.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("// Group:") {
            group = name.trim().to_string();
            continue;
        }
        if let Some(name) = line.strip_prefix("// Part:") {
            part = Some(name.trim().to_string());
            continue;
        }
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let (keys, rest) = line.split_once(' ').unwrap_or((line, ""));
        let combo = Combo::parse(keys);
        let name = title(rest).unwrap_or_else(|| keys.to_string());
        binds.push(Bind { group: group.clone(), name, default: combo.clone(), keys: combo, part: part.take(), rest: rest.trim().to_string() });
    }
    binds
}

/// His changes file.
fn changes_file() -> PathBuf {
    crate::colours::config_dir().join("mp-ui/keys")
}

/// mp-canvas's file, included by `~/.config/mp-canvas/config.kdl`.
pub fn binds_file() -> PathBuf {
    crate::colours::config_dir().join("mp-ui/binds.kdl")
}

/// His changes laid over the rows: `name = keys` or `name = none`; a name no row has,
/// or keys niri wouldn't read, is skipped.
pub fn apply(binds: &mut [Bind], changes: &str) {
    for line in changes.lines() {
        let Some((name, keys)) = line.split_once(" = ") else { continue };
        let Some(bind) = binds.iter_mut().find(|b| b.name == name.trim()) else { continue };
        let keys = keys.trim();
        if keys.eq_ignore_ascii_case("none") {
            bind.keys = None;
        } else if let Some(combo) = Combo::parse(keys) {
            bind.keys = Some(combo);
        }
    }
}

/// The desktop's rows as they are now: the list as it comes with his changes.
pub fn desktop() -> Vec<Bind> {
    let mut binds = defaults(DESKTOP);
    apply(&mut binds, &std::fs::read_to_string(changes_file()).unwrap_or_default());
    binds
}

/// His changes file's text: one line a changed row.
pub fn changes(binds: &[Bind]) -> String {
    binds.iter().filter(|b| b.changed()).map(|b| format!("{} = {}\n", b.name, b.keys.as_ref().map_or("none".into(), Combo::niri))).collect()
}

/// niri's file's text, leaving out a row whose part `on` says is off (`parts::on`).
pub fn niri_file(binds: &[Bind], on: impl Fn(&str) -> bool) -> String {
    let mut out = String::from("// Written by Settings (mp-settings) from its Keybinds tab: change them there.\nbinds {\n");
    for line in binds.iter().filter(|b| b.part.as_deref().is_none_or(&on)).filter_map(Bind::line) {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

/// Saves his changes and writes niri's file from them (niri picks it up at once).
pub fn save(binds: &[Bind]) -> std::io::Result<()> {
    // Whole or not at all: a crash mid-save would empty his changes, and the next start
    // would write niri's binds from the defaults (Ponytail Audit finding 3).
    mp_save::save(changes_file(), changes(binds))?;
    write_niri(binds)
}

/// Writes niri's file (`mp-settings --write-binds` at install, and on every start).
pub fn write_niri(binds: &[Bind]) -> std::io::Result<()> {
    let file = binds_file();
    let text = niri_file(binds, crate::parts::on);
    // Unchanged: not rewritten, so niri doesn't reload for nothing.
    if std::fs::read_to_string(&file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    // Whole or not at all: niri never reads half a file.
    mp_save::save(file, text)
}

/// The row other than `except` already holding these keys.
pub fn clash(binds: &[Bind], combo: &Combo, except: usize) -> Option<usize> {
    binds.iter().enumerate().find(|(i, b)| *i != except && b.keys.as_ref().is_some_and(|k| k.same(combo))).map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_named_row() {
        let binds = defaults(DESKTOP);
        // dots' 96 binds before the move, less niri's escape hatch kept there, plus the
        // left panel's Super+C (Calendar Panel step 2), Notes' Super+N (M&P Notes step 1),
        // Voice typing's Super+V (Voice Notes step 2) and the left panel's Super+A,
        // Super+Alt+C and Super+Shift+A (Left Panel Full Size step 1), and the instant
        // replay's Super+Alt+R (2026-11-26, its pop-up gone); less the 42 workspace rows and
        // 9 column rows mp-canvas has no use for (M&P Canvas step 3, 2026-12-09).
        assert_eq!(binds.len(), 51);
        assert!(binds.iter().all(|b| b.default.is_some() && !b.group.is_empty()));
        let mut names: Vec<&str> = binds.iter().map(|b| b.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), binds.len(), "names are the changes file's keys: no two alike");
        for (i, b) in binds.iter().enumerate() {
            assert_eq!(clash(&binds, b.keys.as_ref().unwrap(), i), None, "{} shares its keys", b.name);
        }
    }

    #[test]
    fn keys_read_and_write() {
        let c = Combo::parse("Ctrl+Mod+Backslash").unwrap();
        assert_eq!(c.niri(), "Mod+Ctrl+Backslash");
        assert_eq!(c.caps(), ["Super", "Ctrl", "\\"]);
        assert!(c.same(&Combo::parse("mod+ctrl+backslash").unwrap()));
        let start = Combo::parse("Mod").unwrap();
        assert!(start.on_release());
        assert_eq!(start.caps(), ["Super"]);
        assert_eq!(Combo::parse("Mod+XF86AudioRaiseVolume").unwrap().caps(), ["Super", "Volume Up"]);
        assert_eq!(Combo::parse("Hyper+T"), None);
    }

    #[test]
    fn changes_lay_over_and_come_back() {
        let mut binds = defaults(DESKTOP);
        apply(&mut binds, "Terminal: foot = Mod+Shift+T\nClose window = none\nNo such row = Mod+K\n");
        assert_eq!(binds.iter().filter(|b| b.changed()).count(), 2);
        let text = changes(&binds);
        assert_eq!(text, "Terminal: foot = Mod+Shift+T\nClose window = none\n");
        let mut again = defaults(DESKTOP);
        apply(&mut again, &text);
        assert_eq!(again, binds);
        let niri = niri_file(&binds, |_| true);
        assert!(niri.contains("    Mod+Shift+T hotkey-overlay-title=\"Terminal: foot\" { spawn \"foot\"; }\n"));
        assert!(!niri.contains("close-window"));
    }

    #[test]
    fn a_lone_modifier_fires_on_release() {
        let niri = niri_file(&defaults(DESKTOP), |_| true);
        assert!(niri.contains("    Mod hotkey-overlay-title=\"Start menu\" { release { spawn \"pkill\" \"-USR1\" \"-x\" \"mp-shell\"; }; }\n"));
        let mut binds = defaults(DESKTOP);
        apply(&mut binds, "Start menu = Mod+D\nBird's-eye view = Alt\n");
        let niri = niri_file(&binds, |_| true);
        assert!(niri.contains("    Mod+D hotkey-overlay-title=\"Start menu\" { spawn"));
        assert!(niri.contains("    Alt repeat=false hotkey-overlay-title=\"Bird's-eye view\" { release { toggle-overview; }; }\n"));
    }

    #[test]
    fn a_press_and_release_row_keeps_its_own_two() {
        let voice = "{ press { spawn \"mp-voice\"; }; release { spawn \"pkill\" \"-USR1\" \"-x\" \"mp-voice\"; }; }";
        let niri = niri_file(&defaults(DESKTOP), |_| true);
        assert!(niri.contains(&format!("    Mod+V repeat=false hotkey-overlay-title=\"Voice typing\" {voice}\n")));
        // Moved onto a lone modifier, it is not wrapped in a second `release`.
        let mut binds = defaults(DESKTOP);
        apply(&mut binds, "Voice typing = Alt\nOverview = none\n");
        assert!(niri_file(&binds, |_| true).contains(&format!("    Alt repeat=false hotkey-overlay-title=\"Voice typing\" {voice}\n")));
    }

    #[test]
    fn a_part_switched_off_leaves_its_rows_out() {
        let binds = defaults(DESKTOP);
        assert_eq!(binds.iter().filter(|b| b.part.as_deref() == Some(crate::parts::VOICE)).count(), 1);
        let niri = niri_file(&binds, |part| part != crate::parts::VOICE);
        assert!(!niri.contains("mp-voice"));
        // Only the row under the mark: the one after it keeps its line.
        assert!(niri.contains("hotkey-overlay-title=\"Lock the screen\""));
    }
}
