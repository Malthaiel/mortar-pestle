//! mp-theme: the one colour list (Linux Native Apps plan, Phase 3 step 4). Since
//! 2026-11-20 the Search browser's greys (his ask, Search Look): its light and dark
//! pairs exactly, `Palette.NS` in `driceroland/Search` `Sources/Search/Design.swift`
//! (each a white value; hex = round(value x 255)). Written to ~/.config/mp-theme/ as
//! colours.toml (apps) and foot.ini (included by foot's config). Open foot
//! windows are recoloured with escape codes, and every M&P program that listens is told
//! to read colours.toml again (SIGUSR2).
//!
//!   mp-theme [dark|light|toggle]
//!
//! No mode keeps the current one.
use std::{collections::HashMap, env, fmt::Write as _, fs, path::Path, process::exit};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb(u8, u8, u8);

impl Rgb {
    const fn hex(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    fn as_hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// `NSColor(white:)`: one white value for all three, round(value x 255).
    const fn white(v: u8) -> Self {
        Self(v, v, v)
    }

    /// WCAG relative luminance.
    fn luminance(self) -> f64 {
        let lin = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(self.0) + 0.7152 * lin(self.1) + 0.0722 * lin(self.2)
    }

    /// `t` of the way from this colour to `to`.
    fn mix(self, to: Self, t: f64) -> Self {
        let m = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
        Self(m(self.0, to.0), m(self.1, to.1), m(self.2, to.2))
    }
}

/// WCAG contrast ratio.
fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Search's colours, every program reads them (`mp_ui::colours`, which says what each
/// is for). Search's names; `warn` is its `unsafe` (a word Rust keeps for itself).
#[derive(Clone, Copy)]
struct Colours {
    ground: Rgb,
    frame: Rgb,
    ink: Rgb,
    muted: Rgb,
    faint: Rgb,
    hairline: Rgb,
    wash: Rgb,
    hover: Rgb,
    pin_live: Rgb,
    side_wash: Rgb,
    side_hover: Rgb,
    side_tile: Rgb,
    side_pin_live: Rgb,
    safe: Rgb,
    warn: Rgb,
}

/// `Palette.NS`, the light half of each pair.
const LIGHT: Colours = Colours {
    ground: Rgb::white(255),        // 1.0
    frame: Rgb::white(244),         // 0.955
    ink: Rgb::white(23),            // 0.09
    muted: Rgb::white(140),         // 0.55
    faint: Rgb::white(212),         // 0.83
    hairline: Rgb::white(232),      // 0.91
    wash: Rgb::white(239),          // 0.937
    hover: Rgb::white(246),         // 0.965
    pin_live: Rgb::white(230),      // 0.90
    side_wash: Rgb::white(228),     // 0.895
    side_hover: Rgb::white(233),    // 0.915
    side_tile: Rgb::white(236),     // 0.925
    side_pin_live: Rgb::white(219), // 0.86
    safe: Rgb::hex(0x14803d),       // (0.08, 0.50, 0.24), green-700
    warn: Rgb::hex(0xb5540a),       // (0.71, 0.33, 0.04), amber-700
};

/// `Palette.NS`, the dark half of each pair.
const DARK: Colours = Colours {
    ground: Rgb::white(28),        // 0.11
    frame: Rgb::white(19),         // 0.075
    ink: Rgb::white(237),          // 0.93
    muted: Rgb::white(148),        // 0.58
    faint: Rgb::white(82),         // 0.32
    hairline: Rgb::white(51),      // 0.20
    wash: Rgb::white(45),          // 0.175
    hover: Rgb::white(38),         // 0.15
    pin_live: Rgb::white(54),      // 0.21
    side_wash: Rgb::white(40),     // 0.155
    side_hover: Rgb::white(33),    // 0.13
    side_tile: Rgb::white(29),     // 0.115
    side_pin_live: Rgb::white(48), // 0.19
    safe: Rgb::hex(0x4ade80),      // (0.29, 0.87, 0.50), green-400
    warn: Rgb::hex(0xfabf24),      // (0.98, 0.75, 0.14), amber-400
};

impl Colours {
    fn named(&self) -> [(&'static str, Rgb); 15] {
        [
            ("ground", self.ground),
            ("frame", self.frame),
            ("ink", self.ink),
            ("muted", self.muted),
            ("faint", self.faint),
            ("hairline", self.hairline),
            ("wash", self.wash),
            ("hover", self.hover),
            ("pin-live", self.pin_live),
            ("side-wash", self.side_wash),
            ("side-hover", self.side_hover),
            ("side-tile", self.side_tile),
            ("side-pin-live", self.side_pin_live),
            ("safe", self.safe),
            ("warn", self.warn),
        ]
    }

    /// foot's 16 colours, each made readable on the terminal background (`ground`):
    /// moved towards black on a light one, white on a dark one, until it reads.
    fn terminal(&self) -> [Rgb; 16] {
        let bg = self.ground;
        // 0.179: the luminance where black and white read equally well on it.
        let to = if bg.luminance() < 0.179 { Rgb(255, 255, 255) } else { Rgb(0, 0, 0) };
        let mut out = FOOT_DEFAULTS.map(Rgb::hex);
        for (i, c) in out.iter_mut().enumerate().skip(1) {
            // 0 is "black", a background colour; 8 is the faint grey (3:1 like Dim text).
            let min = if i == 8 { 3.0 } else { 4.5 };
            let start = *c;
            let mut t = 0.0;
            while ratio(*c, bg) < min && t < 1.0 {
                t += 0.02;
                *c = start.mix(to, t);
            }
        }
        out
    }
}

/// foot.ini(5) defaults for regular0-7 then bright0-7 (starlight theme, V4).
const FOOT_DEFAULTS: [u32; 16] = [0x242424, 0xf62b5a, 0x47b413, 0xe3c401, 0x24acd4, 0xf2affd, 0x13c299, 0xe6e6e6, 0x616161, 0xff4d51, 0x35d450, 0xe9e836, 0x5dc5f8, 0xfeabf2, 0x24dfc4, 0xffffff];

/// Writes through a temporary file, so no reader sees half a file.
fn write(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    if let Err(e) = fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, path)) {
        eprintln!("mp-theme: {}: {e}", path.display());
        exit(1);
    }
}

