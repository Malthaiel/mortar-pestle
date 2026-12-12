//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user), Apple's toolbar search field since Apple Look step 4 (his pick
//! 2026-12-09), macOS 27's toolbar `Search` since his look at step 17 (2026-12-11: the
//! content-area `Search Field` built first was "not good", "copy apple 1-1"): 24 tall,
//! fully round ends (the kit's corner 100), 6 in at both ends, the glass's 16 box at 6, the
//! words at 26 in Apple's Body drawn Medium (the kit's SF Pro Medium 13 / 16), the hint and
//! the glass Apple's secondary grey, typed words its label grey. Apple draws Liquid Glass
//! inside; ours is solid in its place (his pick 2026-12-11), as light as Apple's own picture
//! shows it over its window (the HIG's `search-fields-toolbar-search-mac` pictures,
//! measured: `GROUND_*`), no line round it. It fills the width its spot gives. While it
//! holds words Apple's clear button (a filled circle with an x, the glass's grey, as on
//! Apple's picture) sits 6 from its end. While its typing box has the keys, the ring Apple's
//! picture shows lies on its edge (the accent at half strength, 2 thick, inside the field:
//! `Ring`; the kit's 3.5 + 1 glow outside was "too thick" on his look). An `end` button is
//! joined to it as a button bar's next button, as tall (his ask: the Start menu's cog, "a
//! separate button thats connected"). The kit's content-area field (corner 6, the window's
//! ground, a line) and Google's search bar (Material Look app step 6, 40 tall) are in git
//! history before this.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::font::Weight;
use iced::widget::text::LineHeight;
use iced::widget::{Id, container, image, row, stack};
use iced::{Alignment, Color, Element, Event, Length, Padding, Rectangle, Renderer, Size, Theme, border};

use crate::bar::{self, Bar};
use crate::colours::Colours;
use crate::field;
use crate::icon::Pair;
use crate::pic;
use crate::press;
use crate::style::apple::size;
use crate::style::{Role, SPACE_25, apple as text_style};

/// The field's height (the shared size list's) and its fully round ends.
pub const TALL: f32 = size::HEIGHT;
const CORNER: f32 = TALL / 2.0;
/// The kit's toolbar `Search` (Medium): 6 in at both ends, the glass's box at 6, the words
/// at 26 (16 + a 4 gap after the glass). Fixed in the kit, no shared variable.
const GLASS_AT: f32 = 6.0;
const GLASS_BOX: f32 = PICTURE as f32;
const WORDS_AT: f32 = 26.0;
/// The glass and the clear button: the kit's symbol boxes are 16.
pub const PICTURE: u32 = 16;
/// The clear button's room from the end: on Apple's picture its 16 box ends 6 in, as the
/// glass's starts.
const CLEAR_IN: f32 = 6.0;
/// The inside, solid where Apple draws glass: the words' colour at these strengths over
/// whatever is under. Measured on Apple's own pictures of a toolbar search field: dark, the
/// inside #3B3B3B over its #1E1E1E window (white at 12%); light, #FBFBFB over white (black
/// at about 3%, its glass a touch darker toward the foot).
const GROUND_DARK: f32 = 0.12;
const GROUND_LIGHT: f32 = 0.03;
/// The typing ring on Apple's picture: 2 thick (4 dots at 2x) on the field's own edge, the
/// accent at about half strength over the inside.
const RING: f32 = 2.0;
const RING_STRENGTH: f32 = 0.5;

/// The glass, plain and lit alike (Apple's has no lit look), Apple's secondary grey (the
/// kit's `Symbol`): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search"), PICTURE, c.secondary_label(), c.secondary_label())
}

