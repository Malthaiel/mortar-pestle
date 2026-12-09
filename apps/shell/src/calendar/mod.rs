//! The calendar (Calendar Panel plan): the left panel (step 2), Caelestia's sidebar
//! mirrored out of the frame's left side (`mp_ui::drawer`'s `.left()`), the month inside
//! (`month.rs`, the clock menu's too), the day's tasks under it (step 3, `tasks.rs`) and
//! its hours under them (step 4, `day.rs`). Its saved file: `ics.rs` (the standard
//! calendar format) and `store.rs` (items, repeats, the three repeat edits, saving),
//! step 1.
//!
//! It opens from an invisible strip over the frame and gap at the left edge (`main.rs`,
//! as the right panel's), and shuts once the pointer is off strip and panel, no wait,
//! a details page open or not (his ask 2026-11-23); Super+C or a clock day open it held
//! (the music box's shortcut rule, `Panel::open`); Esc, or Super+C again, shuts it. It
//! reopens where you were: the day, the details page, each list's scroll spot, the month
//! paged to (`Kept`, the music box's rule, his asks 2026-11-23). The mouse's Back and
//! Forward walk where you have been, the days picked, the months paged to and the details
//! pages opened (the music box's trail, his asks 2026-11-23: `walk`). While you type a task or a new event's name it stays,
//! holding the keys, its sheet spanning the screen see-through so a click off the panel
//! lands on it and ends the typing (the music box's way, `main.rs` `settle_left`); a
//! press held on the hours holds it too. Esc first closes a menu, then drops what you
//! typed, then shuts the panel. Its boxes are the right panel's: 16 from its edge, 12
//! apart, `ground`, corners 12; the tasks box at most three tasks tall, the hours box
//! filling the rest (his pick 2026-11-22).
//!
//! Step 5: a click on an item slides the two lower boxes over to its details page
//! (`details.rs`); Back or Esc saves, and a page left open stays as you left it, unsaved,
//! for the next open (his ask 2026-11-23). Changing or deleting one day of
//! a repeating item (the page, a drag on the hours, the right-click Delete) asks Google's
//! three choices in a menu at the pointer (his pick 2026-11-22); a click off it changes
//! nothing. Reminders become notices on the shell's own minute tick (`remind`).
//!
//! Calendar Timer plan (steps 1-2, his picks 2026-12-08): the month's box holds the
//! timer's clock on its left (`face.rs`) and the month, compact, on its right, the tasks
//! and hours taking the room it gave up. The timer itself lives in the shell (`timer.rs`,
//! `main.rs`), so it runs with the panel shut. A click on the clock starts or pauses it, a
//! right-click opens its menu (the kinds, the countdowns, Stop); an event's or a task's
//! right-click menu has Start Timer (greyed on past and all-day events), and the timed
//! item's row wears the timer's picture (pick 18).

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use iced::advanced::image;
use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Column, Container, Id, Row, container, operation, space, text_editor};
use iced::{Element, Length, Point, Rectangle, Size, Task, Vector, window};

use crate::colours::Colours;
use crate::hold::Hold;
use crate::{clock, menu, notices, side, style};
use mp_ui::blob::Frame;
use mp_ui::icon::Pair;
use mp_ui::{drawer, drop, pic};

mod day;
mod details;
mod face;
mod ics;
mod month;
mod store;
mod tasks;
pub mod timer;
mod typed;

use details::{Details, Field};
pub use ics::{Day, day_of, plus};
pub use month::Calendar;
pub use store::Store;
use store::{Item, Marks, Scope};
pub use timer::Timer;
use timer::{Kind, Timed};

/// The calendar file, read when the shell starts.
pub fn load() -> Store {
    Store::load(store::path())
}

/// What the panel's insides ask for.
#[derive(Debug, Clone)]
pub enum Act {
    /// A day picked in the month (only shown, even with a page open: his pick 2026-12-04;
    /// the page's own day goes through its date box); a month paged to (year, month 0-11).
    Day(Day),
    Month((i32, u32)),
    /// "Add a task": what is typed so far, Enter.
    Draft(String),
    Submit,
    /// A task (its block, the day it stands for) ticked done or not.
    Tick(usize, Day, bool),
    /// A task's or an event's right-click menu (its block, its day), and the menu's rows.
    Menu(usize, Day),
    Delete,
    Duplicate,
    CloseMenu,
    /// A press anywhere while the panel shows; then whether "Add a task" and a new
    /// event's name box kept your typing.
    Pressed,
    Focused(bool, bool),
    /// A press on the hours, holding the panel open till let go; then what it made: a
    /// new event's stretch (its day, minutes of that day), a block (its block, its day)
    /// moved by some minutes, stretched to a minute, its start pulled to a minute (his
    /// ask 2026-11-23: "from the top or bottom"), or nothing.
    Held,
    New(Day, u32, u32),
    Move(usize, Day, i64),
    Stretch(usize, Day, u32),
    Begin(usize, Day, u32),
    Let,
    /// The hours scrolled by this much (their first picture: to an hour before now, or 8 AM).
    Scroll(f32),
    /// The hours box's corner button: full size, or back to small.
    Size,
    /// A new event's name: what is typed so far, Enter.
    Name(String),
    Named,
    /// An item's details page (its block, the day it shows on); each change saved as made.
    Open(usize, Day),
    Back,
    /// The page's changes: its name, All day, a task's Day switch, a row's list and what
    /// was picked in it, the notes, Delete.
    Title(String),
    AllDay(bool),
    HasDay(bool),
    List(Field),
    Start(u32),
    End(u32),
    Time(Option<u32>),
    Repeat(usize),
    Remind(Option<i64>),
    /// The typed time box: the hour typed, Enter in it, the minutes typed, AM or PM.
    Hour(String),
    HourDone,
    Minute(String),
    Half(bool),
    Notes(text_editor::Action),
    Trash,
    /// Google's three choices, picked.
    Scope(Scope),
    /// Picked off the timer's clock (`face::CLICK`, `face::MENU`); its menu's rows; an
    /// item's Start Timer.
    Clock(usize),
    Run(Kind),
    Stop,
    StartTimer,
    /// A repeating item's waiting change saved for this day, this and after, or all.
    SaveAs(Scope),
    /// The date box (`typed::date`): a day picked, a month paged to, OK.
    DateDay(Day),
    DatePage((i32, u32)),
    Dated,
}

/// A change waiting on the three choices: lines for an item (its block, its day), or
/// its delete; or the details page's change (back if the choices close unpicked).
enum Pending {
    Change(usize, Day, Vec<(String, Option<String>)>),
    Delete(usize, Day),
    Page,
}

/// The menu showing: an item's right-click menu, the three choices (with "this one"; for
/// a task), a details row's list, the typed time box (`typed.rs`), the date box (the day
/// picked in it, the month shown).
enum Menu {
    Item(usize, Day),
    Scope(Pending, bool, bool),
    List(Field),
    Time(typed::Typed),
    Date(Day, (i32, u32)),
    /// The timer clock's.
    Clock,
}

