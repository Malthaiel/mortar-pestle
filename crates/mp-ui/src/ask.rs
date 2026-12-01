//! The one pop-up box (File Explorer plan step 2): Discord's "Delete Message" window
//! (his pick 2026-11-01). A `ground` card `WIDTH` wide (`bare`: no title, as wide as what it holds): a title, its words, what it's
//! about (a look at a message, a text box), and its buttons at the bottom right.
//! `over` centres it on the window faded to the frame colour (a click off it
//! closes it); `over_at` hangs it a given way down instead (Obsidian's prompt, whose
//! top stays put as its list grows and shrinks); `under` hangs it below a spot with
//! nothing faded (GNOME Files' rename box under the file).

use iced::widget::{button, column, container, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Padding, Point, Size, border};

use crate::colours::Colours;
use crate::elevation;
use crate::style::{BODY, CONTROL, DISABLED, FADED, SPACE_50, SPACE_100, SPACE_150, HOVER, LINE, LINE_TIGHT, PRESS, CORNER_LARGE, CORNER_EXTRA_LARGE, TITLE};

pub const WIDTH: f32 = 440.0;

/// A pill button: `inside` on `face`, `high` tall, `pad` each side, the hover patch
/// of its own `words` colour (Chat's buttons and reactions, the boxes' choices). No
/// `on`: it can't be used, so it is still and its face greyed (`DISABLED`, every app the
/// same: Default Components plan, pick 7).
pub fn press<'a, Message: Clone + 'a>(inside: impl Into<Element<'a, Message>>, high: f32, pad: f32, face: Color, words: Color, on: Option<Message>) -> Element<'a, Message> {
    let face = if on.is_some() { face } else { face.scale_alpha(DISABLED) };
    let pill = button(container(inside).center_y(Length::Fill)).height(high).padding(Padding { left: pad, right: pad, ..Padding::ZERO }).on_press_maybe(on).style(move |_, s| button::Style {
        background: match s {
            button::Status::Hovered => Some(words.scale_alpha(HOVER).into()),
            button::Status::Pressed => Some(words.scale_alpha(PRESS).into()),
            _ => None,
        },
        border: border::rounded(CORNER_LARGE),
        ..Default::default()
    });
    container(pill).style(move |_| container::Style { background: Some(face.into()), border: border::rounded(CORNER_LARGE), ..Default::default() }).into()
}

/// A box's choice: its words on `face` (clear for Cancel), control height.
pub fn choice<'a, Message: Clone + 'a>(words: &'a str, face: Color, colour: Color, on: Option<Message>) -> Element<'a, Message> {
    press(text(words).size(BODY).line_height(LINE_TIGHT).color(colour), CONTROL, SPACE_150, face, colour, on)
}

/// The card: title, words (muted), what it's about, the choices at the right. No
/// choices: a box that only tells, closed by a click off it or Esc (a button that
/// only closes is an X, and boxes have none).
pub fn card<'a, Message: Clone + 'a>(title: impl text::IntoFragment<'a>, words: Option<String>, inside: Option<Element<'a, Message>>, choices: Vec<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    let mut parts: Vec<Element<'a, Message>> = vec![text(title).size(TITLE).line_height(LINE_TIGHT).color(c.on_surface).into()];
    if let Some(w) = words {
        parts.push(text(w).size(BODY).line_height(LINE).color(c.on_surface_variant).into());
    }
    parts.extend(inside);
    if !choices.is_empty() {
        let mut line = vec![space().width(Length::Fill).into()];
        line.extend(choices);
        parts.push(row(line).spacing(SPACE_100).into());
    }
    raised(column(parts).spacing(SPACE_150).padding(SPACE_150).width(WIDTH), c)
}

/// The card holding only `inside`, no title, as wide as it (the shell's capture pop-ups:
/// a row of picture tiles, its settings page sliding in).
pub fn bare<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    raised(container(inside).padding(SPACE_150), c)
}

/// A card, `surface_container` (Search's popovers), raised to Material's dialog level
/// (every box, his pick 4 of the Default Components plan).
fn raised<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: Colours) -> Element<'a, Message> {
    elevation::raised(inside, c.surface_container, CORNER_EXTRA_LARGE, elevation::DIALOG)
}

/// The card centred over the window, faded to the frame colour; a click off it is `close`.
pub fn over<'a, Message: Clone + 'a>(card: Element<'a, Message>, close: Message, c: &Colours) -> Element<'a, Message> {
    faded(container(opaque(card)).center(Length::Fill), close, c)
}

/// `over`, the card's top `top` down the window, centred across (Notes' picture
/// picker: Obsidian's prompt sits 15% down, `top: calc((100vh - 70vh) / 2)`).
pub fn over_at<'a, Message: Clone + 'a>(card: Element<'a, Message>, top: f32, close: Message, c: &Colours) -> Element<'a, Message> {
    faded(container(opaque(card)).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).padding(Padding { top, ..Padding::ZERO }), close, c)
}

/// The window faded to the frame colour round the placed card; a click off it is `close`.
fn faded<'a, Message: Clone + 'a>(placed: container::Container<'a, Message>, close: Message, c: &Colours) -> Element<'a, Message> {
    let frame = c.surface;
    opaque(mouse_area(placed.style(move |_| container::background(frame.scale_alpha(1.0 - FADED)))).on_press(close))
}

/// The card hung a gap below `at` (its top centre), moved in to stay inside `window`
/// (`tall` its height, to go above `above` when there's no room below); a click off
/// it is `close`.
pub fn under<'a, Message: Clone + 'a>(card: Element<'a, Message>, at: Point, above: f32, tall: f32, window: Size, close: Message) -> Element<'a, Message> {
    let x = (at.x - WIDTH / 2.0).clamp(SPACE_100, (window.width - WIDTH - SPACE_100).max(SPACE_100));
    let below = at.y + SPACE_50;
    let y = if below + tall + SPACE_100 <= window.height { below } else { (above - SPACE_50 - tall).max(SPACE_100) };
    let placed = container(opaque(card)).padding(Padding { left: x, top: y, ..Padding::ZERO });
    stack![opaque(mouse_area(space().width(Length::Fill).height(Length::Fill)).on_press(close)), placed].into()
}
