//! Typing the words into whatever has the keys (Voice Notes step 2): a Wayland virtual
//! keyboard (`zwp_virtual_keyboard_v1`) with a key map of its own made from the words'
//! letters, one key a character, each pressed and let go, so any character types into any
//! app, whatever key map his own keyboard has.
//!
//! niri handles a virtual keyboard as a real one, its shortcuts included
//! (`~/Code/niri/src/handlers/virtual_keyboard.rs`), and swaps our key map in before our keys.
//! The swap lays the keys still held on our map (smithay `update_xkb_state` rebuilds the
//! state from the pressed keys), so a Super still down after the let go is Super only if our
//! map has a Super on its key number: ours holds only plain characters, so our letters type
//! with no modifier on and fire no shortcut, and niri tracks our keys apart from the real
//! ones (`~/Code/niri/src/input/mod.rs`, "Keys from a virtual keyboard are tracked
//! separately"), so a real key held on one of our numbers is no trouble. When we go, niri
//! puts his own map back.

use std::fmt::Write as _;
use std::io::Write as _;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Manager;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard;

/// The key numbers we type on (Linux's; the key map's are 8 more): the main block's number
/// row, letters, punctuation and space, which every app knows by name. Chromium (Discord)
/// drops a key whose number it has no name for: from 128 up it typed `abdefghijkmopqwy` of
/// the alphabet, losing 130, 139, 141, 145-149, 151, 153 and 154 (photographed 2026-11-26).
/// No modifier, lock, F or keypad key: an app may act on those by number.
const KEYS: [u32; 48] = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, // 1 to =
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, // Q to ]
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, // A to `
    43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, // \ to /
    57, // space
];
/// `wl_keyboard.keymap_format.xkb_v1`.
const XKB_V1: u32 = 1;

struct Typist;

impl Dispatch<WlRegistry, GlobalListContents> for Typist {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(Typist: Manager);
delegate_noop!(Typist: ignore WlSeat);
delegate_noop!(Typist: ignore Keyboard);

/// Types `text` into the window that has the keys.
pub fn type_text(text: &str) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("the desktop: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<Typist>(&conn).map_err(|e| format!("the desktop: {e}"))?;
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("the desktop's keyboard: {e}"))?;
    let manager: Manager = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("niri's typing tool: {e}"))?;
    let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
    let ms = now_ms();
    for (map, keys) in maps(text) {
        let fd = memfd(&map)?;
        // The size takes the map's closing NUL, as wl_keyboard's own maps do.
        keyboard.keymap(XKB_V1, fd.as_fd(), map.len() as u32 + 1);
        for key in keys {
            keyboard.key(ms, key, 1);
            keyboard.key(ms, key, 0);
        }
    }
    keyboard.destroy();
    // niri works through everything sent, in order, before it answers.
    queue.roundtrip(&mut Typist).map_err(|e| format!("typing: {e}"))?;
    Ok(())
}

/// The words as key maps, each with the keys to type on it: a key a character (a space for
/// any gap, control characters left out). More characters than key numbers start a new map.
fn maps(text: &str) -> Vec<(String, Vec<u32>)> {
    let mut out = Vec::new();
    let mut chars: Vec<char> = Vec::new();
    let mut keys = Vec::new();
    for c in text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control()) {
        let at = match chars.iter().position(|&h| h == c) {
            Some(at) => at,
            None => {
                if chars.len() == KEYS.len() {
                    out.push((keymap(&chars), std::mem::take(&mut keys)));
                    chars.clear();
                }
                chars.push(c);
                chars.len() - 1
            }
        };
        keys.push(KEYS[at]);
    }
    if !keys.is_empty() {
        out.push((keymap(&chars), keys));
    }
    out
}

/// A key map with `chars[i]` on key number `KEYS[i]`, each written `U<hex>` (xkb reads one
/// under U+0100 as its old keysym, so `U0061` is plain `a`).
fn keymap(chars: &[char]) -> String {
    let (mut codes, mut syms) = (String::new(), String::new());
    for (c, key) in chars.iter().zip(KEYS) {
        let code = key + 8;
        let _ = writeln!(codes, "<K{code}> = {code};");
        let _ = writeln!(syms, "key <K{code}> {{ [ U{:04X} ] }};", *c as u32);
    }
    format!(
        "xkb_keymap {{\nxkb_keycodes \"mp-voice\" {{\nminimum = 8;\nmaximum = 255;\n{codes}}};\nxkb_types \"mp-voice\" {{ include \"complete\" }};\nxkb_compatibility \"mp-voice\" {{ include \"complete\" }};\nxkb_symbols \"mp-voice\" {{\n{syms}}};\n}};\n"
    )
}

/// `map` and its closing NUL in a file in RAM, for niri to read.
fn memfd(map: &str) -> Result<OwnedFd, String> {
    // SAFETY: a NUL-ended name; the fd is checked before use.
    let fd = unsafe { libc::memfd_create(c"mp-voice-keymap".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(format!("a key map: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: a new fd of ours, owned from here.
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    file.write_all(map.as_bytes()).and_then(|()| file.write_all(&[0])).map_err(|e| format!("a key map: {e}"))?;
    Ok(file.into())
}

/// Now on the monotonic clock in ms: the keys' time, as a real keyboard's.
fn now_ms() -> u32 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a valid timespec to fill.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    (t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use xkbcommon::xkb;

    /// What each key types on its map, as xkb (niri's and every app's) reads the map.
    fn typed(map: &str, keys: &[u32]) -> String {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_string(&ctx, map.to_string(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS).expect("the map compiles");
        let state = xkb::State::new(&keymap);
        keys.iter().map(|&k| char::from_u32(state.key_get_utf32(xkb::Keycode::new(k + 8))).unwrap()).collect()
    }

    #[test]
    fn any_character_types_as_itself() {
        let words = "Hi, it's 3:45 — café “quoted” naïve ünïcode! 你好";
        let maps = maps(words);
        assert_eq!(maps.len(), 1);
        assert_eq!(typed(&maps[0].0, &maps[0].1), words);
        // Every key on a main-block number (Chromium drops one it can't name).
        assert!(maps[0].1.iter().all(|k| KEYS.contains(k)));
        // No modifier key on the map: a held Super finds nothing to be.
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_string(&ctx, maps[0].0.clone(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS).unwrap();
        let mut state = xkb::State::new(&keymap);
        for &k in &maps[0].1 {
            state.update_key(xkb::Keycode::new(k + 8), xkb::KeyDirection::Down);
        }
        assert_eq!(state.serialize_mods(xkb::STATE_MODS_EFFECTIVE), 0);
    }

    #[test]
    fn gaps_become_spaces_and_control_characters_go() {
        let maps = maps("one\ttwo\nthree\u{7}");
        assert_eq!(typed(&maps[0].0, &maps[0].1), "one two three");
    }

    #[test]
    fn more_characters_than_keys_take_a_second_map() {
        let words: String = (0..60).filter_map(|i| char::from_u32(0x4E00 + i)).collect();
        let maps = maps(&words);
        assert_eq!(maps.len(), 2);
        let back: String = maps.iter().map(|(m, k)| typed(m, k)).collect();
        assert_eq!(back, words);
    }

    #[test]
    fn nothing_to_type_makes_no_map() {
        assert!(maps("").is_empty());
    }
}