impl Act {
    /// The block and its day an act from the tasks or hours names.
    fn block(&mut self) -> Option<(&mut usize, Day)> {
        match self {
            Act::Open(at, day) | Act::Tick(at, day, _) | Act::Menu(at, day) | Act::Move(at, day, _) | Act::Stretch(at, day, _) | Act::Begin(at, day, _) => Some((at, *day)),
            _ => None,
        }
    }
}

/// Lines as `Store::change` takes them.
fn refs(set: &[(String, Option<String>)]) -> Vec<(&str, Option<String>)> {
    set.iter().map(|(k, v)| (k.as_str(), v.clone())).collect()
}

/// The panel's pictures, made with the shell's (again on a colour change).
pub struct Pictures {
    plus: Pair,
    check: Pair,
    trash: Pair,
    copy: Pair,
    /// A list's check by its picked row.
    mark: Pair,
    /// The details page's Back (the month's arrows are the shell's, `month::Calendar`).
    back: image::Handle,
    /// The hours box's corner button, small then full: Caelestia's own `pip` and its
    /// font's `pip_exit` (Material Symbols Rounded, his picks 2026-11-30 and 2026-12-04).
    size: [Pair; 2],
    /// The details page's three ways to save a repeating item's change (`details::view`).
    ways: [Pair; 3],
    /// The compact month's arrows (its `ROW` buttons hold them at 16).
    arrows: [image::Handle; 2],
    /// The timer's: its menus' rows, and the timed item's row picture.
    timer: Pair,
    stopwatch: Pair,
    stop: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let pair = |svg: &'static [u8]| Pair::new(svg, style::ICON, c.on_surface, c.on_surface);
        Self {
            plus: Pair::new(pic!("bx-plus-big"), mp_ui::search::PICTURE, c.on_surface, c.on_surface),
            check: Pair::new(pic!("bx-check"), style::ICON, c.on_primary, c.on_primary),
            trash: pair(pic!("bx-trash")),
            copy: pair(pic!("bx-copy")),
            mark: pair(pic!("bx-check")),
            back: mp_ui::icon::svg(pic!("bx-chevron-left"), mp_ui::bar::PICTURE, c.on_surface_variant),
            size: [pic!("ms-pip"), pic!("ms-pip-exit")].map(|svg| Pair::new(svg, mp_ui::card::NOTCH_ICON, c.on_surface_variant, c.primary)),
            ways: [pic!("bx-calendar-event"), pic!("bx-calendar-week"), pic!("bx-calendar-alt")].map(pair),
            arrows: [pic!("bx-chevron-left"), pic!("bx-chevron-right")].map(|svg| mp_ui::icon::svg(svg, style::ICON, c.on_surface_variant)),
            timer: pair(pic!("bx-timer")),
            stopwatch: pair(pic!("bx-stopwatch")),
            stop: pair(pic!("bx-stop")),
        }
    }
}

/// The panel's scrolling lists, read as it shuts and put back as it opens.
fn lists() -> Vec<Id> {
    vec![day::scroll_id(), tasks::list_id()]
}

/// What the panel keeps that lives on its surface, read off it as it shuts (before it is
/// dropped: a read runs once the surfaces are built again): its lists' scroll spots and
/// the box that had your typing (`mp_ui::field::which`).
pub fn read_kept() -> Task<(Vec<(Id, Vector)>, Option<Id>)> {
    let fields = vec![tasks::field_id(), day::name_id(), details::title_id(), details::notes_id()];
    mp_ui::scroll::spots(lists()).then(move |spots| mp_ui::field::which(fields.clone()).map(move |typed| (spots.clone(), typed)))
}

/// Where the panel is, a step of the mouse's Back and Forward: the day picked, the month
/// shown and the details page showing (its item by its `UID`, which keeps whatever
/// moves round it, and the day it shows on).
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    picked: Day,
    month: (i32, u32),
    page: Option<(String, Day)>,
}

/// What the panel keeps while it is shut, so it reopens where you were (his ask
/// 2026-11-23: "when closed and reopened, to always go back to where the user was",
/// the music box's reopen-as-shut rule): the day picked, a details page left open with
/// what you changed on it (still saved only by Back), each list's scroll spot (`lists`,
/// read off the surface as it goes: `mp_ui::scroll::spots`; `Panel::kept`), the month
/// shown, the steps Back and Forward walk, the words typed in "Add a task" and a new
/// event with the name typed so far (in their boxes, unsaved, as the music box's search
/// words: his asks 2026-11-23, "dont save it as a task just keep the letters in the type
/// box", then the same for the event's name), and the box your typing was in, which gets
/// the keys back as it opens (`typed`, read off the surface as it goes: his ask
/// 2026-11-23, "type without having to click in the same box"). A menu goes. Anything
/// new in the panel keeps its state here too.
#[derive(Default)]
pub struct Kept {
    picked: Option<Day>,
    page: Option<Details>,
    pub spots: Vec<(Id, Vector)>,
    month: Option<(i32, u32)>,
    behind: Vec<Spot>,
    ahead: Vec<Spot>,
    draft: String,
    naming: Option<(Day, u32, u32)>,
    name: String,
    pub typed: Option<Id>,
}

impl Kept {
    /// The file was read again (another app changed it): a kept page's item may be
    /// another one now, so the page goes.
    pub fn reread(&mut self) {
        self.page = None;
    }
}

/// The left panel while it shows: made on open, kept (`Kept`) and dropped once it has
/// gone back in.
pub struct Panel {
    pub id: window::Id,
    /// niri's name for its screen.
    pub output: String,
    /// Why it shows (the left edge's strip, the pointer on it, Super+C or a clock day, shut
    /// on purpose): the rule the right panel and the music box share (`crate::hold`).
    pub hold: Hold,
    /// The day picked: where it was last time (`Kept`), else today.
    pub picked: Day,
    /// You are typing in "Add a task"; what you typed (kept in its box when it shuts).
    writing: bool,
    draft: String,
    /// A new event you are naming: its day and stretch (minutes), what you typed (kept,
    /// unsaved, when it shuts).
    naming: Option<(Day, u32, u32)>,
    name: String,
    /// A press held on the hours (a drag): held open till let go.
    held: bool,
    /// The part of the sheet that takes the pointer (the drawer's), back after typing.
    pub hit: Rectangle,
    /// The menu showing, where on the sheet.
    menu: Option<(Menu, Point)>,
    /// The days that hold something (the month's dots), made again on each change.
    marks: Rc<Marks>,
    /// While the details page holds changes not yet saved: the file as it would be with
    /// them, what the month, tasks and hours show (`refresh`).
    preview: Option<Store>,
    /// The details page: shown, and the last one opened (kept while it slides away).
    showing: bool,
    details: Option<Details>,
    /// The lists' spots to put back on its first layout (`main.rs` takes them); and
    /// whether it was put back so, so the hours don't scroll to their first hour.
    pub back: Vec<(Id, Vector)>,
    reopened: bool,
    /// The box that had your typing as it shut: given the keys back on its first layout
    /// (`main.rs` takes it).
    pub typed: Option<Id>,
    /// The month shown (the month part turns it and says so: `Act::Month`); a day picked
    /// brings its own.
    month: (i32, u32),
    /// The steps the mouse's Back and Forward walk (`walk`), kept while the shell runs.
    behind: Vec<Spot>,
    ahead: Vec<Spot>,
    /// Full size (Left Panel Full Size, his picks 2026-11-26): across to the frame's
    /// right side, the week beside the month and tasks. Not kept: it always reopens
    /// small; only Super+Alt+C and Super+Shift+A open it full.
    pub full: bool,
    /// Its surface spans the screen (`main.rs` `left_surface`): from the start of a grow
    /// till a shrink is over.
    pub wide: bool,
}

