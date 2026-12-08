//! Settings' side list rows (Caelestia's `modules/nexus/navpane/NavLocations.qml` @0e6da61,
//! his ask 2026-11-22; the Material Sheet's navigation rail row), shared since the browser's
//! tab card took them (his ask 2026-12-08): a row each, `BETWEEN` apart,
//! `surface_container_high`, joined (one group: the ends `CORNER_EXTRA_LARGE`,
//! `CORNER_EXTRA_SMALL` between), the picked one `primary` and round all over (32; his ask
//! 2026-12-08, it was `secondary_container`); held, each eases to 12. In a row, 16 in: a
//! circle as tall as two lines of words and 1 over each end, `secondary_container` on every
//! row, the pick's too (his pick: a site's logo keeps a calm ground), holding the picture;
//! then 12 on, the name over a second line (Settings: the page's note; the browser: a tab's
//! numbers). A row with no second line (his ask: the browser's asleep tabs) has 8 over and
//! under instead of 16 and the same circle, so the pictures line up down a list of both.
//! `bare`: the same rows with no face at all (his tries 2026-12-08, the browser's tabs): the
//! pick's circle `primary` instead (the watch face's lit tool; Material's rail marks the pick
//! behind its icon), the words as any row's (his rule: never accent words).

use iced::widget::{Column, Text, column, container, text};
use iced::{Alignment, Color, Element, Length, Padding, border};

use crate::colours::Colours;
use crate::press::{self, Look, Press};
use crate::style::{BODY, CORNER_EXTRA_LARGE_INCREASED, CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_MEDIUM, LINE_TIGHT, SMALL, SPACE_50, SPACE_100, SPACE_150, SPACE_200};

/// Between two rows.
pub const BETWEEN: f32 = SPACE_50;

/// The picture's circle: two lines of words and 1 over each end.
pub fn circle() -> f32 {
    (BODY * LINE_TIGHT + SMALL * LINE_TIGHT).ceil() + 2.0
}

/// A row's widest second line, `width` wide, makes it this wide (its pads, circle and gap).
pub fn width_for(width: f32) -> f32 {
    SPACE_200 + circle() + SPACE_150 + width + SPACE_200
}

/// The words' colours, the name's then the second line's: on the pick both `on_primary`
/// (Material has one ink on `primary`; the grey one is unreadable there).
pub fn ink(lit: bool, c: &Colours) -> (Color, Color) {
    if lit { (c.on_primary, c.on_primary) } else { (c.on_surface, c.on_surface_variant) }
}

/// The picture's ink on its circle; `lit`: a bare row's picked circle (`primary`).
pub fn picture_ink(lit: bool, c: &Colours) -> Color {
    if lit { c.on_primary } else { c.on_surface }
}

/// A row's name, on one line (cut at the row's end).
pub fn name<'a>(words: impl text::IntoFragment<'a>, lit: bool, c: &Colours) -> Text<'a> {
    text(words).size(BODY).line_height(LINE_TIGHT).color(ink(lit, c).0).wrapping(text::Wrapping::None)
}

/// A row's second line's words.
pub fn note<'a>(words: impl text::IntoFragment<'a>, lit: bool, c: &Colours) -> Text<'a> {
    text(words).size(SMALL).line_height(LINE_TIGHT).color(ink(lit, c).1)
}

/// Row `i` of `n`: `picture` in the circle, `top` over `second` (none: the one-line row),
/// `lit` the pick, `on` its press.
#[allow(clippy::too_many_arguments)]
pub fn row<'a, M: 'a>(picture: impl Into<Element<'a, M>>, top: impl Into<Element<'a, M>>, second: Option<Element<'a, M>>, i: usize, n: usize, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    made(picture, top, second, lit, on, c, Some(press::joined(i, n, CORNER_EXTRA_SMALL)))
}

/// A row bare on the frame (his tries 2026-12-08, the browser's tabs): no face, the pick's
/// circle `primary`; every row round, so the hover and press layers are round too. Its words
/// take `ink(false, ..)` and a letter in the pick's circle `picture_ink(true, ..)`.
pub fn bare<'a, M: 'a>(picture: impl Into<Element<'a, M>>, top: impl Into<Element<'a, M>>, second: Option<Element<'a, M>>, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    made(picture, top, second, lit, on, c, None)
}

/// A row; `joined`: its corners in the group (none: bare, no face).
fn made<'a, M: 'a>(picture: impl Into<Element<'a, M>>, top: impl Into<Element<'a, M>>, second: Option<Element<'a, M>>, lit: bool, on: Option<M>, c: &Colours, joined: Option<[f32; 4]>) -> Press<'a, M> {
    let ground = if lit && joined.is_none() { c.primary } else { c.secondary_container };
    let dot = container(picture).center(circle()).style(move |_| container::Style { background: Some(ground.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
    let one = second.is_none();
    let words: Column<'a, M> = match second {
        Some(s) => column![top.into(), s],
        None => column![top.into()],
    };
    let inside = iced::widget::row![dot, container(words).width(Length::Fill).clip(true)].spacing(SPACE_150).align_y(Alignment::Center).width(Length::Fill);
    let rest = joined.filter(|_| !lit).unwrap_or([CORNER_EXTRA_LARGE_INCREASED; 4]);
    let (face, words) = match joined {
        None => (Color::TRANSPARENT, ink(false, c).0),
        Some(_) if lit => (c.primary, ink(true, c).0),
        Some(_) => (c.surface_container_high, ink(false, c).0),
    };
    let look = Look { face, words, rest, held: Some([CORNER_MEDIUM; 4]) };
    let tall = if one { SPACE_100 } else { SPACE_200 };
    press::button(inside, look, on).padding(Padding { top: tall, bottom: tall, left: SPACE_200, right: SPACE_200 })
}
