//! Icons are drawn once into a small picture; the drawing itself is thrown away.
//!
//! One picture set, Boxicons v3 Filled (Notes Icons plan step 3, his ask 2026-11-23:
//! "just remove the tabler icons entirely. boxicons only"; the Tabler switch, its
//! Settings page and pick file are gone).

use iced::Color;
use iced::widget::image;
use resvg::{tiny_skia, usvg};

/// A picture by file name in the calling app's `assets/` (no `.svg`): its bytes. A
/// missing file is a compile error. `env!` here is the CALLER's folder (macros expand
/// where they are used); the cast lets pictures of different sizes share an array.
#[macro_export]
macro_rules! pic {
    ($bx:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $bx, ".svg")) as &'static [u8]
    };
}

/// CachyOS's logo (Simple Icons, CC0): the top bar's Apple-logo item and Settings' About
/// page (Apple Look step 20: its second user moved it here from the shell's assets).
pub const CACHYOS: &[u8] = include_bytes!("../assets/si-cachyos.svg");

/// A one-colour icon (Boxicons, our logo): its shape, filled with `colour`.
pub fn svg(data: &[u8], size: u32, colour: Color) -> image::Handle {
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).expect("bundled icon");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("icon size");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // The colour's own alpha too: a greyed picture is `on_surface` at 0.38 (`Colours::greyed`).
    // Dropped until 2026-12-06, every greyed picture button drew its picture at full
    // strength over its greyed face, so it looked pressable (his find, Scribe step 3).
    let [r, g, b, a] = colour.into_rgba8();
    let pixels: Vec<u8> = pixmap.pixels().iter().flat_map(|p| [r, g, b, (u16::from(p.alpha()) * u16::from(a) / 255) as u8]).collect();
    image::Handle::from_rgba(size, size, pixels)
}

/// A one-colour icon as a path in its own units (Boxicons: 24 across), the box round its
/// ink and whether its holes are cut even-odd: for a part that draws it at any size or turn
/// (the File Explorer's watch face, Side List Look), where a picture blurs when scaled or
/// turned.
pub struct Outline {
    pub path: iced::widget::canvas::Path,
    pub ink: iced::Rectangle,
    pub even_odd: bool,
}

pub fn outline(data: &[u8]) -> Outline {
    use iced::Point;
    use tiny_skia::PathSegment;
    fn walk(g: &usvg::Group, out: &mut Vec<(tiny_skia::Path, bool)>) {
        for n in g.children() {
            match n {
                usvg::Node::Group(g) => walk(g, out),
                usvg::Node::Path(p) => {
                    let even_odd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
                    if let Some(d) = p.data().clone().transform(p.abs_transform()) {
                        out.push((d, even_odd));
                    }
                }
                _ => {}
            }
        }
    }
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).expect("bundled icon");
    let mut parts = Vec::new();
    walk(tree.root(), &mut parts);
    let ink = parts.iter().filter_map(|(d, _)| d.compute_tight_bounds()).reduce(|a, b| {
        let (l, t) = (a.left().min(b.left()), a.top().min(b.top()));
        tiny_skia::Rect::from_ltrb(l, t, a.right().max(b.right()), a.bottom().max(b.bottom())).unwrap_or(a)
    });
    let ink = ink.map_or(iced::Rectangle::default(), |r| iced::Rectangle::new(Point::new(r.left(), r.top()), iced::Size::new(r.width(), r.height())));
    let path = iced::widget::canvas::Path::new(|b| {
        for (d, _) in &parts {
            for s in d.segments() {
                match s {
                    PathSegment::MoveTo(p) => b.move_to(Point::new(p.x, p.y)),
                    PathSegment::LineTo(p) => b.line_to(Point::new(p.x, p.y)),
                    PathSegment::QuadTo(c, p) => b.quadratic_curve_to(Point::new(c.x, c.y), Point::new(p.x, p.y)),
                    PathSegment::CubicTo(c1, c2, p) => b.bezier_curve_to(Point::new(c1.x, c1.y), Point::new(c2.x, c2.y), Point::new(p.x, p.y)),
                    PathSegment::Close => b.close(),
                }
            }
        }
    });
    Outline { path, ink, even_odd: parts.iter().any(|(_, e)| *e) }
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
    /// Its drawing (`pic!`), for a part that draws it in its own colours (`tinted`).
    data: &'static [u8],
}

/// The pictures `Pair::tinted` drew: drawing, size, colour, picture.
type Tinted = Vec<(usize, u32, [u8; 4], image::Handle)>;
static TINTED: std::sync::Mutex<Tinted> = std::sync::Mutex::new(Vec::new());

impl Pair {
    pub fn new(data: &'static [u8], size: u32, plain: Color, lit: Color) -> Self {
        Self { plain: svg(data, size, plain), lit: svg(data, size, lit), data }
    }

    /// `new`, its two pictures drawn once and kept (`tinted`'s store): for a part that
    /// makes its pair in `view` (the search box's clear button).
    pub fn kept(data: &'static [u8], size: u32, plain: Color, lit: Color) -> Self {
        Self { plain: kept(data, size, plain), lit: kept(data, size, lit), data }
    }

    pub fn get(&self, lit: bool) -> image::Handle {
        if lit { self.lit.clone() } else { self.plain.clone() }
    }

    /// The picture at `size` in `colour`: a part's own colours, not the app's (a drop
    /// menu's Material picture colours, `drop`). Drawn once and kept, as the drawing is
    /// the app's own, never freed (`pic!`).
    pub fn tinted(&self, size: u32, colour: Color) -> image::Handle {
        kept(self.data, size, colour)
    }

    /// Its drawing (`pic!`), for a part that draws it its own way (`outline`).
    pub fn data(&self) -> &'static [u8] {
        self.data
    }
}

/// `data` at `size` in `colour`, drawn once and kept.
fn kept(data: &'static [u8], size: u32, colour: Color) -> image::Handle {
    let key = (data.as_ptr() as usize, size, colour.into_rgba8());
    let mut kept = TINTED.lock().unwrap();
    if let Some((.., handle)) = kept.iter().find(|(d, s, c, _)| (*d, *s, *c) == key) {
        return handle.clone();
    }
    // A new colour set each time the theme changes: the old ones go.
    if kept.len() >= 256 {
        kept.clear();
    }
    let handle = svg(data, size, colour);
    kept.push((key.0, key.1, key.2, handle.clone()));
    handle
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_keeps_its_colours_alpha() {
        // A greyed picture (`Colours::greyed`'s ink, 0.38): the drawn square no stronger.
        let square = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#;
        let greyed = iced::Color { a: crate::style::DISABLED, ..iced::Color::WHITE };
        let iced::advanced::image::Handle::Rgba { pixels, .. } = super::svg(square, 4, greyed) else { panic!("drawn") };
        assert_eq!(pixels[..4], [255, 255, 255, (crate::style::DISABLED * 255.0).round() as u8]);
    }
}