impl Panel {
    /// Opened on `output` where it was when it last shut (`kept`), else on `today`.
    pub fn new(id: window::Id, output: String, key: bool, kept: Kept, today: Day, store: &Store) -> Self {
        let marks = Rc::new(store.marks());
        let writing = kept.typed == Some(tasks::field_id());
        let (draft, naming, name, held, hit, menu) = (kept.draft, kept.naming, kept.name, false, Rectangle::default(), None);
        let (picked, showing, reopened) = (kept.picked.unwrap_or(today), kept.page.is_some(), !kept.spots.is_empty());
        let (month, behind, ahead) = (kept.month.unwrap_or((picked.0, picked.1)), kept.behind, kept.ahead);
        let mut p = Self {
            id,
            output,
            hold: Hold::new(key, !key),
            picked,
            writing,
            draft,
            naming,
            name,
            held,
            hit,
            menu,
            marks,
            preview: None,
            showing,
            details: kept.page,
            back: kept.spots,
            reopened,
            typed: kept.typed,
            month,
            behind,
            ahead,
            full: false,
            wide: false,
        };
        p.refresh(store);
        p
    }

    /// The preview kept with the details page while its change waits on the three
    /// choices (his find 2026-12-04: a repeat picked showed its days only after Back, the
    /// week beside the page): the file with the change, for this day alone, or for all
    /// its days when its repeat changed.
    /// The month's dots follow. Called after everything that can change the page or the
    /// file; with no preview before or after, the dots stay as `change` made them.
    fn refresh(&mut self, store: &Store) {
        let preview = self.details.as_ref().filter(|_| self.showing).and_then(|d| {
            let set = d.lines();
            // A change waiting on its choice: shown as for all of them when its repeat
            // changed, else as for this day.
            let scope = if d.repeats && d.now.rule != d.was.rule { Scope::All } else { Scope::One };
            (!set.is_empty()).then(|| {
                let mut s = store.clone();
                s.change(d.at, d.day, scope, &refs(&set));
                s
            })
        });
        if preview.is_some() || self.preview.is_some() {
            self.marks = Rc::new(preview.as_ref().unwrap_or(store).marks());
            self.preview = preview;
        }
    }

    /// Shut: what it keeps for the next open (`Kept`; the spots come after, read off
    /// the surface: `read_kept`).
    pub fn kept(mut self) -> Kept {
        // A change waiting on its choice goes back: nothing is kept unsaved.
        self.close_menu();
        Kept {
            picked: Some(self.picked),
            page: self.details.filter(|_| self.showing),
            spots: Vec::new(),
            month: Some(self.month),
            behind: self.behind,
            ahead: self.ahead,
            draft: self.draft,
            naming: self.naming,
            name: self.name,
            typed: None,
        }
    }

    fn spot(&self, store: &Store) -> Spot {
        let page = self.details.as_ref().filter(|_| self.showing).and_then(|d| Some((store.uid(d.at)?, d.day)));
        Spot { picked: self.picked, month: self.month, page }
    }

    /// After a change from `before`: a new day picked brings its month in; a step of the
    /// trail, when it moved you (every day picked, month paged to and page opened or
    /// left, as the music box's every page and tab).
    fn stepped(&mut self, before: Spot, store: &Store) {
        if self.picked != before.picked {
            self.month = (self.picked.0, self.picked.1);
        }
        if self.spot(store) != before {
            self.behind.push(before);
            self.ahead.clear();
        }
    }

    fn trail(&mut self, back: bool) -> &mut Vec<Spot> {
        if back { &mut self.behind } else { &mut self.ahead }
    }

    /// The mouse's Back (or Forward): the step before (or after) this one, the music
    /// box's trail (his ask 2026-11-23: "make the back and fourth mouse buttons work in
    /// the left panel as well (same as the music panel)"). Typing ends as on a click off
    /// (kept); a details page showing goes Back first (its changes saved as made). A step
    /// whose item has gone since is skipped.
    pub fn walk(&mut self, back: bool, store: &mut Store) {
        while self.trail(back).last().is_some_and(|s| s.page.as_ref().is_some_and(|(uid, day)| store.find(uid, *day).is_none())) {
            self.trail(back).pop();
        }
        let Some(to) = self.trail(back).last().cloned() else { return };
        let here = self.spot(store);
        self.keep(store);
        self.named(store);
        self.menu = None;
        if self.showing {
            self.back(store);
            if self.showing {
                return;
            }
        }
        self.trail(back).pop();
        self.trail(!back).push(here);
        (self.picked, self.month) = (to.picked, to.month);
        if let Some((uid, day)) = &to.page
            && let Some(d) = store.find(uid, *day).and_then(|at| Details::open(store, at, *day, to.picked))
        {
            (self.details, self.showing) = (Some(d), true);
        }
        self.refresh(store);
    }

    fn page(&mut self) -> Option<&mut Details> {
        if self.showing { self.details.as_mut() } else { None }
    }

    /// Open as every panel is (`Hold::open`), while you hold a press on the hours, and
    /// at full size (his pick 2026-11-26: it stays till Esc, a key or its button).
    /// Your typing no longer holds it (his ask 2026-11-23): the screen-wide see-through
    /// sheet that caught a click off is gone.
    pub fn open(&self) -> bool {
        self.hold.open(self.held || self.full)
    }

    /// It takes the keys: as every panel does (`Hold::keys`), and always at full size,
    /// where it covers the windows (Esc must reach it with the pointer on the bar).
    pub fn keys(&self) -> bool {
        self.hold.keys() || (self.full && self.open())
    }

    /// Full size or back to small; back to small it is held again as if just opened by
    /// its shortcut, so a pointer resting where the week was can't shut it at once.
    pub fn resize(&mut self, full: bool) {
        if self.full && !full {
            self.hold.again();
        }
        self.full = full;
    }

    /// Super+C: shut when it shows (true), else held again (`Hold::press`).
    pub fn press(&mut self) -> bool {
        self.hold.press(self.held)
    }

    /// A clock day: held on that day. A details page left open goes Back first (its
    /// changes saved as made).
    pub fn show(&mut self, day: Day, store: &mut Store) {
        let before = self.spot(store);
        self.hold.again();
        if self.showing {
            self.back(store);
        }
        if !self.showing {
            self.picked = day;
        }
        self.refresh(store);
        self.stepped(before, store);
    }

