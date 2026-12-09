//! A shortcut's keys (Keybinds plan, his pick "key boxes", a new part approved 2026-11-19;
//! ours: Apple has no twin). Since Apple Look step 4 (his pick 2026-12-09) no boxes: the
//! keys as plain words, `Super + Shift + T`, as a Mac menu shows its shortcuts, in
//! Apple's Body at a form row's end (`press::value`'s secondary grey).

use iced::widget::text;
use iced::{Color, Element};

use crate::colours::Colours;
use crate::style::apple::BODY;

/// Between a shortcut's keys: `Super + Shift + T` (Settings' rows, a menu row's keys).
pub const JOIN: &str = " + ";

/// The keys (`keys::Combo::caps`), `JOIN` between.
pub fn caps<'a, Message: 'a>(caps: &[String], c: &Colours) -> Element<'a, Message> {
    words(caps.join(JOIN), c.secondary_label())
}

/// Words where the keys go (`No key`, `Press the new keys`).
pub fn words<'a, Message: 'a>(words: impl text::IntoFragment<'a>, colour: Color) -> Element<'a, Message> {
    text(words).size(BODY.size).font(BODY.font()).line_height(text::LineHeight::Absolute(BODY.line.into())).color(colour).into()
}
