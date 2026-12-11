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
//! Its choices are Apple's push buttons since Apple Look step 4 (his pick 2026-12-09,
//! every app at once); the card stays Material's till its own step.

use iced::advanced::text::Renderer as _;
use iced::advanced::{Renderer as _, renderer};
use iced::widget::{column, container, float, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels, Point, Rectangle, Renderer, Shadow, Size, Vector, border};

use crate::REGULAR;
use crate::colours::{Colours, apple};
use crate::style::apple::size;
use crate::style::{BODY_MEDIUM, CORNER_EXTRA_LARGE, CORNER_FULL, CORNER_SMALL, HEADLINE_SMALL, SCRIM, SPACE_50, SPACE_100, SPACE_150, SPACE_200, SPACE_300};
use crate::{elevation, press};

/// Round a box's parts: Compose's `dialogPadding` (with a finger; 20 with a mouse).
pub const PAD: f32 = SPACE_300;
/// A box's narrowest and widest: Compose's `DialogMinWidth` / `DialogMaxWidth`.
pub const LEAST: f32 = 280.0;
pub const MOST: f32 = 560.0;
/// Round a `bare` box's parts (his pick 2026-12-01: the share card, Notes' picture
/// picker and the browser's address box keep 12).
pub const BARE_PAD: f32 = SPACE_150;
/// A picture button's height (`press`; the calendar's details, Scribe's record row):
/// Material's small button (`ButtonSmallTokens.ContainerHeight`).
pub const BUTTON: f32 = 40.0;
/// A choice: Apple's push button (the macOS 27 kit's `Buttons`, Apple Look step 15): `PUSH`
/// tall, corners `PUSH_CORNER`, its words Apple's Body `PUSH_IN` in from each end, all the
/// shared size list's (macOS 15's 22 / 5 / 7 before).
pub const PUSH: f32 = size::HEIGHT;
const PUSH_CORNER: f32 = size::RADIUS;
pub const PUSH_IN: f32 = size::BUTTON_PAD;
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

/// Which push button a choice is, each its face and words. Apple has two faces: the
/// accent one (the box's main choice) and the plain one; a choice that loses something
/// takes the plain face with red words (AppKit's destructive button).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The box's main choice: `.Primary`, `primary` / `on_primary`.
    Filled,
    /// A choice beside it: `.Secondary`, `surface_bright` (the segmented control's slip)
    /// with label-grey words.
    Tonal,
    /// Cancel: the same `.Secondary` (Apple has no faceless choice).
    Text,
    /// A choice that loses something (Delete): `.Secondary` with `error` words.
    Danger,
}

/// A box's choice: Apple's push button, its words on one line. The plain face lifted by
/// the kit's two shadows (the switch knob's); the accent face plain (its kit shadows are
/// white glows). No hover or press look (the kit has none): the press button only takes
/// the click. No `on`: the one greyed look (`Colours::greyed`), unlifted.
pub fn choice<'a, Message: Clone + 'a>(words: &'a str, kind: Kind, on: Option<Message>, c: &Colours) -> Element<'a, Message> {
    let (face, ink) = look(kind, on.is_some(), c);
    let lifted = on.is_some() && kind != Kind::Filled;
    let style = crate::style::apple::BODY;
    // One line always: Pick a Page broke in two beside the right panel's toggles (2026-12-05).
    let label = text(words).size(style.size).font(style.font()).line_height(Pixels(style.line)).color(ink).wrapping(text::Wrapping::None);
    let clear = press::Look { face: Color::TRANSPARENT, words: Color::TRANSPARENT, rest: [PUSH_CORNER; 4], held: None };
    let button: Element<'a, Message> = press::button(label, clear, on).width(press::Width::Shrink).height(PUSH).padding(Padding { left: PUSH_IN, right: PUSH_IN, ..Padding::ZERO }).into();
    // One plate per shadow (a container draws one), the face over itself.
    let plate = move |inside: Element<'a, Message>, shadow: Shadow| -> Element<'a, Message> {
        container(inside).style(move |_| container::Style { background: Some(face.into()), border: border::rounded(PUSH_CORNER), shadow, ..Default::default() }).into()
    };
    let shadows: &[(f32, f32, f32)] = if lifted { &crate::switch::KNOB_SHADOWS } else { &[] };
    shadows.iter().fold(plate(button, Shadow::default()), |inside, &(y, blur, strength)| plate(inside, Shadow { color: Color::BLACK.scale_alpha(strength), offset: Vector::new(0.0, y), blur_radius: blur }))
}

/// A choice's width as `paint_choice` draws it: its words in Body, `PUSH_IN` each side.
pub fn choice_width(words: &str) -> f32 {
    let style = crate::style::apple::BODY;
    (crate::words::width_in(words, style.size, style.font()) + 2.0 * PUSH_IN).ceil()
}

/// A choice painted by hand at `b` (`PUSH` tall; the strip's notices, which draw
/// themselves): `choice`'s face, shadows and words, faded by `alpha`, the words cut to
/// fit.
pub fn paint_choice(renderer: &mut Renderer, b: Rectangle, words: &str, kind: Kind, alpha: f32, clip: Rectangle, c: &Colours) {
    let (face, ink) = look(kind, true, c);
    if kind == Kind::Filled {
        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(PUSH_CORNER), ..Default::default() }, face.scale_alpha(alpha));
    } else {
        crate::switch::lifted(renderer, b, PUSH_CORNER, face, alpha);
    }
    let style = crate::style::apple::BODY;
    let wide = |s: &str| crate::words::width_in(s, style.size, style.font());
    let room = b.width - 2.0 * PUSH_IN;
    let shown = crate::words::fit(words, room, wide);
    let w = wide(&shown);
    let t = crate::words::styled(&shown, style, room, false);
    let t =
        iced::advanced::text::Text { content: shown.clone(), bounds: Size::new(room, style.line), size: t.size, line_height: t.line_height, font: t.font, align_x: t.align_x, align_y: t.align_y, shaping: t.shaping, wrapping: t.wrapping };
    renderer.fill_text(t, Point::new((b.x + (b.width - w) / 2.0).round(), b.center_y()), ink.scale_alpha(alpha), clip);
}

/// A choice's face and words, `live` or greyed.
fn look(kind: Kind, live: bool, c: &Colours) -> (Color, Color) {
    match (kind, live) {
        (_, false) => c.greyed(),
        (Kind::Filled, true) => (c.primary, c.on_primary),
        (Kind::Tonal | Kind::Text, true) => (c.surface_bright, c.grey(apple::LABEL)),
        (Kind::Danger, true) => (c.surface_bright, c.error),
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
    fn each_choice_takes_its_apple_face_and_greys_the_one_way() {
        let c = colours();
        assert_eq!(look(Kind::Filled, true, &c), (c.primary, c.on_primary));
        let plain = (c.surface_bright, c.grey(apple::LABEL));
        assert_eq!(look(Kind::Tonal, true, &c), plain);
        assert_eq!(look(Kind::Text, true, &c), plain, "Cancel: Apple's plain push button, never accent words");
        assert_eq!(look(Kind::Danger, true, &c), (c.surface_bright, c.error));
        for kind in [Kind::Filled, Kind::Tonal, Kind::Text, Kind::Danger] {
            assert_eq!(look(kind, false, &c), c.greyed(), "{kind:?} greyed");
        }
    }
}
