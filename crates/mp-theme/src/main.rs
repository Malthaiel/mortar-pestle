//! mp-theme: the one colour list (Linux Native Apps plan, Phase 3 step 4). Since
//! 2026-11-21 Caelestia's colours made from the wallpaper (his ask: "the color palette
//! that is currently in the [Caelestia] test window i want to get exactly in our actual
//! desktop", following the wallpaper, made by Caelestia's own helper): the helper
//! (caelestia-dots/cli, a separate GPL program in ~/.local/share/caelestia-cli, called,
//! never copied) makes its Material You colours from the picture, a dark and a light
//! set, and each of our places takes the colour Caelestia paints its own twin with
//! (`from_caelestia`). Before: the Search browser's greys (2026-11-20), hooxoo's
//! (2026-11-09). Written to ~/.config/mp-theme/ as colours.toml (apps) and foot.ini
//! (included by foot's config). Open foot windows are recoloured with escape codes, and
//! every M&P program that listens is told to read colours.toml again (SIGUSR2).
//!
//!   mp-theme wallpaper <picture> [dark|light|toggle]   new colours from the picture
//!   mp-theme [dark|light|toggle]                       the other mode, same colours
//!
//!   mp-theme terminal                                  only the terminals' see-through
//!
//! No mode keeps the current one: Caelestia's own dark / light pick from the picture's
//! brightness is not used (his pick 2026-11-21).
//!
//! The terminals' background is as solid as the whole percent in ~/.config/mp-ui/
//! terminal-opacity (Settings' Appearance page, See-Through Windows plan step 2): foot.ini's
//! `alpha` and the open ones' OSC 11. `terminal` is Settings' live drag: foot.ini, the
//! open foot terminals and M&P Terminal (which reads it itself) only, no other app told (a
//! drag sends many). The terminals' sixteen go into colours.toml too (`terminal-0..15`).
use std::{
    collections::HashMap,
    env,
    fmt::Write as _,
    fs,
    path::Path,
    process::{Command, Stdio, exit},
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb(u8, u8, u8);

impl Rgb {
    const fn hex(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    fn as_hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// `rrggbb` or `#rrggbb`, either case.
    fn parse(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#').unwrap_or(s);
        (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok().map(Self::hex))?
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

/// Material's colour roles (the Material Sheet's Colour roles; Material Look step 2)
/// and Caelestia's `success` four, by their colours.toml names: every program reads
/// them (`mp_ui::colours`), each the same role in Caelestia's scheme.json (`camel`).
const ROLES: [&str; 52] = [
    "primary",
    "on-primary",
    "primary-container",
    "on-primary-container",
    "primary-fixed",
    "primary-fixed-dim",
    "on-primary-fixed",
    "on-primary-fixed-variant",
    "inverse-primary",
    "secondary",
    "on-secondary",
    "secondary-container",
    "on-secondary-container",
    "secondary-fixed",
    "secondary-fixed-dim",
    "on-secondary-fixed",
    "on-secondary-fixed-variant",
    "tertiary",
    "on-tertiary",
    "tertiary-container",
    "on-tertiary-container",
    "tertiary-fixed",
    "tertiary-fixed-dim",
    "on-tertiary-fixed",
    "on-tertiary-fixed-variant",
    "error",
    "on-error",
    "error-container",
    "on-error-container",
    "success",
    "on-success",
    "success-container",
    "on-success-container",
    "background",
    "on-background",
    "surface",
    "on-surface",
    "surface-variant",
    "on-surface-variant",
    "surface-dim",
    "surface-bright",
    "surface-container-lowest",
    "surface-container-low",
    "surface-container",
    "surface-container-high",
    "surface-container-highest",
    "surface-tint",
    "inverse-surface",
    "inverse-on-surface",
    "outline",
    "outline-variant",
    "scrim",
];

/// `surface-container-high` as Caelestia's scheme.json names it: `surfaceContainerHigh`.
fn camel(name: &str) -> String {
    let mut words = name.split('-');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |s, w| s + &w[..1].to_uppercase() + &w[1..])
}

/// One set: every role, by name, in `ROLES`' order.
#[derive(Clone, Debug, PartialEq)]
struct Colours(Vec<(&'static str, Rgb)>);

/// Caelestia's colours (its Material role -> colour), every role under its own name.
/// Hover, focus and press are Material's state layers, worked out by each program
/// (`mp_ui::style::HOVER`). None when a role is missing.
fn from_caelestia(role: impl Fn(&str) -> Option<Rgb>) -> Option<Colours> {
    Colours::by_name(|name| role(&camel(name)))
}

/// Every `"name": "rrggbb"` in Caelestia's scheme.json (Python's `json.dumps`, its
/// own spacing).
fn roles(json: &str) -> HashMap<&str, Rgb> {
    let parts: Vec<&str> = json.split('"').collect();
    parts.windows(3).filter(|w| w[1].trim() == ":").filter_map(|w| Some((w[0], Rgb::parse(w[2])?))).collect()
}

/// The dark and the light set Caelestia's colour helper makes from `picture`, as its
/// test window shows them: the picture set, its colours made "dynamic" (from the
/// picture; that needs a picture first), the picture again (only then does it pick how
/// colourful a set to make), then each mode, its scheme printed after each. All in one
/// start of the helper (our wrapper's `;` between commands and `json` printing the
/// scheme): ~0.2 s for a new picture, ~0.08 s after; five starts took ~0.5 / ~0.35 s
/// (measured 2026-11-22, the same colours). Its state and cache are our own folders,
/// so its picture, picks and saved sets stay ours.
fn from_picture(picture: &str, state: &str, cache: &str) -> Result<(Colours, Colours), String> {
    let data = env::var("XDG_DATA_HOME").unwrap_or(format!("{}/.local/share", home()));
    let helper = format!("{data}/caelestia-cli/bin/caelestia");
    let p = picture;
    let steps = ["wallpaper", "-f", p, ";", "scheme", "set", "-n", "dynamic", ";", "wallpaper", "-f", p, ";", "scheme", "set", "-m", "dark", ";", "json", ";", "scheme", "set", "-m", "light", ";", "json"];
    let out = Command::new(&helper).args(steps).env("XDG_STATE_HOME", state).env("XDG_CACHE_HOME", cache).stderr(Stdio::inherit()).output();
    let out = out.map_err(|e| format!("{helper}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{helper} {} failed", steps.join(" ")));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let printed: Vec<&str> = text.lines().filter(|l| l.starts_with('{')).collect();
    let set = |json: &str| {
        let found = roles(json);
        from_caelestia(|r| found.get(r).copied()).ok_or_else(|| format!("{helper}: a colour is missing"))
    };
    match printed[..] {
        [.., dark, light] => Ok((set(dark)?, set(light)?)),
        _ => Err(format!("{helper}: no scheme printed")),
    }
}

/// One mode's set back from colours.toml (`[dark]` / `[light]`), as `colours_toml`
/// wrote it.
fn read_set(text: &str, mode: &str) -> Option<Colours> {
    let section = text.split(&format!("[{mode}]")).nth(1)?.split("\n[").next()?;
    Colours::by_name(|name| section.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == name).and_then(|(_, v)| Rgb::parse(v.trim().trim_matches('"')))))
}

fn home() -> String {
    env::var("HOME").unwrap_or_default()
}

/// The terminals' background, a whole percent solid (Settings writes it); none or a bad one
/// = 100, foot's own default: solid.
fn solid() -> u8 {
    let config = env::var("XDG_CONFIG_HOME").unwrap_or(format!("{}/.config", home()));
    fs::read_to_string(format!("{config}/mp-ui/terminal-opacity")).ok().and_then(|s| s.trim().parse().ok()).map_or(100, |n: u8| n.min(100))
}

fn usage() -> ! {
    eprintln!("usage: mp-theme [wallpaper <picture>] [dark|light|toggle] | mp-theme tap | mp-theme terminal");
    exit(2);
}

impl Colours {
    /// Each colour from `get`, by its colours.toml name; None when one is missing.
    fn by_name(get: impl Fn(&str) -> Option<Rgb>) -> Option<Self> {
        ROLES.iter().map(|&n| Some((n, get(n)?))).collect::<Option<_>>().map(Self)
    }

    fn named(&self) -> &[(&'static str, Rgb)] {
        &self.0
    }

    /// The colour named `name` (one of `ROLES`).
    fn get(&self, name: &str) -> Rgb {
        self.0.iter().find(|(n, _)| *n == name).map_or(Rgb(0, 0, 0), |(_, c)| *c)
    }

    /// foot's 16 colours, each made readable on the terminal background (`surface-container`):
    /// moved towards black on a light one, white on a dark one, until it reads.
    fn terminal(&self) -> [Rgb; 16] {
        let bg = self.get("surface-container");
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

/// Whole or not at all (`mp_save`), so no reader sees half a file.
fn write(path: &Path, text: &str) {
    if let Err(e) = mp_save::save(path, text) {
        eprintln!("mp-theme: {}: {e}", path.display());
        exit(1);
    }
}

const HEADER: &str = "Made by mp-theme: Caelestia's colours from the wallpaper, light and dark. Don't edit: run mp-theme again.";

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
        for (key, rgb) in c.named().iter() {
            let _ = writeln!(s, "{key} = \"#{}\"", rgb.as_hex());
        }
        // The terminals' sixteen, the same foot.ini gets: M&P Terminal reads them here.
        for (i, rgb) in c.terminal().iter().enumerate() {
            let _ = writeln!(s, "terminal-{i} = \"#{}\"", rgb.as_hex());
        }
    }
    s
}

/// `solid`: the background's whole percent, as `alpha` (only where a cell has the
/// background colour, `matching`, Caelestia's: words and coloured cells stay whole).
fn foot_ini(mode: &str, dark: &Colours, light: &Colours, solid: u8) -> String {
    let mut s = format!("# {HEADER}\ninitial-color-theme={mode}\n");
    let alpha = f32::from(solid) / 100.0;
    for (name, c) in [("colors-dark", dark), ("colors-light", light)] {
        let _ = write!(
            s,
            "\n[{name}]\nalpha={alpha}\nalpha-mode=matching\nbackground={}\nforeground={}\ncursor={} {}\nselection-background={}\nselection-foreground={}\n",
            c.get("surface-container").as_hex(),
            c.get("on-surface").as_hex(),
            c.get("surface-container").as_hex(),
            c.get("on-surface").as_hex(),
            c.get("secondary-container").as_hex(),
            c.get("on-surface").as_hex()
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
/// The background with its see-through, `[percent]#rrggbb` (URxvt's form, foot-ctlseqs(7)).
fn recolour_open_foot_windows(c: &Colours, solid: u8, procs: &HashMap<String, (String, String)>) {
    let osc = |n: &str, rgb: Rgb| format!("\x1b]{n};#{}\x1b\\", rgb.as_hex());
    let (ink, card) = (c.get("on-surface"), c.get("surface-container"));
    let mut codes = osc("10", ink) + &format!("\x1b]11;[{solid}]#{}\x1b\\", card.as_hex()) + &osc("12", ink) + &osc("17", c.get("secondary-container")) + &osc("19", ink);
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
            // A terminal, not a file: written straight, never through `mp_save`.
            #[allow(clippy::disallowed_methods, reason = "a terminal, not a file")]
            let _ = fs::write(&tty, &codes);
            done.push(tty);
        }
    }
}

/// Tells every M&P program that listens to read colours.toml and its other settings
/// (the icon set, `mp-ui/icons`) again (SIGUSR2): its name starts with `mp-` and it holds the signal (blocked or caught), so programs
/// that don't listen (mp-player) aren't ended by it. A program's own helpers (a child
/// under its name: the browser's Chromium processes re-run mp-browser) are skipped:
/// they catch the signal for their own ends, and a Chromium page worker ends on it.
/// `only`: just the programs of that name (a see-through drag taps M&P Terminal alone).
fn recolour_m_and_p_apps(procs: &HashMap<String, (String, String)>, only: Option<&str>) {
    for (pid, (name, ppid)) in procs {
        if name.starts_with("mp-")
            && only.is_none_or(|only| name == only)
            && procs.get(ppid).is_none_or(|(parent, _)| parent != name)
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
        recolour_m_and_p_apps(&processes(), None);
        return;
    }
    let xdg = |name: &str, or: &str| env::var(name).unwrap_or(format!("{}/{or}", home())) + "/mp-theme";
    let dir = xdg("XDG_CONFIG_HOME", ".config");
    let list = format!("{dir}/colours.toml");
    let old = fs::read_to_string(&list).unwrap_or_default();
    let current = old.lines().find_map(|l| l.strip_prefix("mode = \"")?.strip_suffix('"').map(str::to_owned));
    let current = current.unwrap_or_else(|| "dark".into());

    let mut mode = current.clone();
    let mut picture = None;
    let mut only_terminals = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "terminal" => only_terminals = true,
            "dark" | "light" => mode = arg,
            "toggle" => mode = if current == "dark" { "light".into() } else { "dark".into() },
            "wallpaper" => picture = Some(args.next().unwrap_or_else(|| usage())),
            _ => usage(),
        }
    }
    let sets = match &picture {
        Some(p) => from_picture(p, &xdg("XDG_STATE_HOME", ".local/state"), &xdg("XDG_CACHE_HOME", ".cache")),
        None => read_set(&old, "dark").zip(read_set(&old, "light")).ok_or(format!("{list}: no colours yet: run mp-theme wallpaper <picture>")),
    };
    let (dark, light) = sets.unwrap_or_else(|e| {
        eprintln!("mp-theme: {e}");
        exit(1);
    });

    let now = if mode == "light" { &light } else { &dark };
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("mp-theme: {dir}: {e}");
        exit(1);
    }
    let solid = solid();
    write(Path::new(&format!("{dir}/foot.ini")), &foot_ini(&mode, &dark, &light, solid));
    let procs = processes();
    recolour_open_foot_windows(now, solid, &procs);
    if only_terminals {
        // M&P Terminal reads its ground's see-through on the tap, as the apps their colours.
        recolour_m_and_p_apps(&procs, Some("mp-terminal"));
        return;
    }
    write(Path::new(&list), &colours_toml(&mode, &dark, &light));
    recolour_m_and_p_apps(&procs, None);
    println!("mp-theme: {mode}");
}

#[cfg(test)]
mod tests {
    use super::*;

    // Caelestia's helper on his wallpaper, 2026-11-21 (its scheme.json, cut to the roles
    // we use): what its test window showed in each mode. `surfaceContainerHigh` is not
    // from that run: added 2026-11-22 with the `raised` place, a grey between the card's
    // and the picked one's.
    const DARK_JSON: &str = r#"{"name": "dynamic", "mode": "dark", "colours": {"surface": "0e0e0e", "surfaceContainer": "1a1a1a", "onSurface": "e5e5e5", "onSurfaceVariant": "ababab", "outline": "767676", "outlineVariant": "484848", "secondaryContainer": "3b3b3b", "onSecondaryContainer": "bfbfbf", "surfaceContainerHigh": "242424", "success": "B5CCBA", "error": "d98883", "primary": "c6c6c6", "onPrimary": "404040"}}"#;
    const LIGHT_JSON: &str = r#"{"name": "dynamic", "mode": "light", "colours": {"surface": "f9f9f9", "surfaceContainer": "eeeeee", "onSurface": "323232", "onSurfaceVariant": "5f5f5f", "outline": "7b7b7b", "outlineVariant": "b2b2b2", "secondaryContainer": "e3e3e3", "onSecondaryContainer": "515151", "surfaceContainerHigh": "e8e8e8", "success": "4F6354", "error": "8f4b47", "primary": "5e5e5e", "onPrimary": "f7f7f7"}}"#;

    /// The fixtures hold only the roles these tests check; every other role a filler.
    fn set(json: &str) -> Colours {
        let found = roles(json);
        from_caelestia(|r| Some(found.get(r).copied().unwrap_or(Rgb(1, 2, 3)))).unwrap()
    }

    #[test]
    fn caelestia_s_colours_land_in_their_places() {
        // The table he approved 2026-11-21 (dark).
        let d = set(DARK_JSON);
        let want = [
            ("surface", 0x0e0e0e),
            ("surface-container", 0x1a1a1a),
            ("on-surface", 0xe5e5e5),
            ("on-surface-variant", 0xababab),
            ("outline", 0x767676),
            ("outline-variant", 0x484848),
            ("secondary-container", 0x3b3b3b),
            ("surface-container-high", 0x242424),
            ("success", 0xb5ccba),
            ("error", 0xd98883),
            ("primary", 0xc6c6c6),
            ("on-primary", 0x404040),
        ];
        assert_eq!(d.named().len(), ROLES.len());
        for (name, hex) in want {
            assert_eq!(d.get(name), Rgb::hex(hex), "{name}");
        }
        assert_eq!(camel("on-primary-fixed-variant"), "onPrimaryFixedVariant");
        assert!(from_caelestia(|r| (r != "primary").then_some(Rgb(1, 2, 3))).is_none(), "a missing role is no set");
    }

    #[test]
    fn colours_toml_reads_back() {
        let (d, l) = (set(DARK_JSON), set(LIGHT_JSON));
        let text = colours_toml("dark", &d, &l);
        assert_eq!(read_set(&text, "dark"), Some(d));
        assert_eq!(read_set(&text, "light"), Some(l));
        assert_eq!(read_set("mode = \"dark\"\n[dark]\nsurface = \"#000000\"\n", "dark"), None);
    }

    #[test]
    fn shadow_numbers_come_before_the_first_section() {
        // mp-wallpaper reads them there, outside both modes.
        let text = colours_toml("dark", &set(DARK_JSON), &set(LIGHT_JSON));
        let top = &text[..text.find('[').unwrap()];
        assert!(top.contains("\nshadow = 0.7\n") && top.contains("\nshadow-blur = 15\n"), "{top}");
    }

    #[test]
    fn terminal_colours_are_readable_on_both_sets() {
        for c in [set(LIGHT_JSON), set(DARK_JSON)] {
            let colours = c.terminal();
            assert_eq!(colours[0], Rgb::hex(FOOT_DEFAULTS[0]));
            for (i, rgb) in colours.iter().enumerate().skip(1) {
                let min = if i == 8 { 3.0 } else { 4.5 };
                let bg = c.get("surface-container");
                assert!(ratio(*rgb, bg) >= min, "{} colour {i}", bg.as_hex());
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
