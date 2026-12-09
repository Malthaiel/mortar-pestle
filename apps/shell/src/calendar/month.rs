//! The clock's month calendar (M&P Shell plan, step 1; first his Windows calendar 1-1,
//! `web/src/components/planner/MiniMonthPicker.jsx`): Material's date picker since
//! Material Look app step 4 (his picks 2026-12-04, off two compare pages). Compose's
//! `DatePicker.kt` grid at the sheet's pinned commit: each day a `DAY` face in a `CELL`,
//! the cells spread evenly across the width (`Arrangement.SpaceEvenly`), the weekday row
//! one cell tall. His changes to it: every day a rounded square (`CORNER_MEDIUM`, Material's
//! square icon button, over Google's circles); our text sizes and weight (numbers body 14
//! bold, weekdays "Mon" 12 bold in `outline`); Google's header (the month name at the
//! left, both arrows at the right, each in a cell, no face) at our `CONTROL` tall (Google:
//! 56); the days of the months either side kept, greyed at `DISABLED` (Google hides them;
//! a click still brings their month in). Each day, arrow and the name is drawn as a
//! `press::button` (his ask 2026-12-04, "like the ones that change corner roundness when
//! clicked"): Material's state layer at once in its ink (`HOVER`, `PRESS` while held),
//! corners easing to `CORNER_SMALL` while held (`press::Corners`; Material's small icon
//! button's pressed shape), acting on a release over the spot it was pressed on; a new
//! spot under the pointer asks for a picture (`Reply::Redraw`). The picked day `primary` /
//! `on_primary`; today, when not picked, filled tonal (`secondary_container` /
//! `on_secondary_container`: his ask 2026-12-04, "i dont like that the current day is just
//! an outline - make it full", over Google's 1 `primary` line; tonal so it never reads as
//! the pick).
//!
//! Kept from before: the wheel, the arrows or the month name (back to today) change the
//! month, which slides out and fades while the next slides in (Caelestia's dashboard
//! calendar, @b51fdb3 `modules/dashboard/dash/Calendar.qml`); a day that holds something
//! wears a mark (`store::Marks`); the clock menu's days take no
//! click and show no patch while the calendar is switched off in Settings (`days`). Its
//! day maths are `ics.rs`'s, the one copy. A day clicked (`Reply::Pick`, its
//! `ics::serial`) opens the left panel on that day from the clock menu; in the panel it
//! picks the day, and a day of another month brings that month in.
//!
//! In the left panel it is compact (`small`), beside the timer's clock in one box
//! (Calendar Timer plan pick 3, the numbers its test page drew, his "Build it"
//! 2026-12-08, his picture 3's layout): every row `ROW` tall, the cells sharing the width
//! with no gaps, day faces `COMPACT.day` (corners 6, 4 while held), numbers 12 bold, the
//! weekdays' first letters, "Dec 2026", the arrows 16 in `ROW` round buttons; past days
//! greyed as the other months' are (his rule: future days plain); a busy day wears
//! Material's small badge on its face's top-right corner (`mp_ui::badge`, pick 17): the
//! dot under the number had no room on the small faces.

use std::rc::Rc;

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::{Border, Color, Event, Font, Pixels, Point, Rectangle, Renderer, Size, Vector};

use super::ics::{self, Day, day_of};
use super::store::Marks;
use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::style::{self, BODY, CONTROL, CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_MEDIUM, CORNER_SMALL, HOVER, PRESS, SMALL, SPACE_150};
use mp_ui::press::Corners;
use mp_ui::words::width_in;