    /// Esc: a menu closes, else what you typed goes (a new event with it), else the
    /// details page goes Back (saving), else the panel shuts.
    pub fn escape(&mut self, store: &mut Store) {
        if self.menu.is_some() {
            return self.close_menu();
        }
        if self.showing && self.naming.is_none() && !self.writing {
            let before = self.spot(store);
            self.back(store);
            self.refresh(store);
            return self.stepped(before, store);
        }
        if self.naming.take().is_some() {
            self.name.clear();
            return;
        }
        if self.writing {
            self.writing = false;
            self.draft.clear();
            return;
        }
        self.hold.shut = true;
    }

    /// What the insides asked for; the saved file changed through `store`; where it
    /// took you, a step of the trail (`walk`).
    pub fn act(&mut self, mut act: Act, store: &mut Store, timer: &mut Timer) -> Task<Act> {
        // A preview's blocks are named in the file by their `UID`: its places differ
        // where a repeat turned off drops the run's one-day changes.
        if let (Some(shown), Some((at, day))) = (&self.preview, act.block()) {
            match shown.uid(*at).map_or(Some(*at), |uid| store.find(&uid, day)) {
                Some(file) => *at = file,
                None => return Task::none(),
            }
        }
        let before = self.spot(store);
        let task = self.handle(act, store, timer);
        self.refresh(store);
        self.stepped(before, store);
        task
    }

    fn handle(&mut self, act: Act, store: &mut Store, timer: &mut Timer) -> Task<Act> {
        // Every act the hours send on a release (`day.rs` `let_go`) ends the press held on
        // them, in this one place: Open once didn't, so the panel stayed open after a
        // block's details page, the pointer long gone (his find 2026-11-22).
        if matches!(act, Act::New(..) | Act::Open(..) | Act::Move(..) | Act::Stretch(..) | Act::Begin(..) | Act::Let) {
            self.held = false;
        }
        match act {
            // Its month comes with it, even when it was picked already (the title's today
            // from another month: his find 2026-11-23).
            Act::Day(day) => {
                self.keep(store);
                (self.picked, self.month) = (day, (day.0, day.1));
            }
            // A page showing goes Back first (his find 2026-12-04: a block opened over it
            // threw its unsaved changes away, the old repeat came back); found again by its
            // `UID`, as Back's save can make that day a block of its own.
            Act::Open(at, day) => {
                self.keep(store);
                let uid = store.uid(at);
                if self.showing {
                    self.back(store);
                }
                let Some(at) = uid.map_or(Some(at), |uid| store.find(&uid, day)) else { return Task::none() };
                if let Some(d) = Details::open(store, at, day, self.picked) {
                    self.picked = d.now.day.unwrap_or(self.picked);
                    (self.details, self.showing) = (Some(d), true);
                }
            }
            Act::Month(month) => self.month = month,
            Act::Size => self.resize(!self.full),
            Act::Back => self.back(store),
            Act::List(field @ (Field::Start | Field::End | Field::Time)) => {
                let Some(d) = self.page() else { return Task::none() };
                let min = d.minutes(field);
                self.menu = Some((Menu::Time(typed::Typed::new(field, min)), drop::pointer()));
                return operation::focus(typed::hour_id());
            }
            Act::Hour(s) => {
                if let Some((Menu::Time(t), _)) = &mut self.menu
                    && t.hour(s)
                {
                    return operation::focus(typed::minute_id());
                }
            }
            Act::HourDone => {
                if let Some((Menu::Time(t), _)) = &mut self.menu
                    && t.hour_done()
                {
                    return operation::focus(typed::minute_id());
                }
            }
            Act::Minute(s) => {
                if let Some((Menu::Time(t), _)) = &mut self.menu {
                    t.minute(s);
                }
            }
            Act::Half(pm) => {
                if let Some((Menu::Time(t), _)) = &mut self.menu {
                    t.half(pm);
                }
            }
            Act::List(Field::Date) => {
                let Some(d) = self.page() else { return Task::none() };
                let day = d.now.day.unwrap_or(self.picked);
                self.menu = Some((Menu::Date(day, (day.0, day.1)), drop::pointer()));
            }
            Act::DateDay(day) => {
                if let Some((Menu::Date(picked, shown), _)) = &mut self.menu {
                    (*picked, *shown) = (day, (day.0, day.1));
                }
            }
            Act::DatePage(month) => {
                if let Some((Menu::Date(_, shown), _)) = &mut self.menu {
                    *shown = month;
                }
            }
            // The item's new day, the month brought to it.
            Act::Dated => {
                if let Some((Menu::Date(day, _), _)) = self.menu.take()
                    && let Some(d) = self.page()
                {
                    d.act(Act::Day(day), day);
                    (self.picked, self.month) = (day, (day.0, day.1));
                }
                self.save_page(store);
            }
            Act::List(field) => {
                let Some(d) = self.page() else { return Task::none() };
                let (_, at) = d.list(field);
                self.menu = Some((Menu::List(field), drop::pointer()));
                return drop::show(at);
            }
            Act::Title(_) | Act::AllDay(_) | Act::HasDay(_) | Act::Start(_) | Act::End(_) | Act::Time(_) | Act::Repeat(_) | Act::Remind(_) | Act::Notes(_) => {
                if !matches!(act, Act::Title(_) | Act::Notes(_)) {
                    self.menu = None;
                }
                let picked = self.picked;
                if let Some(d) = self.page() {
                    d.act(act, picked);
                }
                self.save_page(store);
            }
            Act::Trash => {
                let Some(d) = self.page() else { return Task::none() };
                let (at, day, task) = (d.at, d.day, d.task);
                if d.repeats {
                    self.menu = Some((Menu::Scope(Pending::Delete(at, day), true, task), drop::pointer()));
                } else {
                    self.change(store, |s| s.delete(at, day, Scope::One));
                    self.close(false);
                }
            }
            Act::Scope(scope) => {
                if let Some((Menu::Scope(pending, ..), _)) = self.menu.take() {
                    let kept = matches!(pending, Pending::Change(..));
                    match pending {
                        Pending::Change(at, day, set) => self.change(store, |s| {
                            s.change(at, day, scope, &refs(&set));
                        }),
                        Pending::Delete(at, day) => self.change(store, |s| s.delete(at, day, scope)),
                        // The page's new repeat saved with it; the page stays.
                        Pending::Page => {
                            self.save_with(store, scope);
                            return Task::none();
                        }
                    }
                    if self.showing {
                        self.close(kept);
                    }
                }
            }
            Act::SaveAs(scope) => self.save_with(store, scope),
            Act::Draft(text) => (self.draft, self.writing) = (text, true),
            // Saved; the field stays yours for the next.
            Act::Submit => self.add(store),
            Act::Held => self.held = true,
            Act::Let => {}
            // Named in its box, which takes your typing at once.
            Act::New(day, start, end) => {
                (self.naming, self.name) = (Some((day, start, end)), String::new());
                return operation::focus(day::name_id());
            }
            Act::Move(at, day, by) => {
                if let Some(i) = store.get(at, day) {
                    let times = [("DTSTART", i.start), ("DTEND", i.end)].into_iter().filter_map(|(key, w)| Some((key.to_string(), Some(day::later(w?, by).text())))).collect();
                    self.edit(store, &i, day, times);
                }
            }
            Act::Stretch(at, day, end) => {
                if let Some(i) = store.get(at, day) {
                    self.edit(store, &i, day, vec![("DTEND".into(), Some(day::when(day, end as i64).text()))]);
                }
            }
            // Its top pulled: the start alone, the end kept.
            Act::Begin(at, day, start) => {
                if let Some(i) = store.get(at, day) {
                    self.edit(store, &i, day, vec![("DTSTART".into(), Some(day::when(day, start as i64).text()))]);
                }
            }
            Act::Scroll(by) => return operation::scroll_by(day::scroll_id(), AbsoluteOffset { x: 0.0, y: by }),
            Act::Name(text) => self.name = text,
            Act::Named => self.named(store),
            Act::Tick(at, day, done) => self.change(store, |s| s.tick(at, day, done)),
            Act::Menu(at, day) => self.menu = Some((Menu::Item(at, day), drop::pointer())),
            // One day of a repeating item: the menu turns into the three choices.
            Act::Delete => {
                if let Some((Menu::Item(at, day), point)) = self.menu.take() {
                    match store.get(at, day) {
                        Some(i) if i.repeats => self.menu = Some((Menu::Scope(Pending::Delete(at, day), true, i.task), point)),
                        _ => self.change(store, |s| s.delete(at, day, Scope::One)),
                    }
                }
            }
            Act::Duplicate => {
                if let Some((Menu::Item(at, day), _)) = self.menu.take() {
                    self.change(store, |s| {
                        s.duplicate(at, day);
                    });
                }
            }
            Act::CloseMenu => self.close_menu(),
            Act::Clock(face::CLICK) => timer.click(timer::now()),
            Act::Clock(_) => self.menu = Some((Menu::Clock, drop::pointer())),
            Act::Run(kind) => {
                self.menu = None;
                timer.start(kind, None, timer::now());
            }
            Act::Stop => {
                self.menu = None;
                timer.stop();
            }
            // A task: the last kind, under its name; an event: to its end.
            Act::StartTimer => {
                if let Some((Menu::Item(at, day), _)) = self.menu.take()
                    && let Some(i) = store.get(at, day)
                {
                    let now = timer::now();
                    let timed = Timed { at, day, name: i.name.clone(), uid: store.uid(at).unwrap_or_default() };
                    match end(&i, now) {
                        _ if i.task => timer.start(timer.last, Some(timed), now),
                        Some(end) if end > now => timer.start_event(timed, end),
                        _ => {}
                    }
                }
            }
            // `field::focused` answers for a box not shown (the name box, most of the time).
            Act::Pressed => return mp_ui::field::focused(tasks::field_id()).then(|task| mp_ui::field::focused(day::name_id()).map(move |name| Act::Focused(task, name))),
            Act::Focused(task, name) => {
                if !name {
                    self.named(store);
                }
                if task {
                    self.writing = true;
                } else {
                    self.keep(store);
                }
            }
        }
        Task::none()
    }