/// The field: `placeholder` while empty, `typing` lighting the glass's `Pair`, `width` its
/// words' room, `on_submit` sent on Enter (the calendar's "Add a task"). While `value`
/// holds words, the clear button at its end sends `on_input` an empty string; `end`, a
/// button bar's button, joins its right end (`SPACE_25` away, as tall).
#[allow(clippy::too_many_arguments)]
pub fn field<'a, Message: Clone + 'a>(
    id: Id,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Option<Message>,
    typing: bool,
    width: Length,
    glass: &Pair,
    end: Option<bar::Item<'a, Message>>,
    c: &Colours,
) -> Element<'a, Message> {
    let c = *c;
    let clear = (!value.is_empty()).then(|| on_input(String::new()));
    // The words stop short of the clear button, which lies over the line's end.
    let room = if clear.is_some() { PICTURE as f32 + CLEAR_IN } else { 0.0 };
    let words = Role { weight: Weight::Medium, ..text_style::BODY };
    let input = field::apple(placeholder, value, &c)
        .id(id)
        .on_input(on_input)
        .on_submit_maybe(on_submit)
        .width(width)
        .size(words.size)
        .line_height(LineHeight::Absolute(words.line.into()))
        .font(words.font())
        .padding(Padding { right: room, ..Padding::ZERO });
    let side = PICTURE as f32;
    let glass = container(image(glass.get(typing)).width(side).height(side)).center_x(GLASS_BOX);
    let line = row![glass, input].spacing(WORDS_AT - GLASS_AT - GLASS_BOX).align_y(Alignment::Center);
    // Over the line, not beside it: a stack hands the X's press to it alone, so the typing
    // box keeps the keys (iced's text box drops them on any press beside it).
    // Always a stack, the X pushed only while there are words: iced keeps a widget's state
    // (the typing box's keys) only while the tree keeps its shape (`Tree::diff` rebuilds a
    // widget whose type changed; a child added at the end leaves the ones before it be). A
    // bare row while empty and a stack with words dropped the keys at the first letter (his
    // find 2026-12-05: the calendar's tasks, the music search). Test below.
    let mut inside = stack![line];
    if let Some(cleared) = clear {
        let x = Pair::kept(pic!("bx-x-circle"), PICTURE, c.secondary_label(), c.secondary_label());
        inside = inside.push(container(press::picture(&x, cleared)).align_right(Length::Fill).center_y(Length::Fill));
    }
    let ground = c.grey(if c.dark { GROUND_DARK } else { GROUND_LIGHT });
    let face = container(inside).padding(Padding { left: GLASS_AT, right: CLEAR_IN, ..Padding::ZERO }).height(TALL).align_y(Alignment::Center).style(move |_| container::Style {
        background: Some(ground.into()),
        border: border::rounded(CORNER),
        ..Default::default()
    });
    let ring = c.primary.scale_alpha(RING_STRENGTH);
    match end {
        Some(end) => row![Element::new(Ring { face: face.width(Length::Fill).into(), ring }), Bar::new(vec![end], None, &c).across().after(1).height(TALL)].spacing(SPACE_25).align_y(Alignment::Center).into(),
        None => Element::new(Ring { face: face.into(), ring }),
    }
}

/// The typing ring on `face`'s edge, shown while a typing box inside it has the keys: read off
/// the box itself at each event (iced hands every frame's redraw through `update` too), so
/// a click, Tab, Esc or a task's focus all show at once.
struct Ring<'a, M> {
    face: Element<'a, M>,
    ring: Color,
}

/// Whether a typing box inside has the keys.
#[derive(Default)]
struct Keys(bool);

/// Any focusable widget in the tree walked holding the keys.
struct AnyFocused(bool);

impl Operation for AnyFocused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        self.0 |= state.is_focused();
    }
}

impl<M> Widget<M, Theme, Renderer> for Ring<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Keys>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Keys::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.face)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.face));
    }

    fn size(&self) -> Size<Length> {
        self.face.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let face = self.face.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(face.size(), vec![face])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let face = layout.children().next().expect("face");
        self.face.as_widget_mut().update(&mut tree.children[0], event, face, cursor, renderer, clipboard, shell, viewport);
        let mut keys = AnyFocused(false);
        self.face.as_widget_mut().operate(&mut tree.children[0], face, renderer, &mut keys);
        let was = &mut tree.state.downcast_mut::<Keys>().0;
        if *was != keys.0 {
            *was = keys.0;
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let face = layout.children().next().expect("face");
        self.face.as_widget().draw(&tree.children[0], renderer, theme, style, face, cursor, viewport);
        // Inside the field's own bounds, so no parent's clip can cut it.
        if tree.state.downcast_ref::<Keys>().0 {
            renderer.fill_quad(renderer::Quad { bounds: face.bounds(), border: border::rounded(CORNER).width(RING).color(self.ring), ..Default::default() }, Color::TRANSPARENT);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let face = layout.children().next().expect("face");
        self.face.as_widget().mouse_interaction(&tree.children[0], face, cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let face = layout.children().next().expect("face");
        self.face.as_widget_mut().operate(&mut tree.children[0], face, renderer, operation);
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::Tree;

    use super::*;

    /// Whether the state in `a` lives on through a diff into `b`, as iced's `Tree::diff`
    /// does it: the same type at every place both have (children past the shorter list
    /// are added or dropped, the rest kept).
    fn kept(a: &Tree, b: &Tree) -> bool {
        a.tag == b.tag && a.children.iter().zip(&b.children).all(|(a, b)| kept(a, b))
    }

    #[test]
    fn the_first_letter_and_the_clear_keep_the_typing_box() {
        let c = crate::colours::distinct();
        let glass = glass(&c);
        for end in [false, true] {
            let tree = |value: &'static str| Tree::new(field::<()>(Id::new("search-test"), "Search", value, |_| (), None, true, Length::Fill, &glass, end.then(|| bar::picture(&glass, Some(()))), &c));
            assert!(kept(&tree(""), &tree("a")), "the first letter rebuilt the typing box: it drops the keys (end button {end})");
            assert!(kept(&tree("a"), &tree("")), "clearing rebuilt the typing box: it drops the keys (end button {end})");
        }
    }
}
