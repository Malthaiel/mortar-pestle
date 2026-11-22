//! The calendar (Calendar Panel plan): the left panel (step 2), Caelestia's sidebar
//! mirrored out of the frame's left side (`mp_ui::drawer`'s `.left()`), the month inside
//! (`month.rs`, the clock menu's too). Its saved file: `ics.rs` (the standard calendar
//! format) and `store.rs` (items, repeats, the three repeat edits, saving), step 1.
//!
//! It opens from an invisible strip over the frame and gap at the left edge (`main.rs`,
//! as the right panel's), and shuts once the pointer is off strip and panel, no wait;
//! Super+C or a clock day open it held (the music box's shortcut rule, `Panel::open`);
//! Esc, or Super+C again, shuts it. Its box is the right panel's: 16 from its edge, a
//! `ground` box with corners 12.

use iced::advanced::image;
use iced::widget::container;
use iced::{Element, Rectangle, Size, border, window};

use crate::colours::Colours;
use crate::{menu, music, side, style};
use mp_ui::blob::Frame;
use mp_ui::drawer;

// The saved file: nothing reads or writes it until step 3 (tasks; the month uses
// `ics`'s day maths already).
#[allow(dead_code)]
mod ics;
mod month;
#[allow(dead_code)]
mod store;

pub use ics::{Day, day_of};
pub use month::Calendar;

/// The left panel while it shows: made on open, dropped once it has gone back in.
pub struct Panel {
    pub id: window::Id,
    /// niri's name for its screen.
    pub output: String,
    /// The pointer on the left edge's strip, on the panel.
    pub edge: bool,
    pub over: bool,
    /// Opened by Super+C or a clock day: held till the pointer has come in and left.
    pub key: bool,
    pub entered: bool,
    /// Shut on purpose (Esc, Super+C, the music box opening over it), though held.
    pub shut: bool,
    /// The day picked: today when opened from the edge or Super+C.
    pub picked: Day,
}

impl Panel {
    pub fn new(id: window::Id, output: String, key: bool, picked: Day) -> Self {
        Self { id, output, edge: !key, over: false, key, entered: false, shut: false, picked }
    }

    /// Open while the pointer is on the edge's strip or the panel, or, opened by Super+C
    /// or a clock day, till it has come in and left (the music box's `Top::open`).
    pub fn open(&self) -> bool {
        !self.shut && ((self.key && !self.entered) || self.edge || self.over)
    }

    /// Super+C or a clock day while it shows or goes: held again, as just opened so.
    pub fn again(&mut self) {
        (self.key, self.entered, self.shut) = (true, false, false);
    }
}

/// Where the panel rests on a screen: against the frame's left side, `side::WIDTH`
/// wide, the room's height (the right panel's `popout::column`, mirrored).
pub fn column(frame: &Frame) -> Rectangle {
    Rectangle { width: side::WIDTH, ..frame.room }
}

/// The panel: the month in a `ground` box as wide as the right panel's boxes (the day's
/// tasks and hours come under it, steps 3-4).
pub fn view<'a, M: 'a>(p: &Panel, today: Day, colours: Colours, arrows: &[image::Handle; 2], screen: Size, on_event: impl Fn(drawer::Event) -> M + 'a, on_day: impl Fn(Day) -> M + 'a) -> Element<'a, M> {
    let [prev, next] = arrows;
    let width = side::inside() - 2.0 * style::PANEL_PAD;
    let month = Calendar { today, picked: Some(p.picked), width: Some(width), colours, prev: prev.clone(), next: next.clone() };
    let month = menu::embed(month, move |serial| on_day(day_of(serial as i64)));
    let boxed = container(month).padding(style::PANEL_PAD).center_x(side::inside()).style(move |_| container::Style {
        background: Some(colours.ground.into()),
        border: border::rounded(music::SECTION_CORNER),
        ..Default::default()
    });
    drawer::drawer(boxed, p.open(), screen, colours, on_event).left().into()
}
