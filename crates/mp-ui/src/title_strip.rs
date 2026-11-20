//! A pop-up's wall and title strip (Pop-up Title Strips, his ask 2026-11-12: "have it so
//! when the user hovers over the music panel that the windows title strip shows around
//! it (do the same to literally every pop-up window"): the windows' own, as our niri
//! draws them (`~/Code/niri` `src/layout/title_strip.rs`, the rulebook's Windows row),
//! round a pop-up's card. The wall is niri's window border (`wall`, read from its config
//! as `shape::corner_radius` reads the corner); inside it on top the strip, `STRIP`
//! tall, holding the pop-up's name `STRIP_NAME_PAD` from the wall and cut as far before
//! the close square, which sits `STRIP_EDGE` from the strip's end (a floating window's:
//! close only, his pick). Up and down, the name and the square sit centred in the band
//! the wall and strip make (one colour), as our niri draws them (his ask 2026-11-15: the
//! same space above and below the name and the squares).
//!
//! Focused (the pop-up holds the keyboard, as niri tells it): wall and strip `ink`, the
//! name `ground`; otherwise wall and strip `frame`, the name `faint`. The square
//! `side_tile`, no picture and no hover, as the windows'. Only the
//! square acts, on a release on it (his pick); a drag or double-click does nothing.
//!
//! A card that draws itself (the shell's pop-up box, the music box) draws its own
//! colour and shadow, then this over it (`draw`), lays its insides in `inner` and hears
//! the square at `close_at`, the one place for drawing and pressing it. In an element
//! tree (the capture pop-up) `framed` is the same round a card.

use std::sync::OnceLock;

use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::alignment::Vertical;
use iced::widget::{container, mouse_area, row, space, stack, text as label};
use iced::{Alignment, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size};

use crate::MEDIUM;
use crate::colours::Colours;
use crate::style::{BAR_TEXT, LINE_TIGHT, STRIP, STRIP_EDGE, STRIP_NAME_PAD, STRIP_SQUARE};

/// The wall: niri's window border width (its config's first `border` block), read once.
pub fn wall() -> f32 {
    static WALL: OnceLock<f32> = OnceLock::new();
    *WALL.get_or_init(|| std::fs::read_to_string(crate::colours::config_dir().join("niri/config.kdl")).map_or(0.0, |file| border_width(&file)))
}

/// The first `border { }` block's `width`; none, or `off` in it, = no wall.
fn border_width(file: &str) -> f32 {
    let block = file.lines().map(str::trim).skip_while(|l| *l != "border {").skip(1).take_while(|l| *l != "}");
    let mut width = 0.0;
    for l in block {
        if l == "off" {
            return 0.0;
        }
        if let Some(w) = l.strip_prefix("width ") {
            width = w.trim().parse().unwrap_or(0.0);
        }
    }
    width
}

/// The wall, the strip and the name's colours: `ink` with a `ground` name while it
/// holds the keys, else the top bar's `frame` with a `faint` one.
fn tones(focused: bool, c: &Colours) -> [Color; 3] {
    if focused { [c.ink, c.ink, c.ground] } else { [c.frame, c.frame, c.faint] }
}

/// What the strip adds over a card's insides beside the wall (which runs round all
/// four sides).
pub fn top() -> f32 {
    wall() + STRIP
}

/// The least card width that shows a name `name_w` wide whole: the walls, the name and
/// its pads, the square and its edge.
pub fn least(name_w: f32) -> f32 {
    2.0 * wall() + 2.0 * STRIP_NAME_PAD + name_w + STRIP_SQUARE + STRIP_EDGE
}

/// The card's insides, inside the wall and under the strip.
pub fn inner(card: Rectangle) -> Rectangle {
    let w = wall();
    Rectangle { x: card.x + w, y: card.y + top(), width: (card.width - 2.0 * w).max(0.0), height: (card.height - top() - w).max(0.0) }
}

/// The card round insides `inside` big.
pub fn outer(inside: Size) -> Size {
    Size::new(inside.width + 2.0 * wall(), inside.height + top() + wall())
}