    /// A change to a shown item: at once, or for one day of a repeating one after the
    /// three choices (until then it shows as it was).
    fn edit(&mut self, store: &mut Store, i: &Item, day: Day, set: Vec<(String, Option<String>)>) {
        if i.repeats {
            self.menu = Some((Menu::Scope(Pending::Change(i.at, day, set), true, i.task), drop::pointer()));
        } else {
            self.change(store, |s| {
                s.change(i.at, day, Scope::One, &refs(&set));
            });
        }
    }

    /// The menu closed with nothing picked; a new repeat waiting on its two choices goes
    /// back (Google's Cancel).
    fn close_menu(&mut self) {
        if let Some((Menu::Scope(Pending::Page, ..), _)) = self.menu.take()
            && let Some(d) = self.page()
        {
            d.now.rule = d.was.rule.clone();
        }
    }

    /// Each change on the page saved as made (his ask 2026-12-04: "have each change to
    /// anything save automatically per thing changed"): a one-time item's at once; a
    /// repeating item's when one of the three buttons in Delete's place is pressed
    /// (`Act::SaveAs`; leaving first saves it for this day, his pick), a new repeat asking
    /// its own two choices as it is picked (Google's way, his ask). While those wait,
    /// later changes wait with them.
    fn save_page(&mut self, store: &mut Store) {
        if matches!(self.menu, Some((Menu::Scope(Pending::Page, ..), _))) {
            return;
        }
        let Some(d) = self.page() else { return };
        if d.lines().is_empty() {
            return;
        }
        if !d.repeats {
            return self.save_with(store, Scope::One);
        }
        if d.now.rule != d.was.rule {
            let task = d.task;
            self.menu = Some((Menu::Scope(Pending::Page, false, task), drop::pointer()));
        }
    }

    /// The page's changes saved by `scope`; the page goes on with the block now standing
    /// for its day. A one-time item made to repeat here asks at its next change, as any
    /// repeating one (his find 2026-12-04: "all of the breakfast events being renamed").
    fn save_with(&mut self, store: &mut Store, scope: Scope) {
        let Some(d) = self.page() else { return };
        let (set, at, day) = (d.lines(), d.at, d.day);
        if set.is_empty() {
            return;
        }
        let mut now = at;
        self.change(store, |s| now = s.change(at, day, scope, &refs(&set)));
        let Some(d) = self.page() else { return };
        (d.at, d.was) = (now, d.now.clone());
        d.repeats = store.get(now, day).is_some_and(|i| i.repeats);
    }

    /// Back from the details page (or any way off it): a new repeat waiting on its choice
    /// goes back; a change waiting on the three buttons is saved for this day (his pick
    /// 2026-12-04).
    fn back(&mut self, store: &mut Store) {
        self.close_menu();
        self.save_with(store, Scope::One);
        self.close(true);
    }

    /// The page slides away; the month back on its day, or on the item's new one.
    fn close(&mut self, kept: bool) {
        self.showing = false;
        self.menu = None;
        if let Some(d) = &self.details {
            self.picked = match d.now.day {
                Some(on) if kept && d.now.day != d.opened => on,
                _ => d.from,
            };
        }
    }

    /// Your typing ended by a click off the field: what you typed is kept (his pick
    /// 2026-11-22, Google Tasks' way).
    fn keep(&mut self, store: &mut Store) {
        if self.writing {
            self.add(store);
            self.writing = false;
        }
    }

