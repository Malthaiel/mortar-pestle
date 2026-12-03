//! What shows where there is nothing to show: Boxicons' dino (the notices' cleared list,
//! Caelestia's) over the spot's words, or for an error Boxicons' alert circle (his asks
//! 2026-12-03, Material Look step 12: "when there are no results for anything ... use the
//! dino icon that the top right notifications uses"; "Errors get a different picture").
//! The picture takes `SHARE` of its room's shorter side, the room less the words ("make
//! them all a % of the area theyre in"): large in an empty folder, small in a small list.
//! Both `outline`, as the notices' words.
//!
//! `view` is the widget: a room with a height of its own takes all of it; in a scrolling
//! list (no height of its own) it lays out nothing tall and draws in the room the list
//! shows below its top, read off the list as drawn, so it never makes the list scroll.
//! Two rooms free mode can't use: a section with others under it in a scrolling page
//! (it would draw over them: give it a `container` of a height of its own, Settings'
//! wallpaper takes one tile row), and a list that shrinks to its rows in a card with a
//! max height (it gets none: put `view` in the card's column in the list's place, so it
//! takes the card's room under what is above it, Notes' picture picker).
//! A part that draws itself (the notices, the Start menu) takes `picture` + `draw`.

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};

use crate::colours::Colours;
use crate::style::{SPACE_150, TITLE};
use crate::{icon, words};

/// The picture's share of its room's shorter side: the notices' (the dino 80% of the
/// list's width since Caelestia's).
pub const SHARE: f32 = 0.8;
/// Between the picture and the words.
const GAP: f32 = SPACE_150;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Nothing there: the dino.
    Nothing,
    /// Something went wrong: the alert circle.
    Error,
}

/// The words `w` wide, wrapped.
fn words_tall(words: &str, w: f32) -> f32 {
    words::tall(words, TITLE, w)
}

/// The picture's side in a room `room`: `SHARE` of its shorter side, less the words.
pub fn side(room: Size, words: &str) -> f32 {
    (SHARE * room.width.min(room.height - GAP - words_tall(words, room.width))).max(0.0).floor()
}

/// The room's height in which the picture is `SHARE` of `width` (a list that sizes itself
/// to its empty look: the notices, the Start menu).
pub fn tall(width: f32, words: &str) -> f32 {
    (width + GAP + words_tall(words, width)).ceil()
}

/// The picture `side` across in `colour`.
pub fn picture(kind: Kind, side: u32, colour: Color) -> image::Handle {
    let data: &[u8] = match kind {
        Kind::Nothing => include_bytes!("../assets/bx-dino.svg"),
        Kind::Error => include_bytes!("../assets/bx-alert-circle.svg"),
    };
    icon::svg(data, side.max(1), colour)
}

/// `picture` over `words`, the two centred in `room` (words wrapped to its width), at
/// `alpha`.
pub fn draw(renderer: &mut Renderer, room: Rectangle, picture: &image::Handle, words: &str, colour: Color, alpha: f32, clip: Rectangle) {
    let side = if let image::Handle::Rgba { width, .. } = picture { *width as f32 } else { 0.0 };
    let side = if side <= 1.0 { 0.0 } else { side };
    let block = side + if side > 0.0 { GAP } else { 0.0 } + words_tall(words, room.width);
    let top = (room.center_y() - block / 2.0).round();
    if side > 0.0 {
        let at = Rectangle::new(Point::new((room.center_x() - side / 2.0).round(), top), Size::new(side, side));
        renderer.draw_image(image::Image { opacity: alpha, ..image::Image::new(picture.clone()) }, at, clip);
    }
    let w = words::text(words, TITLE, room.width, true);
    let t = text::Text { content: words.to_string(), bounds: w.bounds, size: w.size, line_height: w.line_height, font: w.font, align_x: text::Alignment::Center, align_y: w.align_y, shaping: w.shaping, wrapping: w.wrapping };
    let y = top + if side > 0.0 { side + GAP } else { 0.0 };
    renderer.fill_text(t, Point::new(room.center_x(), y), Color { a: colour.a * alpha, ..colour }, clip);
}

/// The widget: `kind`'s picture over `words`, filling its room.
pub fn view<'a, Message: 'a>(kind: Kind, words: impl Into<String>, c: &Colours) -> Element<'a, Message> {
    Element::new(Empty { kind, words: words.into(), colour: c.outline })
}

struct Empty {
    kind: Kind,
    words: String,
    colour: Color,
}

#[derive(Default)]
struct State {
    /// Laid out with no height of its own (in a scrolling list).
    free: bool,
    /// Where it draws: its bounds, or in a list the room shown below its top.
    room: Rectangle,
    /// The picture as last drawn: its side, colour and handle.
    picture: Option<(u32, [u8; 4], image::Handle)>,
}

impl Empty {
    /// Where it draws: its bounds, or with no height of its own the room `viewport`
    /// shows below its top.
    fn room(free: bool, b: Rectangle, viewport: &Rectangle) -> Rectangle {
        if free { Rectangle { height: (viewport.y + viewport.height - b.y).max(0.0), ..b } } else { b }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Empty {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        // Shrink up and down: a scrolling list must not be asked to fill.
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max();
        // A scrolling list lays its insides out as good as endlessly tall.
        let free = max.height > 1e5;
        tree.state.downcast_mut::<State>().free = free;
        layout::Node::new(Size::new(max.width, if free { 0.0 } else { max.height }))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        if !matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            return;
        }
        let s = tree.state.downcast_mut::<State>();
        s.room = Self::room(s.free, layout.bounds(), viewport);
        let side = side(s.room.size(), &self.words) as u32;
        let colour = self.colour.into_rgba8();
        if s.picture.as_ref().is_none_or(|(at, c, _)| (*at, *c) != (side, colour)) {
            s.picture = Some((side, colour, picture(self.kind, side, self.colour)));
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let Some((_, _, picture)) = &s.picture else { return };
        let room = Self::room(s.free, layout.bounds(), viewport);
        draw(renderer, room, picture, &self.words, self.colour, 1.0, *viewport);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_takes_its_share_of_the_shorter_side() {
        // A wide room: the height less the words decides; a tall one: the width.
        let words = "Folder is empty";
        let line = words_tall(words, 1000.0);
        assert_eq!(side(Size::new(1000.0, 400.0), words), (SHARE * (400.0 - GAP - line)).floor());
        assert_eq!(side(Size::new(300.0, 2000.0), words), (SHARE * 300.0).floor());
        // The notices' room: the picture `SHARE` of its width, as before.
        assert_eq!(side(Size::new(370.0, tall(370.0, words)), words), (SHARE * 370.0).floor());
        // No room: no picture, never less than none.
        assert_eq!(side(Size::new(300.0, 10.0), words), 0.0);
    }
}