/// The close square in the card.
pub fn close_at(card: Rectangle) -> Rectangle {
    let w = wall();
    Rectangle { x: card.x + card.width - w - STRIP_EDGE - STRIP_SQUARE, y: card.y + (top() - STRIP_SQUARE) / 2.0, width: STRIP_SQUARE, height: STRIP_SQUARE }
}

/// The wall, the strip, its name and the square, over a card already drawn in its own
/// colour (left showing inside the wall).
pub fn draw(renderer: &mut Renderer, card: Rectangle, name: &str, focused: bool, c: &Colours) {
    let [wall_c, strip_c, name_c] = tones(focused, c);
    let w = wall();
    let mut fill = |bounds: Rectangle, colour: Color| renderer.fill_quad(renderer::Quad { bounds, ..Default::default() }, colour);
    let side = (card.height - 2.0 * w).max(0.0);
    fill(Rectangle { height: w, ..card }, wall_c);
    fill(Rectangle { y: card.y + card.height - w, height: w, ..card }, wall_c);
    fill(Rectangle { y: card.y + w, width: w, height: side, ..card }, wall_c);
    fill(Rectangle { x: card.x + card.width - w, y: card.y + w, width: w, height: side }, wall_c);
    let strip = Rectangle { x: card.x + w, y: card.y + w, width: (card.width - 2.0 * w).max(0.0), height: STRIP.min(side) };
    fill(strip, strip_c);
    let square = close_at(card);
    fill(square, c.side_tile);
    let room = Rectangle { x: strip.x + STRIP_NAME_PAD, width: (square.x - STRIP_NAME_PAD - strip.x - STRIP_NAME_PAD).max(0.0), ..strip };
    let words = text::Text {
        content: name.to_string(),
        bounds: room.size(),
        size: BAR_TEXT.into(),
        line_height: LINE_TIGHT.into(),
        font: MEDIUM,
        align_x: text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    };
    renderer.fill_text(words, Point::new(room.x, card.y + top() / 2.0), name_c, room);
}

/// `draw` in an element tree, round `card`: `close` on a release on the square.
pub fn framed<'a, Message: Clone + 'a>(card: impl Into<Element<'a, Message>>, name: &'a str, focused: bool, close: Message, c: &Colours) -> Element<'a, Message> {
    let [wall_c, strip_c, name_c] = tones(focused, c);
    let raised = c.side_tile;
    let w = wall();
    // The card under the strip sets the size (a stack's first child); the strip lies
    // over its top, as wide.
    let base = container(card).padding(Padding { top: top(), right: w, bottom: w, left: w }).style(move |_| container::background(wall_c));
    let square = mouse_area(container(space()).width(STRIP_SQUARE).height(STRIP_SQUARE).style(move |_| container::background(raised))).on_release(close);
    let name = label(name).size(BAR_TEXT).font(MEDIUM).line_height(LINE_TIGHT).color(name_c).wrapping(text::Wrapping::None);
    // A bottom pad as thick as the wall above: the row centres in the wall + strip band.
    let strip = container(row![name, space::horizontal(), square].align_y(Alignment::Center).padding(Padding { left: STRIP_NAME_PAD, right: STRIP_EDGE, bottom: w, top: 0.0 }))
        .width(Length::Fill)
        .height(STRIP)
        .style(move |_| container::background(strip_c));
    stack![base, container(strip).padding(Padding { top: w, right: w, left: w, bottom: 0.0 })].into()
}

#[cfg(test)]
mod tests {
    use super::border_width;

    #[test]
    fn reads_the_first_border_blocks_width() {
        let file = "layout {\n    focus-ring {\n        off\n    }\n    border {\n        width 6\n    }\n    shadow {\n        on\n    }\n}\n";
        assert_eq!(border_width(file), 6.0);
        assert_eq!(border_width("layout {\n    border {\n        off\n        width 4\n    }\n}\n"), 0.0);
        assert_eq!(border_width("layout {\n}\n"), 0.0);
    }
}