    /// The new event's naming ended (Enter, or a click off its box, as a task's): saved
    /// with what you typed; with nothing typed, no event.
    fn named(&mut self, store: &mut Store) {
        let Some((on, start, end)) = self.naming.take() else { return };
        let typed = std::mem::take(&mut self.name);
        let name = typed.trim();
        if name.is_empty() {
            return;
        }
        let (from, to) = (day::when(on, start as i64).text(), day::when(on, end as i64).text());
        self.change(store, |s| {
            s.add(false, &[("SUMMARY", Some(ics::escape(name))), ("DTSTART", Some(from)), ("DTEND", Some(to))]);
        });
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

/// An event's end in the world's time (none all day, or with no end).
fn end(i: &Item, now: i64) -> Option<i64> {
    let e = i.end?;
    Some(timer::world(e.day, e.min?, now))
}

/// Where the panel rests on a screen: against its left edge, `side::WIDTH` wide, from
/// under the bar's boxes to its bottom (`drawer::left_column`, the right panel's mirror).
pub fn column(frame: &Frame) -> Rectangle {
    drawer::left_column(frame, side::WIDTH)
}

/// Where the panel rests on a screen as it is: its column, or at full size across to the
/// frame's right side (`drawer::left_full`).
pub fn rest(p: &Panel, frame: &Frame) -> Rectangle {
    if p.full { drawer::left_full(frame) } else { column(frame) }
}

/// The panel: the month, the day's tasks and its hours, each in a `ground` box as wide
/// as the right panel's, the hours filling down to the panel's bottom; a menu on the
/// drawer's own layer over them (a `stack` over the drawer told it the pointer had left
/// while over the menu, and the panel shut: iced's `Stack` levitates lower layers).
/// At full size (his pick 2026-11-26, frame 10 of the drawing page) the month and
/// tasks stay as the left column, the tasks box filling down (the details page slides
/// over it, so the hours stay in view), and the hours fill the rest.
/// `now`: today and the minute.
#[allow(clippy::too_many_arguments)]
pub fn view<'a, M: 'a>(
    p: &'a Panel,
    store: &Store,
    timer: &Timer,
    (today, minute): (Day, u32),
    colours: Colours,
    arrows: &[image::Handle; 2],
    pictures: &'a Pictures,
    screen: Size,
    on_event: impl Fn(drawer::Event) -> M + 'a,
    on: fn(Act) -> M,
) -> Element<'a, M> {
    let width = side::inside() - 2.0 * style::PANEL_PAD;
    // The timer's clock as tall as the compact month beside it, the month the rest of the
    // width (picture 3's layout, no line between).
    let face_side = month::small_height();
    let [prev, next] = &pictures.arrows;
    let month = Calendar { today, picked: Some(p.picked), month: Some(p.month), width: Some(width - face_side - style::PANEL_PAD), marks: Some(p.marks.clone()), small: true, days: true, colours, prev: prev.clone(), next: next.clone() };
    let month = menu::embed(month, |i| match month::pick(i) {
        month::Pick::Day(day) => Act::Day(day),
        month::Pick::Page(m) => Act::Month(m),
    });
    let face = menu::embed(face::Face { run: timer.run.clone(), last: timer.last, side: face_side, colours }, Act::Clock);
    let month: Element<'a, Act> = Row::with_children([face.into(), month.into()]).spacing(style::PANEL_PAD).into();
    let file = store;
    let store = p.preview.as_ref().unwrap_or(store);
    // The item the timer times wears its picture (pick 18): on a task's row, on an event's block.
    let timed = timer.run.as_ref().and_then(|r| r.timed.as_ref());
    let mark = |ink| pictures.timer.tinted(style::ICON, ink);
    let list = tasks::view(tasks::rows(store, p.picked, today), &p.draft, p.writing, &pictures.plus, &pictures.check, colours, width, timed.map(|t| (t, mark(colours.on_surface_variant))));
    let frame = Frame::read(screen);
    let rest = rest(p, &frame);
    // At full size the hours take what the left column leaves.
    let wide = if p.full { rest.width - 2.0 * drawer::PAD - side::inside() - mp_ui::style::SECTION_GAP - 2.0 * style::PANEL_PAD } else { width };
    // At full size the picked day's week, Monday first (the month's rows).
    let shown: Vec<Day> = if p.full { (0..7).map(|i| ics::day_of(ics::serial(p.picked) - ics::weekday(p.picked) as i64 + i)).collect() } else { vec![p.picked] };
    let hours = day::view(shown.into_iter().map(|d| (d, store.on(d))).collect(), p.picked, (today, minute), p.naming, &p.name, colours, wide, !p.reopened, timed.map(|t| (t.clone(), mark(colours.on_primary))));
    let card = |inside: Element<'a, Act>| mp_ui::card::section(container(inside).padding(style::PANEL_PAD).center_x(side::inside()), &colours);
    // The tasks give `tasks::ROOM` of the sides to their rows' hover patches.
    let tasks_card = |inside: Element<'a, Act>| mp_ui::card::section(container(inside).padding([style::PANEL_PAD, style::PANEL_PAD - tasks::ROOM]).center_x(side::inside()), &colours);
    // The hours box, its corner button growing or shrinking the panel (step 2).
    let hours_box =
        |hours: Container<'a, Act>| mp_ui::card::notched(hours.padding(iced::Padding { top: style::PANEL_PAD, ..mp_ui::scroll::margin() }).height(Length::Fill), mp_ui::press::picture(&pictures.size[p.full as usize], Act::Size), &colours);
    // The details page beside the boxes under the month, which slide over to it.
    let page: Element<'a, Act> = match &p.details {
        Some(d) => card(details::view(d, &pictures.back, &pictures.trash, &pictures.ways, colours)).height(Length::Fill).into(),
        None => space().into(),
    };
    let insides: Element<'a, Act> = if p.full {
        let lower = mp_ui::slide::slide(vec![tasks_card(list).height(Length::Fill).into(), page], p.showing as usize).gap(mp_ui::style::SECTION_GAP);
        let left = Column::with_children([card(month.into()).into(), lower.into()]).spacing(mp_ui::style::SECTION_GAP).width(side::inside()).height(Length::Fill);
        Row::with_children([left.into(), hours_box(container(hours).width(Length::Fill))]).spacing(mp_ui::style::SECTION_GAP).height(Length::Fill).into()
    } else {
        let lower = [tasks_card(list).max_height(tasks::tallest() + 2.0 * style::PANEL_PAD).into(), hours_box(container(hours).center_x(side::inside()))];
        let lower: Element<'a, Act> = Column::with_children(lower).spacing(mp_ui::style::SECTION_GAP).height(Length::Fill).into();
        let lower = mp_ui::slide::slide(vec![lower, page], p.showing as usize).gap(mp_ui::style::SECTION_GAP);
        Column::with_children([card(month.into()).into(), lower.into()]).spacing(mp_ui::style::SECTION_GAP).height(Length::Fill).into()
    };
    // The menu at the pointer, in the layer's places (from the content's corner), kept
    // inside the panel's column (the part taking the pointer).
    // A box centred over the panel's column (the left one at full size), as Material's
    // dialog sits on its window; a click off it closes it.
    let boxed = |card: Element<'a, Act>| -> Element<'a, M> {
        let corner = drawer::left_corner(rest);
        let tall = rest.y + rest.height - style::BAR - corner.y;
        let placed = container(iced::widget::opaque(card)).center_x(side::inside()).center_y(tall);
        let off: Element<'a, Act> = iced::widget::mouse_area(container(placed).width(Length::Fill).height(Length::Fill)).on_press(Act::CloseMenu).on_right_press(Act::CloseMenu).into();
        off.map(on)
    };
    let pop: Element<'a, M> = match p.menu.as_ref().filter(|_| p.open()) {
        Some((Menu::Time(t), _)) => boxed(typed::view(t, p.details.as_ref().map_or(0, |d| d.minutes(Field::Start)), colours)),
        Some((Menu::Date(day, shown), _)) => boxed(typed::date(*day, *shown, today, colours, arrows)),
        Some((menu, at)) => {
            let line = |icon: &Pair, label, picked, pick| drop::Row { icon: icon.clone(), label, after: None, picked, pick };
            let row = |icon: &Pair, label, pick| drop::Item::Row(line(icon, label, false, pick));
            // Out of reach: greyed (Material's disabled menu item).
            let maybe = |live: bool, r| if live { drop::Item::Row(r) } else { drop::Item::Greyed(r) };
            let items = match menu {
                // Start Timer greyed on a past or all-day event.
                Menu::Item(at, day) => {
                    let now = timer::now();
                    let live = file.get(*at, *day).is_some_and(|i| i.task || end(&i, now).is_some_and(|e| e > now));
                    vec![row(&pictures.trash, "Delete", Act::Delete), row(&pictures.copy, "Duplicate", Act::Duplicate), maybe(live, line(&pictures.timer, "Start Timer", false, Act::StartTimer))]
                }
                // The kinds, the countdowns under their name, Stop; the kind running (or
                // last run) picked.
                Menu::Clock => {
                    let kind = timer.run.as_ref().map_or(timer.last, |r| r.kind);
                    let mut items = vec![
                        drop::Item::Row(line(&pictures.timer, "Pomodoro", kind == Kind::Pomodoro, Act::Run(Kind::Pomodoro))),
                        drop::Item::Row(line(&pictures.stopwatch, "Count Up", kind == Kind::Up, Act::Run(Kind::Up))),
                        drop::Item::Header("Countdown"),
                    ];
                    items.extend(timer::LENGTHS.iter().map(|&(m, label)| drop::Item::Plain(drop::Plain { label, picked: kind == Kind::Countdown(m), pick: Act::Run(Kind::Countdown(m)) })));
                    items.push(drop::Item::Section);
                    items.push(maybe(timer.run.is_some(), line(&pictures.stop, "Stop", false, Act::Stop)));
                    items
                }
                Menu::Scope(_, one, task) => details::scopes(*one, *task),
                Menu::List(field) => p.details.as_ref().map(|d| d.list(*field).0).unwrap_or_default(),
                Menu::Time(_) | Menu::Date(..) => Vec::new(),
            };
            let corner = drawer::left_corner(rest);
            let room = Size::new(rest.x + rest.width - corner.x, rest.y + rest.height - style::BAR - corner.y);
            let at = drop::at_pointer(&items, *at - corner, room);
            drop::layer(items, Some(&pictures.mark), colours, at, room, Act::CloseMenu).map(on)
        }
        None => space().into(),
    };
    drawer::drawer(insides.map(on), p.open(), screen, colours, on_event).left().full(p.full).over(pop).into()
}

