//! The colour list mp-theme writes (`~/.config/mp-theme/colours.toml`): `mode`,
//! then one `[dark]` and one `[light]` section of `name = "#rrggbb"` lines. mp-theme
//! taps every M&P program that holds SIGUSR2 once it has written new ones (`hold` +
//! `changes`, on the shared listener `crate::signals`).

use std::{fs, path::PathBuf};

use iced::{Color, Subscription};

/// One `Colours` from a list of names: every field a colour read by its name, `_` as
/// `-` in colours.toml (`surface_container` there `surface-container`).
macro_rules! colours {
    ($($(#[$doc:meta])* $field:ident),* $(,)?) => {
        /// The desktop's colours, a light and a dark set mp-theme writes: every Material
        /// colour role (the Material Sheet's Colour roles; Material Look step 2, his pick
        /// 2026-11-30), made from the wallpaper by Caelestia's helper (`crates/mp-theme`),
        /// plus its `success` four. Two grounds: `surface` round the cards (the frame, the
        /// top bar, the gaps) and `surface_container` on every card (a window, a pop-up, a
        /// menu, the music box). Never put `surface` on a card. Hover, focus and press are
        /// Material's state layers worked out in code (`style::HOVER`). Each part takes
        /// its exact Material roles in its own step; until then each keeps the role its
        /// old slot held (ground `surface_container`, frame `surface`, ink `on_surface`,
        /// muted `on_surface_variant`, faint `outline`, hairline `outline_variant`, wash
        /// `secondary_container`, raised `surface_container_high`, accent `primary`,
        /// on-accent `on_primary`, warn `error`, safe `success`).
        #[derive(Debug, Clone, Copy)]
        pub struct Colours {
            $($(#[$doc])* pub $field: Color,)*
            /// Caelestia's one shadow under the frame, the top bar and its menus: black at
            /// this strength, blurred as Qt's `blurMax` (`shadow`, `shadow-blur`, before
            /// the first section; the frame's own in mp-wallpaper reads the same two). 0 = none.
            pub shadow: f32,
            pub shadow_blur: f32,
            /// The dark set is on (colours.toml's `mode`): read, never guessed from a colour.
            pub dark: bool,
            /// The terminals' sixteen (black, red, green, yellow, blue, magenta, cyan, white,
            /// then their bright twins), each readable on `surface_container`, the terminals'
            /// ground: mp-theme's `terminal-0` .. `terminal-15`, the same it gives foot.
            pub terminal: [Color; 16],
        }

        impl Colours {
            /// Each colour from `get` by its colours.toml name.
            pub(crate) fn read(get: impl Fn(&str) -> Color, number: impl Fn(&str) -> f32, dark: bool) -> Self {
                Self {
                    $($field: get(&stringify!($field).replace('_', "-")),)*
                    shadow: number("shadow"),
                    shadow_blur: number("shadow-blur"),
                    dark,
                    terminal: std::array::from_fn(|i| get(&format!("terminal-{i}"))),
                }
            }
        }
    };
}

colours!(
    primary,
    on_primary,
    primary_container,
    on_primary_container,
    primary_fixed,
    primary_fixed_dim,
    on_primary_fixed,
    on_primary_fixed_variant,
    inverse_primary,
    secondary,
    on_secondary,
    secondary_container,
    on_secondary_container,
    secondary_fixed,
    secondary_fixed_dim,
    on_secondary_fixed,
    on_secondary_fixed_variant,
    tertiary,
    on_tertiary,
    tertiary_container,
    on_tertiary_container,
    tertiary_fixed,
    tertiary_fixed_dim,
    on_tertiary_fixed,
    on_tertiary_fixed_variant,
    error,
    on_error,
    error_container,
    on_error_container,
    success,
    on_success,
    success_container,
    on_success_container,
    background,
    on_background,
    surface,
    on_surface,
    surface_variant,
    on_surface_variant,
    surface_dim,
    surface_bright,
    surface_container_lowest,
    surface_container_low,
    surface_container,
    surface_container_high,
    surface_container_highest,
    surface_tint,
    inverse_surface,
    inverse_on_surface,
    outline,
    outline_variant,
    scrim,
);

impl Colours {
    /// The one greyed-out look on the desktop (his rule 2026-12-05: "make sure that this is
    /// the only greyed out look throughout the entire desktop"): Material's disabled part, a
    /// face `on_surface` at `DISABLED_FACE` and its words and pictures `on_surface` at
    /// `DISABLED`. A part out of reach takes both from here, never a fade of its own (a
    /// faceless part takes the second alone). The one exception is his pick: the camera's
    /// drawing fades its own colours (`apps/shell/src/camera.rs`), as this grey vanishes
    /// on its accent body.
    pub fn greyed(&self) -> (Color, Color) {
        (self.on_surface.scale_alpha(crate::style::DISABLED_FACE), self.on_surface.scale_alpha(crate::style::DISABLED))
    }

    /// One of Apple's greys (`apple`): the words' colour at `strength`, see-through, so it
    /// takes the tint of whatever it is drawn over.
    pub fn grey(&self, strength: f32) -> Color {
        self.on_surface.scale_alpha(strength)
    }

    /// Apple's secondary words (`apple::SECONDARY_LABEL`, a touch stronger in the dark).
    pub fn secondary_label(&self) -> Color {
        self.grey(if self.dark { apple::SECONDARY_LABEL_DARK } else { apple::SECONDARY_LABEL })
    }
}

/// Apple's greys (Apple Look, his pick 6; the Apple Sheet's Colours rows `Fills (Opaque)`
/// and `Text (Opaque)`): black in light mode, white in dark, at these strengths over
/// whatever is under. Ours are `on_surface` at the same strengths (`Colours::grey`), so
/// they take the wallpaper's tint. Light and dark share every strength but the secondary
/// words'.
pub mod apple {
    pub const FILL_PRIMARY: f32 = 0.10;
    pub const FILL_SECONDARY: f32 = 0.08;
    pub const FILL_TERTIARY: f32 = 0.05;
    pub const FILL_QUATERNARY: f32 = 0.03;
    pub const FILL_QUINARY: f32 = 0.02;
    pub const LABEL: f32 = 0.85;
    pub const SECONDARY_LABEL: f32 = 0.50;
    pub const SECONDARY_LABEL_DARK: f32 = 0.55;
    pub const TERTIARY_LABEL: f32 = 0.25;
    pub const QUATERNARY_LABEL: f32 = 0.10;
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
    let get = |name: &str| value(&file, Some(mode), name).and_then(hex).unwrap_or(Color::from_rgb8(0x80, 0x80, 0x80));
    let number = |name: &str| value(&file, None, name).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    Colours::read(get, number, mode != "light")
}

/// A colour of its own for each role, so a test can tell a swapped pair.
#[cfg(test)]
pub(crate) fn distinct() -> Colours {
    Colours::read(|name| Color::from_rgb8(name.len() as u8, name.bytes().map(u32::from).sum::<u32>() as u8, name.as_bytes()[0]), |_| 0.0, true)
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

/// Takes mp-theme's tap (SIGUSR2, which would end the program) for `changes`, and
/// shows mp-theme this program listens: first thing in `main`, before any thread starts.
pub fn hold() {
    crate::signals::hold(&[libc::SIGUSR2]);
}

/// One message each time mp-theme has written new colours: read them with `load`. The
/// region picks (`time::region`: clock, temperatures, data sizes) are re-read on it too,
/// here so every app's next draw has them.
pub fn changes() -> Subscription<()> {
    crate::signals::taps(libc::SIGUSR2).map(|()| crate::time::region::reload())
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
