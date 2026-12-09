//! The one pop-up box: Material's dialog (the Material Sheet's Dialogs rows,
//! `DialogTokens`; the room round its parts from Compose's `AlertDialog.kt` at the
//! sheet's pinned commit; Material Look step 6, his picks 2026-12-01: the website's
//! sizes, not Compose's mouse ones, and as wide as its words). A `surface_container_high`
//! card, corners 28, raised to level 3, `PAD` in: a headline, its words, what it's about
//! (a text box, a tick), its choices at the bottom right; as wide as the widest of them,
//! `LEAST` to `MOST`. `bare` holds only what it's given, `BARE_PAD` in, as wide as it
//! (his pick after a page of both: the no-title boxes keep their room).
//! `over` centres it on the window under Material's scrim (a click off it closes it);
//! `over_at` hangs it a given way down instead (Obsidian's prompt, whose top stays put
//! as its list grows and shrinks); `under` hangs it below a spot with no scrim (GNOME
//! Files' rename box under the file).

use iced::widget::{column, container, float, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels, Point, Vector};

use crate::REGULAR;
use crate::colours::Colours;
use crate::style::{BODY_MEDIUM, CORNER_EXTRA_LARGE, CORNER_FULL, CORNER_SMALL, HEADLINE_SMALL, LABEL_LARGE, SCRIM, SPACE_50, SPACE_100, SPACE_150, SPACE_200, SPACE_300};
use crate::{elevation, press};

/// Round a box's parts: Compose's `dialogPadding` (with a finger; 20 with a mouse).
pub const PAD: f32 = SPACE_300;
/// A box's narrowest and widest: Compose's `DialogMinWidth` / `DialogMaxWidth`.
pub const LEAST: f32 = 280.0;
pub const MOST: f32 = 560.0;
/// Round a `bare` box's parts (his pick 2026-12-01: the share card, Notes' picture
/// picker and the browser's address box keep 12).
pub const BARE_PAD: f32 = SPACE_150;
/// A choice's height: Material's small button (`ButtonSmallTokens.ContainerHeight`).
pub const BUTTON: f32 = 40.0;
/// Under the headline, and between the words and what the box is about (`TitlePadding`).
const PARTS_GAP: f32 = SPACE_200;
/// Over the choices (`textPadding`, with a finger; 16 with a mouse).
const CHOICES_GAP: f32 = SPACE_300;