/// Where reminders have got to: this clock's minute and the world's (minutes since 1970).
pub struct Reminded {
    local: i64,
    real: i64,
}

fn minutes_now() -> (i64, i64) {
    let now = clock::now();
    let real = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) / 60;
    (ics::serial(now.date()) * 1440 + now.minute() as i64, real)
}

impl Reminded {
    /// From now: reminders already past when the shell starts are skipped.
    pub fn new() -> Self {
        let (local, real) = minutes_now();
        Self { local, real }
    }
}

/// Each minute (the shell's clock tick): what reminds you now becomes a notice, its name
/// over its time ("9 AM – 10 AM", "Tomorrow, 9 AM", "Today").
pub fn remind(store: &Store, last: &mut Reminded) {
    let (local, real) = minutes_now();
    let today = day_of(local.div_euclid(1440));
    for i in due(store, last, local, real) {
        notices::post("Calendar", &i.name, &when_words(&i, today));
    }
}

/// What reminds you at minute `local` of this clock (`real` of the world's). Only forward
/// on this clock, so the hour the clocks go back reminds once and the hour they skip
/// reminds at the jump; after a gap in the world's time (the PC off or asleep) only this
/// minute's: the ones missed are skipped (his pick 2026-11-22).
fn due(store: &Store, last: &mut Reminded, local: i64, real: i64) -> Vec<Item> {
    let from = if real - last.real > 2 { (local - 1).max(last.local) } else { last.local };
    *last = Reminded { local: last.local.max(local), real };
    if local > from { store.alarms(from, local) } else { Vec::new() }
}