const HEADER: &str = "Made by mp-theme: the Search browser's greys, light and dark. Don't edit: run mp-theme again.";

/// Caelestia's one shadow round the frame, the top bar and its menus (Caelestia Menus
/// plan, step 1 piece 3): black at this strength, blurred as Qt's MultiEffect blurs
/// with this `blurMax` (caelestia-dots/shell `modules/drawers/ContentWindow.qml` at
/// `0e6da61`). The same in both modes (its `m3shadow` is black in both).
const SHADOW: f32 = 0.7;
const SHADOW_BLUR: u32 = 15;

fn colours_toml(mode: &str, dark: &Colours, light: &Colours) -> String {
    let mut s = format!("# {HEADER}\nmode = \"{mode}\"\nshadow = {SHADOW}\nshadow-blur = {SHADOW_BLUR}\n");
    for (name, c) in [("dark", dark), ("light", light)] {
        let _ = write!(s, "\n[{name}]\n");
        for (key, rgb) in c.named() {
            let _ = writeln!(s, "{key} = \"#{}\"", rgb.as_hex());
        }
    }
    s
}

fn foot_ini(mode: &str, dark: &Colours, light: &Colours) -> String {
    let mut s = format!("# {HEADER}\ninitial-color-theme={mode}\n");
    for (name, c) in [("colors-dark", dark), ("colors-light", light)] {
        let _ = write!(
            s,
            "\n[{name}]\nbackground={}\nforeground={}\ncursor={} {}\nselection-background={}\nselection-foreground={}\n",
            c.ground.as_hex(),
            c.ink.as_hex(),
            c.ground.as_hex(),
            c.ink.as_hex(),
            c.wash.as_hex(),
            c.ink.as_hex()
        );
        for (i, rgb) in c.terminal().iter().enumerate() {
            let (kind, n) = if i < 8 { ("regular", i) } else { ("bright", i - 8) };
            let _ = writeln!(s, "{kind}{n}={}", rgb.as_hex());
        }
    }
    s
}

/// pid -> (name, parent pid), from /proc/<pid>/stat: "pid (name) state ppid ...".
fn processes() -> HashMap<String, (String, String)> {
    let mut procs = HashMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else { continue };
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else { continue };
        let ppid = stat[close + 2..].split(' ').nth(1).unwrap_or("");
        procs.insert(stat[..open].trim().to_owned(), (stat[open + 1..close].to_owned(), ppid.to_owned()));
    }
    procs
}

/// Sends the colours to every terminal whose parent is foot (its shell's /dev/pts).
fn recolour_open_foot_windows(c: &Colours, procs: &HashMap<String, (String, String)>) {
    let osc = |n: &str, rgb: Rgb| format!("\x1b]{n};#{}\x1b\\", rgb.as_hex());
    let mut codes = osc("10", c.ink) + &osc("11", c.ground) + &osc("12", c.ink) + &osc("17", c.wash) + &osc("19", c.ink);
    for (i, rgb) in c.terminal().iter().enumerate() {
        codes += &osc(&format!("4;{i}"), *rgb);
    }
    let mut done = vec![];
    for (pid, (_, ppid)) in procs {
        if procs.get(ppid).is_none_or(|(name, _)| name != "foot") {
            continue;
        }
        let Ok(tty) = fs::read_link(format!("/proc/{pid}/fd/0")) else { continue };
        if tty.starts_with("/dev/pts/") && !done.contains(&tty) {
            let _ = fs::write(&tty, &codes);
            done.push(tty);
        }
    }
}

