//! The calendar (Calendar Panel plan): the left panel (step 2), Caelestia's sidebar
//! mirrored out of the frame's left side (`mp_ui::drawer`'s `.left()`), the month inside
//! (`month.rs`, the clock menu's too) and the day's tasks under it (step 3, `tasks.rs`).
//! Its saved file: `ics.rs` (the standard calendar format) and `store.rs` (items,
//! repeats, the three repeat edits, saving), step 1.
//!
//! It opens from an invisible strip over the frame and gap at the left edge (`main.rs`,
//! as the right panel's), and shuts once the pointer is off strip and panel, no wait;
//! Super+C or a clock day open it held (the music box's shortcut rule, `Panel::open`);
//! Esc, or Super+C again, shuts it. While you type a task it stays, holding the keys, its
//! sheet spanning the screen see-through so a click off the panel lands on it and ends
//! the typing (the music box's way, `main.rs` `settle_left`). Esc first closes a task's
//! menu, then drops what you typed, then shuts the panel. Its boxes are the right
//! panel's: 16 from its edge, 12 apart, `ground`, corners 12.

use std::rc::Rc;

use iced::advanced::image;
use iced::widget::{Column, container, operation, space};
use iced::{Element, Point, Rectangle, Size, Task, border, window};

use crate::colours::Colours;
use crate::{menu, music, notices, side, style};
use mp_ui::blob::Frame;
use mp_ui::icon::Pair;
use mp_ui::{drawer, drop, pic};

mod ics;
mod month;
mod store;
mod tasks;

pub use ics::{Day, day_of};
pub use month::Calendar;
pub use store::Store;
use store::{Marks, Scope};

/// The calendar file, read when the shell starts.
pub fn load() -> Store {
    Store::load(store::path())
}

/// What the panel's insides ask for.
#[derive(Debug, Clone)]
pub enum Act {
    /// A day picked in the month.
    Day(Day),
    /// "Add a task": what is typed so far, Enter.
    Draft(String),
    Submit,
    /// A task (its block, the day it stands for) ticked done or not.
    Tick(usize, Day, bool),
    /// A task's right-click menu (its block, its day), and the menu's rows.
    Menu(usize, Day),
    Delete,
    Duplicate,
    CloseMenu,
    /// A press anywhere while the panel shows; then whether "Add a task" kept your typing.
    Pressed,
    Focused(bool),
}

/// The panel's pictures, made with the shell's (again on a colour change).
pub struct Pictures {
    plus: Pair,
    check: Pair,
    trash: Pair,
    copy: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let pair = |svg: &[u8]| Pair::new(svg, style::ICON, c.ink, c.ink);
        Self {
            plus: pair(pic!("bx-plus-big", "tb-plus")),
            check: Pair::new(pic!("bx-check", "tb-check"), style::ICON, c.on_accent, c.on_accent),
            trash: pair(pic!("bx-trash", "tb-trash")),
            copy: pair(pic!("bx-copy", "tb-copy")),
        }
    }
}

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
    /// You are typing in "Add a task": held open with the keys; what you typed.
    pub typing: bool,
    draft: String,
    /// The sheet spans the screen (while typing; `main.rs` makes it so).
    pub full: bool,
    /// The part of the sheet that takes the pointer (the drawer's), back after typing.
    pub hit: Rectangle,
    /// A task's right-click menu: its block, its day, where on the sheet.
    menu: Option<(usize, Day, Point)>,
    /// The days that hold something (the month's dots), made again on each change.
    marks: Rc<Marks>,
}

impl Panel {
    pub fn new(id: window::Id, output: String, key: bool, picked: Day, store: &Store) -> Self {
        let marks = Rc::new(store.marks());
        Self { id, output, edge: !key, over: false, key, entered: false, shut: false, picked, typing: false, draft: String::new(), full: false, hit: Rectangle::default(), menu: None, marks }
    }

    /// Open while you type, while the pointer is on the edge's strip or the panel, or,
    /// opened by Super+C or a clock day, till it has come in and left (the music box's
    /// `Top::open`).
    pub fn open(&self) -> bool {
        !self.shut && (self.typing || (self.key && !self.entered) || self.edge || self.over)
    }

    /// Super+C or a clock day while it shows or goes: held again, as just opened so.
    pub fn again(&mut self) {
        (self.key, self.entered, self.shut) = (true, false, false);
    }

    /// Esc: a task's menu closes, else what you typed goes, else the panel shuts.
    pub fn escape(&mut self) {
        if self.menu.take().is_some() {
            return;
        }
        if self.typing {
            self.typing = false;
            self.draft.clear();
            return;
        }
        self.shut = true;
    }