/// A day's cell, and the weekday row's height (Compose `RecommendedSizeForAccessibility`).
pub(super) const CELL: f32 = 48.0;
/// A day's face, centred in its cell (`DatePickerModalTokens.DateContainerWidth` /
/// `Height`; `IconButtonSmallTokens.ContainerHeight`, whose square shape it takes).
pub(super) const DAY: f32 = 40.0;
/// How far a month slides (asked 2026-10-29: the 3s have no slide distance).
const SLIDE: f32 = SPACE_150;
/// The compact month's rows (the header, the weekday letters', a week's): the timer's
/// clock beside it is the month's height, eight of them (Calendar Timer's drawn numbers).
pub(super) const ROW: f32 = 22.0;
/// The compact month's name in from its face's ends (the drawn page's).
const NAME_IN: f32 = 6.0;
/// A busy day's badge this far further up and right than its face's corner curve (his
/// ask 2026-12-08, "a bit further up and right (evenly)").
const BADGE_OUT: f32 = 1.0;

/// The month's measures: Material's date picker's (the clock menu's), or the compact
/// month's (the left panel's).
struct Grid {
    /// The header's height, then each row's below it.
    header: f32,
    row: f32,
    /// A day's face, its corners at rest and while held, its number's size.
    day: f32,
    rest: f32,
    held: f32,
    number: f32,
}

const PICKER: Grid = Grid { header: CONTROL, row: CELL, day: DAY, rest: CORNER_MEDIUM, held: CORNER_SMALL, number: BODY };
const COMPACT: Grid = Grid { header: ROW, row: ROW, day: 18.0, rest: 6.0, held: CORNER_EXTRA_SMALL, number: SMALL };

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub(super) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub struct Calendar {
    /// Today: year, month 0-11, day.
    pub today: Day,
    /// The day picked (the left panel's): its month comes in. None in the clock menu.
    pub picked: Option<Day>,
    /// The month shown, kept by its owner (the left panel: each page turned is a step of
    /// its mouse Back / Forward and kept while it is shut, his asks 2026-11-23): a turn
    /// here goes at once and is sent as a pick (`pick`), and a new one from the owner
    /// comes in. None (the clock menu): it turns its own pages, the picked day's month
    /// coming in.
    pub month: Option<(i32, u32)>,
    /// As wide as this (the left panel's box); none: seven cells.
    pub width: Option<f32>,
    /// The days that hold something (the left panel's); none in the clock menu.
    pub marks: Option<Rc<Marks>>,
    /// Compact, beside the timer's clock (the left panel's).
    pub small: bool,
    /// Days take a click and show a hover patch: always in the left panel, in the clock
    /// menu only while the calendar is on (`mp_ui::parts::CALENDAR`, Calendar Panel
    /// step 6).
    pub days: bool,
    pub colours: Colours,
    /// The arrows' pictures, drawn at their own size.
    pub prev: image::Handle,
    pub next: image::Handle,
}

/// The parts that take a click: the header's, then day 0..42 from the grid's top left.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Prev,
    Title,
    Next,
    Day(usize),
}

const SPOTS: [Spot; 3] = [Spot::Prev, Spot::Title, Spot::Next];

impl Spot {
    /// Its place in `State::corners`.
    fn index(self) -> usize {
        match self {
            Spot::Prev => 0,
            Spot::Title => 1,
            Spot::Next => 2,
            Spot::Day(i) => 3 + i,
        }
    }

    /// Its corners at rest, cut to half its face (a round end eases from where it shows).
    fn rest(self, g: &Grid) -> f32 {
        match self {
            Spot::Day(_) => g.rest,
            _ => CORNER_FULL.min(g.header / 2.0),
        }
    }
}

/// What a pick off the month is: a day clicked (its serial), or a page turned on a
/// month its owner keeps (`Calendar::month`), year and month 0-11.
pub enum Pick {
    Day(Day),
    Page((i32, u32)),
}

/// A page turned, as a pick: this bit set and the top one clear, which no day's serial
/// has (days after 1970 are far under it, days before have the top bit set).
const PAGE: usize = 1 << 62;

pub fn pick(i: usize) -> Pick {
    if i & PAGE != 0 && i >> 63 == 0 {
        let n = (i & !PAGE) as i32;
        Pick::Page((n.div_euclid(12), n.rem_euclid(12) as u32))
    } else {
        Pick::Day(day_of(i as i64))
    }
}