/// A pill button: `inside` on `face`, `high` tall, `pad` each side, the hover patch
/// of its own `words` colour (the calendar's details). Always pressable: it can't grey
/// what it is handed, so a picture button that can be out of reach is a bar's
/// (`bar::picture`), which greys as every part does (`Colours::greyed`, his rule 2026-12-05: one
/// greyed look on the desktop; till then this faded its face alone).
pub fn press<'a, Message: Clone + 'a>(inside: impl Into<Element<'a, Message>>, high: f32, pad: f32, face: Color, words: Color, on: Message) -> Element<'a, Message> {
    pill(inside, high, pad, face, words, Some(on))
}

/// Material's button shape (Material Look step 9, his pick 2026-12-01; corners 16 before):
/// fully round, squeezing to 8 while held (`ButtonSmallTokens.PressedContainerShape`,
/// `IconButtonSmallTokens` the same), on `press::button`.
fn pill<'a, Message: Clone + 'a>(inside: impl Into<Element<'a, Message>>, high: f32, pad: f32, face: Color, words: Color, on: Option<Message>) -> Element<'a, Message> {
    let look = press::Look { face, words, rest: [CORNER_FULL; 4], held: Some([CORNER_SMALL; 4]) };
    press::button(inside, look, on).width(press::Width::Shrink).height(high).padding(Padding { left: pad, right: pad, ..Padding::ZERO }).into()
}

/// Which of Material's buttons a choice is, each its face and words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The box's main choice: `FilledButton`, `primary` / `on_primary`.
    Filled,
    /// A choice beside it: `FilledTonalButton`, `secondary_container` / `on_secondary_container`.
    Tonal,
    /// Cancel: Material's `TextButton`, no face, its words `on_surface` (Material's are
    /// `primary`; his rule 2026-12-01: words are never accent, only a face is).
    Text,
    /// A choice that loses something (Delete): a filled button in `error` / `on_error`.
    Danger,
}

/// A box's choice: Material's small button (`ButtonSmallTokens`: 40 tall, fully round,
/// label large, 16 each side; a text button 12, `TextButtonHorizontalPadding`). No `on`:
/// Material's disabled button (`on_surface` face at 0.1, words at 0.38; a text button no face).
pub fn choice<'a, Message: Clone + 'a>(words: &'a str, kind: Kind, on: Option<Message>, c: &Colours) -> Element<'a, Message> {
    let (face, ink) = look(kind, on.is_some(), c);
    let pad = if kind == Kind::Text { SPACE_150 } else { SPACE_200 };
    // One line always: Pick a Page broke in two beside the right panel's toggles (2026-12-05).
    let label = text(words).size(LABEL_LARGE.size).font(LABEL_LARGE.font()).line_height(Pixels(LABEL_LARGE.line)).color(ink).wrapping(text::Wrapping::None);
    pill(label, BUTTON, pad, face, ink, on)
}

/// A choice's face and words, `live` or greyed.
fn look(kind: Kind, live: bool, c: &Colours) -> (Color, Color) {
    match (kind, live) {
        (Kind::Filled, true) => (c.primary, c.on_primary),
        (Kind::Tonal, true) => (c.secondary_container, c.on_secondary_container),
        (Kind::Text, true) => (Color::TRANSPARENT, c.on_surface),
        (Kind::Danger, true) => (c.error, c.on_error),
        (Kind::Text, false) => (Color::TRANSPARENT, c.greyed().1),
        (_, false) => c.greyed(),
    }
}

/// The card: headline, words, what it's about, the choices at the right. No choices: a
/// box that only tells, closed by a click off it or Esc (a button that only closes is an
/// X, and boxes have none).
pub fn card<'a, Message: Clone + 'a>(title: impl text::IntoFragment<'a>, words: Option<String>, inside: Option<Element<'a, Message>>, choices: Vec<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    // Material's narrowest, holding no height.
    let mut head: Vec<Element<'a, Message>> = vec![space().width(LEAST - 2.0 * PAD).into()];
    // Material's sizes, the desktop's Medium over the role's regular weight (his call 2026-12-04).
    head.push(text(title).size(HEADLINE_SMALL.size).font(REGULAR).line_height(Pixels(HEADLINE_SMALL.line)).color(c.on_surface).into());
    let words = words.map(|w| text(w).size(BODY_MEDIUM.size).font(REGULAR).line_height(Pixels(BODY_MEDIUM.line)).color(c.on_surface_variant).into());
    for part in words.into_iter().chain(inside) {
        head.push(space().height(PARTS_GAP).into());
        head.push(part);
    }
    let mut parts: Vec<Element<'a, Message>> = vec![column(head).into()];
    if !choices.is_empty() {
        parts.push(space().height(CHOICES_GAP).into());
        parts.push(row(choices).spacing(SPACE_100).into());
    }
    // Both counted in its width, so the choices stay whole and lie at its right.
    // shortcut: choices wider than the words would push the words right too; none are
    // (four choices sit under Files' clash words, wider still), a measuring layout if one is.
    raised(column(parts).align_x(Alignment::End).padding(PAD).max_width(MOST), c)
}

/// The card holding only `inside`, no title, as wide as it (the share card, Notes'
/// picture picker, the browser's address box).
pub fn bare<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    raised(container(inside).padding(BARE_PAD), c)
}

/// The card round `inside`, `PAD` in, no headline: a box laying out its own (the
/// calendar's time box: Compose's `TimePickerDialog`, a label-medium title).
pub fn plain<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    raised(container(inside).padding(PAD), c)
}

