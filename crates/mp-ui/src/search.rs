//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user), Apple's toolbar search field since Apple Look step 4 (his pick
//! 2026-12-09; the Apple Sheet's `Bars/Toolbar/Content/Search Field - Empty - Enabled`):
//! 28 tall, corners 6, no face, a 1 line inside at Apple's quinary fill; the glass in a
//! 20 box 7 in, the words 33 in, Apple's Body; typed words Apple's label grey, the hint
//! its tertiary grey. It fills the width its spot gives. While it holds words Apple's
//! clear button (`Controls/Text Field/x/Clear Button`, a filled circle with an x) sits 3
//! from its end. No typing face and no focus ring: the toolbar field has no focused look
//! in the kit (the typing cursor shows it). An `end` button is joined to it as a button
//! bar's next button, as tall (his ask: the Start menu's cog, "a separate button thats
//! connected"). Google's search bar (Material Look app step 6, 40 tall, fully round) is in
//! git history before this.

use iced::widget::text::LineHeight;
use iced::widget::{Id, container, image, row, stack};
use iced::{Alignment, Element, Length, Padding, border};

use crate::bar::{self, Bar};
use crate::colours::{Colours, apple};
use crate::field;
use crate::icon::Pair;
use crate::pic;
use crate::press;
use crate::style::apple::size;
use crate::style::{SPACE_25, apple as text_style};

/// The field's height and corners: the macOS 27 kit's `Search Field` (Apple Look step 15),
/// the shared size list's (macOS 15's toolbar field 28 / 6 before).
pub const TALL: f32 = size::HEIGHT;
const CORNER: f32 = size::RADIUS;
/// The glass's box and where it starts (`Magnifying Glass` 16 wide at the field's 8 in),
/// where the words start (`Search` at 26, 2 after the glass).
const GLASS_AT: f32 = size::FIELD_INSET;
const GLASS_BOX: f32 = PICTURE as f32;
const WORDS_AT: f32 = 26.0;
/// The glass and the clear button: the kit's symbols are 16 tall.
pub const PICTURE: u32 = 16;
/// The clear button's room from the end (`Clear`, 16 wide, the field's 8 in).
const CLEAR_IN: f32 = size::FIELD_INSET;
/// The glass's ink, #4D4D4D (Apple's vibrant label over white): black at this strength.
const GLASS_INK: f32 = 1.0 - 0x4D as f32 / 255.0;
/// The clear button's ink, #E6E6E6 (Apple's vibrant secondary fill): black at this strength.
const CLEAR_INK: f32 = 1.0 - 0xE6 as f32 / 255.0;

/// The glass, plain and lit alike (Apple's has no lit look): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search"), PICTURE, c.grey(GLASS_INK), c.grey(GLASS_INK))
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
    let words = text_style::BODY;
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
        let x = Pair::kept(pic!("bx-x-circle"), PICTURE, c.grey(CLEAR_INK), c.grey(CLEAR_INK));
        inside = inside.push(container(press::picture(&x, cleared)).align_right(Length::Fill).center_y(Length::Fill));
    }
    let edge = c.grey(apple::FILL_QUINARY);
    let face = container(inside)
        .padding(Padding { left: GLASS_AT, right: CLEAR_IN, ..Padding::ZERO })
        .height(TALL)
        .align_y(Alignment::Center)
        .style(move |_| container::Style { border: border::rounded(CORNER).width(1.0).color(edge), ..Default::default() });
    match end {
        Some(end) => row![face.width(Length::Fill), Bar::new(vec![end], None, &c).across().after(1).height(TALL)].spacing(SPACE_25).align_y(Alignment::Center).into(),
        None => face.into(),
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