/// An item's time as a notice says it, its day only when not today.
fn when_words(i: &Item, today: Day) -> String {
    let Some(s) = i.start else { return String::new() };
    let day = if s.day == today {
        None
    } else if s.day == ics::plus(today, 1) {
        Some("Tomorrow".to_string())
    } else {
        Some(format!("{} {}", tasks::MONTHS[s.day.1 as usize], s.day.2))
    };
    let time = s.min.map(|m| match i.end.and_then(|e| e.min).filter(|_| !i.task) {
        Some(e) => format!("{} \u{2013} {}", tasks::clock(m), tasks::clock(e)),
        None => tasks::clock(m),
    });
    match (day, time) {
        (Some(d), Some(t)) => format!("{d}, {t}"),
        (Some(d), None) => d,
        (None, Some(t)) => t,
        (None, None) => "Today".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timer saved only in the test's own folder.
    fn scratch_timer() -> Timer {
        Timer::read(std::env::temp_dir().join(format!("mp-calendar-timer-{}", std::process::id())))
    }

    #[test]
    fn reminders_once_through_clock_changes_and_none_after_sleep() {
        let path = std::env::temp_dir().join(format!("mp-calendar-remind-{}.ics", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::load(path);
        // 1:30 AM on the night the clocks go back (1 November 2026), 2:30 AM on the one they skip (8 March).
        for (name, start) in [("Back", "20261101T013000"), ("Skipped", "20260308T023000")] {
            s.add(false, &[("SUMMARY", Some(name.into())), ("DTSTART", Some(start.into())), ("VALARM", Some("PT0M".into()))]);
        }
        let m = |d: Day, min: i64| ics::serial(d) * 1440 + min;
        let ticks = |last: &mut Reminded, list: &[(i64, i64)]| list.iter().flat_map(|&(local, real)| due(&s, last, local, real)).map(|i| i.name).collect::<Vec<_>>();
        // 1:29 to 1:59, then 1:00 to 1:31 again: once.
        let (nov1, mar8) = ((2026, 10, 1), (2026, 2, 8));
        let night: Vec<_> = (89..120).map(|min| (m(nov1, min), min)).chain((60..92).map(|min| (m(nov1, min), min + 60))).collect();
        assert_eq!(ticks(&mut Reminded { local: m(nov1, 88), real: 88 }, &night), ["Back"]);
        // 1:59, then 3:00 a minute later: at the jump.
        assert_eq!(ticks(&mut Reminded { local: m(mar8, 119), real: 0 }, &[(m(mar8, 180), 1)]), ["Skipped"]);
        // Asleep from 1:00 to 3:00: only the minute it wakes.
        assert!(ticks(&mut Reminded { local: m(mar8, 60), real: 0 }, &[(m(mar8, 180), 120)]).is_empty());
    }

    /// Typing in "Add a task" and naming a new event, then the pointer off the panel (it
    /// shuts) and back: the words are in their boxes again and nothing was saved (round 4
    /// had saved both as the pointer left).
    #[test]
    fn leaving_keeps_typed_words_unsaved() {
        let path = std::env::temp_dir().join(format!("mp-calendar-leave-{}.ics", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::load(path.clone());
        let today = (2026, 10, 23);
        let mut p = Panel::new(window::Id::unique(), "DP-1".into(), false, Kept::default(), today, &s);
        for act in [Act::Draft("milk".into()), Act::New(today, 540, 600), Act::Name("lunch".into())] {
            let _ = p.act(act, &mut s, &mut scratch_timer());
        }
        let p = Panel::new(window::Id::unique(), "DP-1".into(), false, p.kept(), today, &s);
        assert_eq!((p.draft.as_str(), p.naming, p.name.as_str()), ("milk", Some((today, 540, 600)), "lunch"));
        assert!(s.on(today).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// His asks 2026-12-04: each change on a page saved as made; a repeating item's waits on
    /// the three buttons in Delete's place (leaving saves it for that day), a new repeat
    /// asks its own two (closed unpicked, it goes back); while one waits the boxes show it,
    /// a block clicked in that preview named in the file by its `UID` (a repeat turned off
    /// drops the run's one-day changes, moving the blocks after them).
    #[test]
    fn a_page_saves_each_change_and_a_repeating_one_asks_once() {
        let path = std::env::temp_dir().join(format!("mp-calendar-save-{}.ics", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::load(path.clone());
        let (mon, tue, wed) = ((2026, 10, 23), (2026, 10, 24), (2026, 10, 25));
        let names = |s: &Store, day| s.on(day).into_iter().map(|i| i.name).collect::<Vec<_>>();
        let act = |p: &mut Panel, s: &mut Store, a: Act| drop(p.act(a, s, &mut scratch_timer()));
        let tea = s.add(false, &[("SUMMARY", Some("Tea".into())), ("DTSTART", Some("20261123T090000".into())), ("DTEND", Some("20261123T093000".into()))]);
        let mut p = Panel::new(window::Id::unique(), "DP-1".into(), false, Kept::default(), mon, &s);
        // A one-time item: saved at once; made daily here, its next change waits on the
        // three buttons (his find: a rename went to every day, unasked).
        act(&mut p, &mut s, Act::Open(tea, mon));
        act(&mut p, &mut s, Act::Day(wed));
        assert_eq!((p.picked, p.details.as_ref().unwrap().now.day), (wed, Some(mon)));
        act(&mut p, &mut s, Act::Repeat(1));
        // Every day now, so it marks no day (his ask 2026-12-08), its own Monday neither.
        assert!(p.menu.is_none() && p.preview.is_none() && names(&s, tue) == ["Tea"] && !p.marks.has(mon));
        act(&mut p, &mut s, Act::Title("Green tea".into()));
        assert!(p.menu.is_none() && p.details.as_ref().unwrap().waiting() && names(&s, tue) == ["Tea"]);
        act(&mut p, &mut s, Act::SaveAs(Scope::All));
        assert!(!p.details.as_ref().unwrap().waiting() && names(&s, tue) == ["Green tea"]);
        act(&mut p, &mut s, Act::Back);
        // Renamed on Tuesday, shown there at once, then left unpicked: saved for that day.
        act(&mut p, &mut s, Act::Open(tea, tue));
        act(&mut p, &mut s, Act::Title("Mint".into()));
        assert_eq!(names(p.preview.as_ref().unwrap(), tue), ["Mint"]);
        act(&mut p, &mut s, Act::Back);
        assert!(names(&s, tue) == ["Mint"] && names(&s, wed) == ["Green tea"]);
        // Tuesday's own block: a reminder saved for it by its button.
        let mint = s.on(tue)[0].at;
        act(&mut p, &mut s, Act::Open(mint, tue));
        act(&mut p, &mut s, Act::Remind(Some(-10)));
        act(&mut p, &mut s, Act::SaveAs(Scope::One));
        assert_eq!((s.on(tue)[0].remind.clone(), s.on(wed)[0].remind.is_empty()), (vec![-10], true));
        act(&mut p, &mut s, Act::Back);
        // Lunch after Tuesday's change in the file. The repeat off from Monday: its two
        // choices asked; the preview drops Tuesday, so Lunch's place there is one less.
        let lunch = s.add(false, &[("SUMMARY", Some("Lunch".into())), ("DTSTART", Some("20261125T120000".into())), ("DTEND", Some("20261125T130000".into()))]);
        act(&mut p, &mut s, Act::Open(tea, mon));
        act(&mut p, &mut s, Act::Repeat(0));
        assert!(matches!(p.menu, Some((Menu::Scope(Pending::Page, false, false), _))));
        let shown = p.preview.as_ref().unwrap().on(wed);
        assert_eq!((shown.len(), shown[0].name.as_str()), (1, "Lunch"));
        assert_ne!(shown[0].at, lunch);
        act(&mut p, &mut s, Act::Open(shown[0].at, wed));
        assert_eq!(p.details.as_ref().map(|d| d.at), Some(lunch));
        assert_eq!(names(&s, wed), ["Green tea", "Lunch"], "the unanswered repeat went back");
        // All of them: saved at once; the date box moves Lunch and brings the month to it.
        act(&mut p, &mut s, Act::Open(tea, mon));
        act(&mut p, &mut s, Act::Repeat(0));
        act(&mut p, &mut s, Act::Scope(Scope::All));
        assert!(p.menu.is_none() && names(&s, tue).is_empty() && names(&s, mon) == ["Green tea"]);
        // Tuesday's change dropped with the repeat: Lunch is a place up now.
        let lunch = s.on(wed)[0].at;
        act(&mut p, &mut s, Act::Open(lunch, wed));
        act(&mut p, &mut s, Act::List(Field::Date));
        act(&mut p, &mut s, Act::DateDay(tue));
        act(&mut p, &mut s, Act::Dated);
        assert_eq!((p.picked, names(&s, tue)), (tue, vec!["Lunch".to_string()]));
        let _ = std::fs::remove_file(&path);
    }
}