/// A card's face (Material's dialog, `DialogTokens.ContainerColor`): what a part in a
/// card cuts out against (`field::boxed`'s label).
pub fn ground(c: &Colours) -> Color {
    c.surface_container_high
}

/// A card on Material's dialog face (`DialogTokens.ContainerColor`), corners and level.
fn raised<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: Colours) -> Element<'a, Message> {
    elevation::raised(inside, ground(&c), CORNER_EXTRA_LARGE, elevation::DIALOG)
}

/// The card centred over the window under the scrim; a click off it is `close`.
pub fn over<'a, Message: Clone + 'a>(card: Element<'a, Message>, close: Message, c: &Colours) -> Element<'a, Message> {
    scrim(container(opaque(card)).center(Length::Fill), close, c)
}

/// `over`, the card's top `top` down the window, centred across (Notes' picture
/// picker: Obsidian's prompt sits 15% down, `top: calc((100vh - 70vh) / 2)`).
pub fn over_at<'a, Message: Clone + 'a>(card: Element<'a, Message>, top: f32, close: Message, c: &Colours) -> Element<'a, Message> {
    scrim(container(opaque(card)).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).padding(Padding { top, ..Padding::ZERO }), close, c)
}

/// Material's scrim (`ScrimTokens`: `scrim` at 0.32) round the placed card; a click off
/// it is `close`.
fn scrim<'a, Message: Clone + 'a>(placed: container::Container<'a, Message>, close: Message, c: &Colours) -> Element<'a, Message> {
    let shade = c.scrim.scale_alpha(SCRIM);
    opaque(mouse_area(placed.style(move |_| container::background(shade))).on_press(close))
}

/// The card hung a gap below `at` (its top centre), or above `above` when there's no
/// room below, kept inside the window; a click off it is `close`. Placed by its own
/// measured size (iced's `float`), as wide and tall as its words make it. A float draws on
/// iced's overlay: on a surface that draws no overlays (the shell's popout sheets, the right
/// panel's included) the card is never seen while its click-off layer still takes clicks
/// (Scribe's Type a Group, 2026-12-06); there use `over` in the part's own tree.
pub fn under<'a, Message: Clone + 'a>(card: Element<'a, Message>, at: Point, above: f32, close: Message) -> Element<'a, Message> {
    let placed = float(opaque(card)).translate(move |card, window| {
        let (left, top) = (window.x + SPACE_100, window.y + SPACE_100);
        let x = (at.x - card.width / 2.0).clamp(left, (window.x + window.width - card.width - SPACE_100).max(left));
        let below = at.y + SPACE_50;
        let y = if below + card.height + SPACE_100 <= window.y + window.height { below } else { (above - SPACE_50 - card.height).max(top) };
        Vector::new(x - card.x, y - card.y)
    });
    stack![opaque(mouse_area(space().width(Length::Fill).height(Length::Fill)).on_press(close)), placed].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours() -> Colours {
        crate::colours::distinct()
    }

    #[test]
    fn each_choice_takes_its_material_pair_and_greys_as_material_does() {
        let c = colours();
        assert_eq!(look(Kind::Filled, true, &c), (c.primary, c.on_primary));
        assert_eq!(look(Kind::Tonal, true, &c), (c.secondary_container, c.on_secondary_container));
        assert_eq!(look(Kind::Text, true, &c), (Color::TRANSPARENT, c.on_surface), "Cancel: no face, never accent words");
        assert_eq!(look(Kind::Danger, true, &c), (c.error, c.on_error));
        let grey = (c.on_surface.scale_alpha(0.1), c.on_surface.scale_alpha(0.38));
        for kind in [Kind::Filled, Kind::Tonal, Kind::Danger] {
            assert_eq!(look(kind, false, &c), grey, "{kind:?} greyed");
        }
        assert_eq!(look(Kind::Text, false, &c), (Color::TRANSPARENT, grey.1));
    }
}