/// Tells every M&P program that listens to read colours.toml and its other settings
/// (the icon set, `mp-ui/icons`) again (SIGUSR2): its name starts with `mp-` and it holds the signal (blocked or caught), so programs
/// that don't listen (mp-player) aren't ended by it.
fn recolour_m_and_p_apps(procs: &HashMap<String, (String, String)>) {
    for (pid, (name, _)) in procs {
        if name.starts_with("mp-")
            && holds_usr2(pid)
            && let Ok(pid) = pid.parse()
        {
            // SAFETY: sends a signal; reads and writes nothing.
            unsafe { libc::kill(pid, libc::SIGUSR2) };
        }
    }
}

/// SIGUSR2 in the program's blocked or caught set (`/proc/<pid>/status`, hex masks,
/// signal n = bit n - 1).
fn holds_usr2(pid: &str) -> bool {
    let Ok(status) = fs::read_to_string(format!("/proc/{pid}/status")) else { return false };
    let bit = 1u64 << (libc::SIGUSR2 - 1);
    status.lines().any(|l| (l.starts_with("SigBlk:") || l.starts_with("SigCgt:")) && u64::from_str_radix(l[7..].trim(), 16).is_ok_and(|m| m & bit != 0))
}

fn main() {
    // `tap`: only the tap, the colours left as they are (`mp-settings` after it saves a
    // pick, Settings Window plan).
    if env::args().nth(1).as_deref() == Some("tap") {
        recolour_m_and_p_apps(&processes());
        return;
    }
    let home = env::var("HOME").unwrap_or_default();
    let dir = env::var("XDG_CONFIG_HOME").unwrap_or(format!("{home}/.config")) + "/mp-theme";
    let list = format!("{dir}/colours.toml");
    let current = fs::read_to_string(&list).ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("mode = \"")?.strip_suffix('"').map(str::to_owned)));
    let current = current.unwrap_or_else(|| "dark".into());

    let mut mode = current.clone();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "dark" | "light" => mode = arg,
            "toggle" => mode = if current == "dark" { "light".into() } else { "dark".into() },
            _ => {
                eprintln!("usage: mp-theme [dark|light|toggle|tap]");
                exit(2);
            }
        }
    }
    let (dark, light) = (DARK, LIGHT);

    let now = if mode == "light" { &light } else { &dark };
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("mp-theme: {dir}: {e}");
        exit(1);
    }
    write(Path::new(&list), &colours_toml(&mode, &dark, &light));
    write(Path::new(&format!("{dir}/foot.ini")), &foot_ini(&mode, &dark, &light));
    let procs = processes();
    recolour_open_foot_windows(now, &procs);
    recolour_m_and_p_apps(&procs);
    println!("mp-theme: {mode}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_are_search_s_white_values() {
        // The hex Search's website draws its app with.
        for (rgb, hex) in [(LIGHT.ink, 0x171717), (LIGHT.muted, 0x8c8c8c), (LIGHT.faint, 0xd4d4d4), (LIGHT.hairline, 0xe8e8e8), (LIGHT.wash, 0xefefef), (LIGHT.hover, 0xf6f6f6)] {
            assert_eq!(rgb, Rgb::hex(hex));
        }
        assert_eq!(DARK.ground, Rgb::hex(0x1c1c1c));
        assert_eq!(DARK.side_tile, Rgb::hex(0x1d1d1d));
    }

    #[test]
    fn shadow_numbers_come_before_the_first_section() {
        // mp-wallpaper reads them there, outside both modes.
        let text = colours_toml("dark", &DARK, &LIGHT);
        let top = &text[..text.find('[').unwrap()];
        assert!(top.contains("\nshadow = 0.7\n") && top.contains("\nshadow-blur = 15\n"), "{top}");
    }

    #[test]
    fn terminal_colours_are_readable_on_both_sets() {
        for c in [LIGHT, DARK] {
            let colours = c.terminal();
            assert_eq!(colours[0], Rgb::hex(FOOT_DEFAULTS[0]));
            for (i, rgb) in colours.iter().enumerate().skip(1) {
                let min = if i == 8 { 3.0 } else { 4.5 };
                assert!(ratio(*rgb, c.ground) >= min, "{} colour {i}", c.ground.as_hex());
            }
        }
    }

    #[test]
    fn holds_usr2_reads_this_thread_s_blocked_signals() {
        assert!(!holds_usr2("thread-self"));
        assert!(!holds_usr2("no-such-program"));
        // SAFETY: changes this test thread's signal mask only.
        unsafe {
            let mut set = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGUSR2);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        assert!(holds_usr2("thread-self"));
    }
}
