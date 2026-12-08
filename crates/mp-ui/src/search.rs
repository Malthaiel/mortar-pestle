//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user), Google's search bar since Material Look app step 6 (his ask
//! 2026-12-07: "copy google's search bar everywhere"; `SearchBarTokens`, Compose
//! `SearchBar.kt` at the sheet's pinned commit: one size only, 56, no mouse set): fully
//! round, the glass `PICTURE` 24 centred in its round end, `IN` 16 between a picture and
//! the words, the words body large (drawn Medium, his rule). Kept ours: `TALL` is the
//! button bars' 40 (his call on seeing 56: "too large" in the Start menu and the tasks,
//! and all one size, as the music box's bar beside it), the face their grey
//! (`secondary_container`, his pick over Google's `surface_container_high`), lit while
//! typing, and the bar fills the width its spot gives (his pick over Google's 360 to
//! 720). Its words are the shared typing line (`field::bare`). While it holds words
//! Google's clear X sits at its end. An `end` button is joined to it as a button bar's
//! next button (his ask: the Start menu's cog, "a separate button thats connected").

use iced::widget::text::LineHeight;
use iced::widget::{Id, container, image, row, stack};
use iced::{Alignment, Element, Font, Length, Padding, border};

use crate::bar::{self, Bar, INNER};
use crate::colours::Colours;
use crate::field;
use crate::icon::Pair;
use crate::paint::mix;
use crate::pic;
use crate::press;
use crate::style::{BODY_LARGE, FOCUS, SPACE_25, SPACE_200, WEIGHT};

/// The bar's height (a button bar's, his call over Google's 56), its pictures
/// (`IconSize`), centred in the round ends (Google's 16 at 56), and their room from the
/// words (`LeadingLeadingIconIconLabelSpace`, `LabelTrailingTrailingIconIconSpace`).
pub const TALL: f32 = bar::THICK;
pub const PICTURE: u32 = 24;
const EDGE: f32 = (TALL - PICTURE as f32) / 2.0;
const IN: f32 = SPACE_200;

/// The glass, plain and lit (`ink` both, as the music box's): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search"), PICTURE, c.on_surface, c.on_surface)
}

/// The field: `placeholder` while empty, `typing` lighting it, `width` its words' room,
/// `on_submit` sent on Enter (the calendar's "Add a task"). While `value` holds words, an
/// X at its end (`on_surface_variant`, `on_surface` pointed at) sends `on_input` an empty
/// string; `end`, a button bar's button, joins its right end (`SPACE_25` away, the corners
/// where they meet `bar::INNER`).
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
    // The words stop short of the X, which lies over the line's end.
    let room = if clear.is_some() { PICTURE as f32 + IN } else { 0.0 };
    let font = Font { weight: WEIGHT, ..BODY_LARGE.font() };
    let input = field::bare(placeholder, value, &c)
        .id(id)
        .on_input(on_input)
        .on_submit_maybe(on_submit)
        .width(width)
        .size(BODY_LARGE.size)
        .line_height(LineHeight::Absolute(BODY_LARGE.line.into()))
        .font(font)
        .padding(Padding { right: room, ..Padding::ZERO });
    let side = PICTURE as f32;
    let line = row![image(glass.get(typing)).width(side).height(side), input].spacing(IN).align_y(Alignment::Center);
    // Over the line, not beside it: a stack hands the X's press to it alone, so the typing
    // box keeps the keys (iced's text box drops them on any press beside it).
    // Always a stack, the X pushed only while there are words: iced keeps a widget's state
    // (the typing box's keys) only while the tree keeps its shape (`Tree::diff` rebuilds a
    // widget whose type changed; a child added at the end leaves the ones before it be). A
    // bare row while empty and a stack with words dropped the keys at the first letter (his
    // find 2026-12-05: the calendar's tasks, the music search). Test below.
    let mut inside = stack![line];
    if let Some(cleared) = clear {
        let x = Pair::kept(pic!("bx-x"), PICTURE, c.on_surface_variant, c.on_surface);
        inside = inside.push(container(press::picture(&x, cleared)).align_right(Length::Fill).center_y(Length::Fill));
    }
    let round = TALL / 2.0;
    let joined = if end.is_some() { INNER } else { round };
    let corners = border::Radius { top_left: round, top_right: joined, bottom_right: joined, bottom_left: round };
    let face = container(inside).padding([0.0, EDGE]).height(TALL).align_y(Alignment::Center).style(move |_| container::Style {
        background: Some(if typing { mix(c.secondary_container, c.on_secondary_container, FOCUS) } else { c.secondary_container }.into()),
        border: border::rounded(corners),
        ..Default::default()
    });
    match end {
        Some(end) => row![face.width(Length::Fill), Bar::new(vec![end], None, &c).across().after(1)].spacing(SPACE_25).align_y(Alignment::Center).into(),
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