pub struct State {
    /// The month asked for and the month drawn (year, month 0-11): they differ
    /// while the old one leaves.
    target: (i32, u32),
    shown: (i32, u32),
    leaving: bool,
    /// -1 when a later month is coming (the old one leaves to the left).
    dir: f32,
    slide: Tween,
    fade: Tween,
    /// The spot under the pointer, and the one a press is held on.
    over: Option<Spot>,
    held: Option<Spot>,
    /// Each spot's corners, by `Spot::index`.
    corners: Vec<Corners>,
    /// The pick last seen, so a new one brings its month.
    picked: Option<Day>,
    /// The content's width, set by `size`.
    width: f32,
    /// The wheel's part of a notch not yet a month (`scroll::steps`).
    wheel: f32,
}

/// The compact month's height: the header, the weekday row, six weeks.
pub(super) fn small_height() -> f32 {
    COMPACT.header + 7.0 * COMPACT.row
}

/// The first day in a month's grid: the Monday on or before the 1st.
fn first((y, m): (i32, u32)) -> i64 {
    ics::serial((y, m, 1)) - ics::weekday((y, m, 1)) as i64
}

fn words<T>(content: T, size: f32, font: Font, bounds: Size, align_x: text::Alignment) -> text::Text<T> {
    text::Text { content, bounds, size: Pixels(size), line_height: style::LINE.into(), font, align_x, align_y: Vertical::Center, shaping: text::Shaping::Basic, wrapping: text::Wrapping::None }
}

/// (year, month 0-11) moved by `by` months.
fn add((y, m): (i32, u32), by: i32) -> (i32, u32) {
    let n = y * 12 + m as i32 + by;
    (n.div_euclid(12), n.rem_euclid(12) as u32)
}

fn name((y, m): (i32, u32), small: bool) -> String {
    if small { format!("{} {y}", super::tasks::MONTHS[m as usize]) } else { format!("{} {y}", MONTHS[m as usize]) }
}

/// Column `i`'s cell's left edge, cells `cell` wide spread evenly across `width` (none
/// between them when they fill it).
fn column(width: f32, cell: f32, i: usize) -> f32 {
    let gap = (width - 7.0 * cell) / 8.0;
    gap + i as f32 * (cell + gap)
}