    /// What the insides asked for; the saved file changed through `store`.
    pub fn act(&mut self, act: Act, store: &mut Store) -> Task<Act> {
        match act {
            Act::Day(day) => {
                self.keep(store);
                self.picked = day;
            }
            Act::Draft(text) => (self.draft, self.typing) = (text, true),
            // Saved; the field stays yours for the next.
            Act::Submit => self.add(store),
            Act::Tick(at, day, done) => self.change(store, |s| s.tick(at, day, done)),
            Act::Menu(at, day) => self.menu = Some((at, day, drop::pointer())),
            Act::Delete => {
                // One day of a repeating task: that day alone till step 5's three choices.
                if let Some((at, day, _)) = self.menu.take() {
                    self.change(store, |s| s.delete(at, day, Scope::One));
                }
            }
            Act::Duplicate => {
                if let Some((at, day, _)) = self.menu.take() {
                    self.change(store, |s| {
                        s.duplicate(at, day);
                    });
                }
            }
            Act::CloseMenu => self.menu = None,
            Act::Pressed => return operation::is_focused(tasks::field_id()).map(Act::Focused),
            Act::Focused(true) => self.typing = true,
            Act::Focused(false) => self.keep(store),
        }
        Task::none()
    }

    /// Your typing ended by a click off the field: what you typed is kept (his pick
    /// 2026-11-22, Google Tasks' way).
    fn keep(&mut self, store: &mut Store) {
        if self.typing {
            self.add(store);
            self.typing = false;
        }
    }

    /// What you typed, as a task on the picked day (a day, no time); the field emptied.
    fn add(&mut self, store: &mut Store) {
        let typed = std::mem::take(&mut self.draft);
        let name = typed.trim();
        if name.is_empty() {
            return;
        }
        let due = ics::When { day: self.picked, min: None };
        let key = due.key("DUE");
        self.change(store, |s| {
            s.add(true, &[("SUMMARY", Some(ics::escape(name))), (key.as_str(), Some(due.text()))]);
        });
    }

    /// A change to the calendar, saved at once. An unreadable file is never written over
    /// (step 1): a notice says so and nothing changes.
    fn change(&mut self, store: &mut Store, f: impl FnOnce(&mut Store)) {
        if store.read_only {
            return notices::post("Calendar", "Not saved", "The calendar file couldn't be read, so it is left as it was.");
        }
        f(store);
        if let Err(e) = store.save() {
            notices::post("Calendar", "Not saved", &e.to_string());
        }
        self.marks = Rc::new(store.marks());
    }
}

/// Where the panel rests on a screen: against its left edge, `side::WIDTH` wide, from
/// under the bar's boxes to its bottom (`drawer::left_column`, the right panel's mirror).
pub fn column(frame: &Frame) -> Rectangle {
    drawer::left_column(frame, side::WIDTH)
}

/// The panel: the month and the day's tasks, each in a `ground` box as wide as the
/// right panel's (the day's hours come under them, step 4); a task's menu on the
/// drawer's own layer over them (a `stack` over the drawer told it the pointer had left
/// while over the menu, and the panel shut: iced's `Stack` levitates lower layers).
#[allow(clippy::too_many_arguments)]
pub fn view<'a, M: 'a>(p: &'a Panel, store: &Store, today: Day, colours: Colours, arrows: &[image::Handle; 2], pictures: &'a Pictures, screen: Size, on_event: impl Fn(drawer::Event) -> M + 'a, on: fn(Act) -> M) -> Element<'a, M> {
    let [prev, next] = arrows;
    let width = side::inside() - 2.0 * style::PANEL_PAD;
    let month = Calendar { today, picked: Some(p.picked), width: Some(width), marks: Some(p.marks.clone()), colours, prev: prev.clone(), next: next.clone() };
    let month = menu::embed(month, |serial| Act::Day(day_of(serial as i64)));
    let list = tasks::view(tasks::rows(store, p.picked, today), &p.draft, p.typing, &pictures.plus, &pictures.check, colours, width);
    let card = |inside: Element<'a, Act>| {
        container(inside).padding(style::PANEL_PAD).center_x(side::inside()).style(move |_| container::Style {
            background: Some(colours.ground.into()),
            border: border::rounded(music::SECTION_CORNER),
            ..Default::default()
        })
    };
    let insides: Element<'a, Act> = Column::with_children([card(month.into()).into(), card(list).into()]).spacing(music::SECTION_GAP).into();
    // The menu at the pointer, in the layer's places (from the content's corner), kept
    // inside the panel's column (the part taking the pointer).
    let pop: Element<'a, M> = match p.menu.filter(|_| p.open()) {
        Some((_, _, at)) => {
            let row = |icon: &Pair, label, pick| drop::Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick });
            let items = vec![row(&pictures.trash, "Delete", Act::Delete), row(&pictures.copy, "Duplicate", Act::Duplicate)];
            let frame = Frame::read(screen);
            let (col, corner) = (column(&frame), drawer::left_corner(&frame));
            let room = Size::new(col.x + col.width - corner.x, col.y + col.height - style::BAR - corner.y);
            let at = drop::at_pointer(&items, at - corner, room);
            drop::layer(items, None, colours, at, room, Act::CloseMenu).map(on)
        }
        None => space().into(),
    };
    drawer::drawer(insides.map(on), p.open(), screen, colours, on_event).left().over(pop).into()
}
