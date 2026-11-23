//! Icons are drawn once into a small picture; the drawing itself is thrown away.
//!
//! Two picture sets, Boxicons and Tabler (Settings Window plan, his ask 2026-11-10): every
//! picture is a pair (`pic!`), the pick read from `<config>/mp-ui/icons` (the word
//! `tabler`; no file or any other word = Boxicons). Apps re-read it on the colour tap,
//! which already redraws every picture.

use std::sync::atomic::{AtomicU8, Ordering};

use iced::Color;
use iced::widget::image;
use resvg::{tiny_skia, usvg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    Boxicons,
    Tabler,
}

impl Set {
    /// The pick file's word: `tabler` in any case, spaces and line ends ignored.
    fn from_word(word: &str) -> Self {
        if word.trim().eq_ignore_ascii_case("tabler") { Self::Tabler } else { Self::Boxicons }
    }
}

/// 0 = not read yet, else `Set as u8 + 1`.
static SET: AtomicU8 = AtomicU8::new(0);

/// The picked set, read from the file the first time.
pub fn set() -> Set {
    match SET.load(Ordering::Relaxed) {
        0 => reload(),
        1 => Set::Boxicons,
        _ => Set::Tabler,
    }
}

/// The pick file.
fn file() -> std::path::PathBuf {
    crate::colours::config_dir().join("mp-ui/icons")
}

/// Reads the pick file again (the colour tap's first step).
pub fn reload() -> Set {
    let set = Set::from_word(&std::fs::read_to_string(file()).unwrap_or_default());
    SET.store(set as u8 + 1, Ordering::Relaxed);
    set
}

/// Saves a pick (`mp-settings`); every app reads it on the next tap (`mp-theme tap`).
pub fn save(set: Set) -> std::io::Result<()> {
    let file = file();
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, if set == Set::Tabler { "tabler\n" } else { "boxicons\n" })
}

/// The picked set's one of a pair: a picture or a whole table of them.
pub fn pick<T>(boxicons: T, tabler: T) -> T {
    match set() {
        Set::Boxicons => boxicons,
        Set::Tabler => tabler,
    }
}

/// A picture in both sets, by file name in the calling app's `assets/` (no `.svg`): the
/// picked one's bytes. A missing file is a compile error, so every picture has both.
#[macro_export]
macro_rules! pic {
    ($bx:literal, $tb:literal) => {
        $crate::icon::pick::<&'static [u8]>(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $bx, ".svg")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $tb, ".svg")))
    };
}

/// A one-colour icon (Boxicons, our logo): its shape, filled with `colour`.
pub fn svg(data: &[u8], size: u32, colour: Color) -> image::Handle {
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).expect("bundled icon");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("icon size");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let [r, g, b, _] = colour.into_rgba8();
    let pixels: Vec<u8> = pixmap.pixels().iter().flat_map(|p| [r, g, b, p.alpha()]).collect();
    image::Handle::from_rgba(size, size, pixels)
}

/// A picture drawn from SVG in its own colours (Notes' `.svg` pictures, M&P Notes
/// step 1 piece B), at its own size, never wider than `most` (the room it is shown in,
/// so a huge drawing costs no more than it shows); none when it can't be read.
pub fn drawing(data: &[u8], most: Option<u32>) -> Option<image::Handle> {
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).ok()?;
    let own = tree.size();
    let scale = most.map_or(1.0, |m| (m as f32 / own.width()).min(1.0));
    let (w, h) = ((own.width() * scale).ceil() as u32, (own.height() * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let pixels: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Some(image::Handle::from_rgba(pixmap.width(), pixmap.height(), pixels))
}

/// The blank columns left and right of a picture's drawing (alpha under 64 counts as
/// blank), so a gap can be measured to what is drawn (his "make the space even").
pub fn side_blank(picture: &image::Handle) -> (f32, f32) {
    let image::Handle::Rgba { width, height, pixels, .. } = picture else { return (0.0, 0.0) };
    let (w, h) = (*width as usize, *height as usize);
    let inked = |x: usize| (0..h).any(|y| pixels[(y * w + x) * 4 + 3] >= 64);
    let left = (0..w).take_while(|&x| !inked(x)).count();
    if left == w {
        return (0.0, 0.0);
    }
    let right = (0..w).rev().take_while(|&x| !inked(x)).count();
    (left as f32, right as f32)
}

/// An icon in plain and lit colours: the two copies `pill::Highlight` draws.
#[derive(Debug, Clone)]
pub struct Pair {
    plain: image::Handle,
    lit: image::Handle,
}

impl Pair {
    pub fn new(data: &[u8], size: u32, plain: Color, lit: Color) -> Self {
        Self { plain: svg(data, size, plain), lit: svg(data, size, lit) }
    }

    pub fn get(&self, lit: bool) -> image::Handle {
        if lit { self.lit.clone() } else { self.plain.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::Set;

    #[test]
    fn pick_file_words() {
        assert_eq!(Set::from_word(""), Set::Boxicons, "no file");
        assert_eq!(Set::from_word("tabler"), Set::Tabler);
        assert_eq!(Set::from_word("Tabler\n"), Set::Tabler);
        assert_eq!(Set::from_word("boxicons"), Set::Boxicons);
        assert_eq!(Set::from_word("tablerx"), Set::Boxicons, "junk");
    }
}