impl Calendar {
    fn grid(&self) -> &'static Grid {
        if self.small { &COMPACT } else { &PICKER }
    }

    /// A column's width: the picker's `CELL`, or the compact month's share of its width.
    fn cell(&self, s: &State) -> f32 {
        if self.small { s.width / 7.0 } else { CELL }
    }

    /// The name's words in from its face's ends: a text button's, or the compact one's.
    fn name_in(&self) -> f32 {
        if self.small { NAME_IN } else { SPACE_150 }
    }

    fn this_month(&self) -> (i32, u32) {
        (self.today.0, self.today.1)
    }

    /// The month it opens on: the one kept, else the picked day's, else this one.
    fn start(&self) -> (i32, u32) {
        self.month.unwrap_or_else(|| self.picked.map_or(self.this_month(), |d| (d.0, d.1)))
    }

    /// Where a spot's face sits, from the content's top left: an arrow centred in the
    /// row's last two cells, the name's words `SPACE_150` in from its face's ends (a text
    /// button's), a day centred in its cell.
    /// Each face on whole dots, so every badge sits on its corner the same.
    fn spot(&self, s: &State, spot: Spot) -> Rectangle {
        let (g, cell) = (self.grid(), self.cell(s));
        let arrow = |from_end: f32| Rectangle { x: (s.width - from_end * cell + (cell - g.header) / 2.0).round(), y: 0.0, width: g.header, height: g.header };
        match spot {
            Spot::Prev => arrow(2.0),
            Spot::Next => arrow(1.0),
            Spot::Title => Rectangle { x: 0.0, y: 0.0, width: width_in(&name(s.shown, self.small), style::LABEL_LARGE.size, mp_ui::REGULAR) + 2.0 * self.name_in(), height: g.header },
            Spot::Day(i) => {
                let x = column(s.width, cell, i % 7) + (cell - g.day) / 2.0;
                let y = g.header + g.row + (i / 7) as f32 * g.row + (g.row - g.day) / 2.0;
                Rectangle { x: x.round(), y: y.round(), width: g.day, height: g.day }
            }
        }
    }

    /// The spot under `p`, its face's drawn shape (`press::button`'s test: each corner the
    /// tighter of rest and held).
    fn under(&self, s: &State, p: Point) -> Option<Spot> {
        let g = self.grid();
        let on = |spot: Spot| mp_ui::paint::on(p, self.spot(s, spot), [spot.rest(g).min(g.held); 4]);
        let days = (0..42).map(Spot::Day).filter(|_| self.days);
        SPOTS.into_iter().filter(|&k| self.live(s, k)).chain(days).find(|&k| on(k))
    }

    /// A spot's corners to its rest, or to the held ones while held.
    fn ease(&self, s: &mut State, spot: Spot, held: bool, now: Instant) {
        let g = self.grid();
        let cap = if let Spot::Day(_) = spot { g.day } else { g.header } / 2.0;
        s.corners[spot.index()].aim([spot.rest(g); 4], held.then_some([g.held; 4]), cap, now);
    }

    /// The month name takes a click only away from this month (Caelestia's `disabled`).
    /// The title takes you to today: from another month; in the left panel also from
    /// another day of this one (his ask 2026-11-23: "click the month button at the top
    /// to go to the current day within that same month").
    fn live(&self, s: &State, spot: Spot) -> bool {
        spot != Spot::Title || s.target != self.this_month() || (self.month.is_some() && self.picked != Some(self.today))
    }

    /// A spot let go over: a day is picked, an arrow turns the page, the name goes to today.
    fn act(&self, s: &mut State, spot: Spot, now: Instant) -> Reply {
        let to = match spot {
            // A day: its serial (`as usize` and back is exact, days before 1970 too).
            Spot::Day(i) => return Reply::Pick((first(s.shown) + i as i64) as usize),
            Spot::Prev => add(s.target, -1),
            Spot::Next => add(s.target, 1),
            // The left panel's: today picked (its month comes with it).
            Spot::Title if self.month.is_some() => return Reply::Pick(ics::serial(self.today) as usize),
            Spot::Title => self.this_month(),
        };
        self.turn(s, to, now)
    }

    /// A page turned here: it goes at once; a month its owner keeps is told (`pick`).
    fn turn(&self, s: &mut State, to: (i32, u32), now: Instant) -> Reply {
        self.change(s, to, now);
        if self.month.is_some() { Reply::Pick(PAGE | (to.0 * 12 + to.1 as i32) as usize) } else { Reply::Used }
    }

    fn change(&self, s: &mut State, to: (i32, u32), now: Instant) {
        if to == s.target {
            return;
        }
        // Caelestia's `animDirection`.
        s.dir = if to > s.target { -1.0 } else { 1.0 };
        s.target = to;
        s.leaving = true;
        s.fade.go_with(0.0, now, motion::EFFECTS);
        s.slide.go_with(SLIDE * s.dir, now, motion::SPATIAL_FAST);
    }
}

impl Body for Calendar {
    type State = State;

    fn state(&self) -> State {
        let spots = SPOTS.into_iter().chain((0..42).map(Spot::Day));
        State {
            target: self.start(),
            shown: self.start(),
            leaving: false,
            dir: -1.0,
            slide: Tween::new(0.0, motion::SPATIAL),
            fade: Tween::new(1.0, motion::EFFECTS),
            over: None,
            held: None,
            corners: spots.map(|k| Corners::new([k.rest(self.grid()); 4])).collect(),
            picked: self.picked,
            width: 0.0,
            wheel: 0.0,
        }
    }

    fn size(&self, s: &mut State) -> Size {
        s.width = self.width.unwrap_or(7.0 * CELL);
        let g = self.grid();
        Size::new(s.width, g.header + 7.0 * g.row)
    }

    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        // The old month gone: the new one comes in from the other side.
        if s.leaving && !s.fade.moving(now) {
            s.leaving = false;
            s.shown = s.target;
            s.slide.set(-SLIDE * s.dir);
            s.slide.go_with(0.0, now, motion::SPATIAL);
            s.fade.go_with(1.0, now, motion::EFFECTS);
        }
        // A month kept by its owner: a new one comes in. Else a new pick (a clock day, or
        // one clicked here): its month comes in.
        if let Some(m) = self.month.filter(|m| *m != s.target) {
            self.change(s, m, now);
        }
        if self.picked != s.picked {
            s.picked = self.picked;
            if let Some(d) = self.picked.filter(|_| self.month.is_none()) {
                self.change(s, (d.0, d.1), now);
            }
        }
        let over = at.and_then(|p| self.under(s, p));
        let moved = over != s.over;
        s.over = over;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => match s.over {
                Some(spot) => {
                    s.held = Some(spot);
                    self.ease(s, spot, true, now);
                    Reply::Used
                }
                None => Reply::None,
            },
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match s.held.take() {
                Some(spot) => {
                    self.ease(s, spot, false, now);
                    if s.over == Some(spot) { self.act(s, spot, now) } else { Reply::Used }
                }
                None => Reply::None,
            },
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if at.is_some() => {
                // Caelestia: wheel up = the month before.
                let by = mp_ui::scroll::steps(&mut s.wheel, *delta);
                if by == 0 {
                    return Reply::Used;
                }
                self.turn(s, add(s.target, -by), now)
            }
            // The state layer shows at once, so a new spot under the pointer asks for a picture.
            _ if moved => Reply::Redraw,
            _ => Reply::None,
        }
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let colours = &self.colours;
        let at = |r: Rectangle| r + Vector::new(c.x, c.y);
        let shade = |colour: Color, a: f32| Color { a: colour.a * a, ..colour };
        let face = |spot: Spot, bounds: Rectangle| renderer::Quad { bounds, border: Border { radius: s.corners[spot.index()].radius(now), ..Default::default() }, ..Default::default() };
        // Material's state layer, in the spot's ink: at once, as `press::button`'s.
        let layer = |spot: Spot| {
            if s.held == Some(spot) {
                PRESS
            } else if s.over == Some(spot) {
                HOVER
            } else {
                0.0
            }
        };

        // The header: faceless, only the state layers; each arrow's picture centred.
        for spot in SPOTS {
            let l = layer(spot);
            if l > 0.0 {
                renderer.fill_quad(face(spot, at(self.spot(s, spot))), shade(colours.on_surface_variant, l * alpha));
            }
        }
        for (picture, spot) in [(&self.prev, Spot::Prev), (&self.next, Spot::Next)] {
            let r = at(self.spot(s, spot));
            let side = renderer.measure_image(picture).map_or(Size::ZERO, |s| Size::new(s.width as f32, s.height as f32));
            let icon = Rectangle { x: (r.center_x() - side.width / 2.0).round(), y: (r.center_y() - side.height / 2.0).round(), width: side.width, height: side.height };
            renderer.draw_image(image::Image { opacity: alpha, ..image::Image::new(picture.clone()) }, icon, r);
        }

        // Whole-pixel slide: a part-covered edge pixel would be left behind.
        let dx = Vector::new(s.slide.value(now).round(), 0.0);
        let shown_alpha = alpha * s.fade.value(now).clamp(0.0, 1.0);
        let title = at(self.spot(s, Spot::Title)) + dx;
        let words_at = Rectangle { x: title.x + self.name_in(), width: title.width - 2.0 * self.name_in(), ..title };
        let label = words(name(s.shown, self.small), style::LABEL_LARGE.size, mp_ui::REGULAR, words_at.size(), text::Alignment::Left);
        let ink = if self.small { colours.on_surface } else { colours.on_surface_variant };
        renderer.fill_text(label, Point::new(words_at.x, words_at.center_y()), shade(ink, shown_alpha), title);

        // The weekday row: each name (its first letter when compact) centred on its day's cell.
        let (g, cell) = (self.grid(), self.cell(s));
        for (i, day) in WEEKDAYS.iter().enumerate() {
            let r = at(Rectangle { x: column(s.width, cell, i), y: g.header, width: cell, height: g.row });
            let day: &str = if self.small { &day[..1] } else { day };
            renderer.fill_text(words(day.to_string(), SMALL, crate::BOLD, r.size(), text::Alignment::Center), r.center(), shade(colours.outline, alpha), r);
        }

        // Six weeks of days: the picked one `primary`, today (not picked) tonal, the others
        // faceless; other months' days greyed, and past days when compact.
        let start = first(s.shown);
        for i in 0..42 {
            let day = ics::day_of(start + i as i64);
            let spot = Spot::Day(i);
            let r = at(self.spot(s, spot)) + dx;
            let picked = self.picked == Some(day);
            let today = day == self.today && !picked;
            let past = self.small && !picked && day < self.today;
            let a = shown_alpha * if (day.0, day.1) == s.shown && !past { 1.0 } else { style::DISABLED }; // raw-ok: other months' and past days stay pickable (his picks), not out of reach
            let ink = if picked {
                colours.on_primary
            } else if today {
                colours.on_secondary_container
            } else {
                colours.on_surface
            };
            if picked || today {
                renderer.fill_quad(face(spot, r), shade(if picked { colours.primary } else { colours.secondary_container }, a));
            }
            let l = if s.leaving { 0.0 } else { layer(spot) };
            if l > 0.0 {
                renderer.fill_quad(face(spot, r), shade(ink, l * a));
            }
            renderer.fill_text(words(day.2.to_string(), g.number, crate::BOLD, r.size(), text::Alignment::Center), r.center(), shade(ink, a), r);
            // Busy: full `error` on every day that holds something, past ones too (the page
            // he picked from).
            if self.marks.as_ref().is_some_and(|m| m.has(day)) {
                let (dot, red) = mp_ui::badge::small(mp_ui::badge::corner(r, g.rest, BADGE_OUT), colours);
                renderer.fill_quad(dot, shade(red, shown_alpha));
            }
        }
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.leaving || s.slide.moving(now) || s.fade.moving(now) || s.corners.iter().any(|k| k.moving(now))
    }

    fn clickable(&self, s: &State) -> bool {
        s.over.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_turned_is_never_a_day() {
        for m in [(2026, 0), (2026, 11), (1969, 5)] {
            assert!(matches!(pick(PAGE | (m.0 * 12 + m.1 as i32) as usize), Pick::Page(p) if p == m));
        }
        for d in [(2026, 10, 23), (1969, 11, 31), (1, 0, 1)] {
            assert!(matches!(pick(ics::serial(d) as usize), Pick::Day(x) if x == d));
        }
    }

    #[test]
    fn months() {
        assert_eq!(add((2026, 11), 1), (2027, 0));
        assert_eq!(add((2026, 0), -1), (2025, 11));
        assert_eq!(add((2026, 5), 14), (2027, 7));
    }

    #[test]
    fn the_cells_spread_evenly_and_seven_fill_the_clock_menu() {
        // A 370 box: (370 - 336) / 8 = 4.25 round each cell; the last ends that far in.
        let cells: Vec<f32> = (0..7).map(|i| column(370.0, CELL, i)).collect();
        assert_eq!(cells[0], 4.25);
        assert_eq!(370.0 - (cells[6] + CELL), 4.25);
        // Seven cells and nothing else: no gaps.
        assert_eq!((0..7).map(|i| column(7.0 * CELL, CELL, i)).collect::<Vec<_>>(), (0..7).map(|i| i as f32 * CELL).collect::<Vec<_>>());
    }
}
