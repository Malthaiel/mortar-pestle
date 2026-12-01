//! The clock's month calendar (M&P Shell plan, step 1): his Windows calendar 1-1
//! (`web/src/components/planner/MiniMonthPicker.jsx` with `quick={false}`, the
//! `daycell` + `chip` shapes in `web/src/styles.css`), held to the rulebook
//! (`style.rs`). The month name between two arrow buttons, the weekday row, six
//! weeks of day boxes, today ringed in the accent. His picks 2026-10-29: the
//! arrows, the scroll wheel or the month name (back to this month) change the
//! month, which slides out and fades while the next slides in (Caelestia's
//! dashboard calendar, @b51fdb3 `modules/dashboard/dash/Calendar.qml`); the strip's
//! menus in bold. Its day maths are `ics.rs`'s, the one copy. Since the left panel
//! (Calendar Panel plan step 2) a day takes a click (`Reply::Pick`, its `ics::serial`):
//! in the clock menu it opens the left panel on that day; in the panel, as wide as its
//! box, it picks the day (an accent pill, its number `on_accent`; today keeps its ring)
//! and a picked day of another month brings that month in. Since step 3 a day that
//! holds something wears a small dot under its number (`store::Marks`). Since step 6
//! the clock menu's days take no click and show no patch while the calendar is
//! switched off in Settings (`days`).

use std::rc::Rc;

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::{Border, Color, Event, Pixels, Point, Rectangle, Renderer, Size, Vector};

use super::ics::{self, Day, day_of};
use super::store::Marks;
use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use mp_ui::words::width_in;
use crate::style::{self, CONTROL, SPACE_50, SPACE_100, SPACE_150, SMALL};

/// An arrow button: Windows' `chip`, padded gap-3 round its icon.
const BUTTON: f32 = SPACE_150 + style::ICON as f32 + SPACE_150;
/// The weekday row: its text plus `paddingBottom: 4`.
fn week_row() -> f32 {
    (SMALL * style::LINE + SPACE_50).round()
}
/// A day box's padding round its number (Windows: 6 top, the 3s: 8), and
/// today's ring (`outline: 2px`).
const DAY_PAD: f32 = SPACE_100;
const RING: f32 = 2.0;
/// How far a month slides (asked 2026-10-29: the 3s have no slide distance).
const SLIDE: f32 = SPACE_150;
/// A busy day's dot (his pick 2026-11-22: soft grey, 4 round), under its number, gap-2
/// above the box's bottom.
const DOT: f32 = SPACE_50;

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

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
    /// As wide as this, its days as big as fit (the left panel's box); none: its own size.
    pub width: Option<f32>,
    /// The days that hold something (the left panel's); none in the clock menu.
    pub marks: Option<Rc<Marks>>,
    /// Days take a click and show a hover patch: always in the left panel, in the clock
    /// menu only while the calendar is on (`mp_ui::parts::CALENDAR`, Calendar Panel
    /// step 6).
    pub days: bool,
    pub colours: Colours,
    pub prev: image::Handle,
    pub next: image::Handle,
}

/// The parts that take a click, in `State::tints` order.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Prev,
    Title,
    Next,
}

const SPOTS: [Spot; 3] = [Spot::Prev, Spot::Title, Spot::Next];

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
    hovered: Option<Spot>,
    tints: [Tween; 3],
    /// The day box under the pointer (0..42 from the grid's top left), and the pick last
    /// seen, so a new one brings its month.
    day: Option<usize>,
    picked: Option<Day>,
    /// The content's width, set by `size`.
    width: f32,
    /// The wheel's part of a notch not yet a month (`scroll::steps`).
    wheel: f32,
}

/// A day box's side. Windows sizes the box to its content (`width: max-content`):
/// a day box is its number padded gap-3 each side; the weekday grid has no gaps;
/// the header is two buttons, gap-2, this year's widest month name, gap-2. The
/// box is square (his call 2026-10-29: Windows' 30 tall was too small for 15
/// numbers). Whole pixels keep every box on the pixel grid.
fn side(year: i32) -> f32 {
    let width = |s: &str, size| width_in(s, size, crate::BOLD);
    let day = (1..=31).map(|d| width(&d.to_string(), style::BODY)).fold(0.0, f32::max) + 2.0 * SPACE_150;
    let name = WEEKDAYS.iter().map(|d| width(d, SMALL)).fold(0.0, f32::max);
    let title = MONTHS.iter().map(|m| width(&format!("{m} {year}"), style::BODY)).fold(0.0, f32::max);
    let wide = (7.0 * day + 6.0 * SPACE_50).max(7.0 * name).max(2.0 * (BUTTON + SPACE_100) + title);
    ((wide - 6.0 * SPACE_50) / 7.0).ceil()
}

/// The calendar's height, its day boxes `side`: header, weekday row, six weeks.
fn height(side: f32) -> f32 {
    CONTROL + SPACE_100 + week_row() + SPACE_100 + 6.0 * side + 5.0 * SPACE_50
}

/// The first day in a month's grid: the Monday on or before the 1st.
fn first((y, m): (i32, u32)) -> i64 {
    ics::serial((y, m, 1)) - ics::weekday((y, m, 1)) as i64
}

fn words<T>(content: T, size: f32, bounds: Size, align_x: text::Alignment, align_y: Vertical) -> text::Text<T> {
    text::Text { content, bounds, size: Pixels(size), line_height: style::LINE.into(), font: crate::BOLD, align_x, align_y, shaping: text::Shaping::Basic, wrapping: text::Wrapping::None }
}

/// (year, month 0-11) moved by `by` months.
fn add((y, m): (i32, u32), by: i32) -> (i32, u32) {
    let n = y * 12 + m as i32 + by;
    (n.div_euclid(12), n.rem_euclid(12) as u32)
}

/// A day's round patch, with its ring (`RING`) when it has one.
fn quad(bounds: Rectangle, ring: Option<Color>) -> renderer::Quad {
    let base = mp_ui::paint::quad(bounds, style::CORNER_FULL);
    renderer::Quad { border: Border { color: ring.unwrap_or(Color::TRANSPARENT), width: if ring.is_some() { RING } else { 0.0 }, ..base.border }, ..base }
}

impl Calendar {
    fn this_month(&self) -> (i32, u32) {
        (self.today.0, self.today.1)
    }

    /// The month it opens on: the one kept, else the picked day's, else this one.
    fn start(&self) -> (i32, u32) {
        self.month.unwrap_or_else(|| self.picked.map_or(self.this_month(), |d| (d.0, d.1)))
    }

    /// A day box's side: as many as fit `width` on whole dots, else its own.
    fn side(&self) -> f32 {
        self.width.map_or(side(self.today.0), |w| ((w - 6.0 * SPACE_50) / 7.0).floor())
    }

    /// Day box `i` of the grid, from the content's top left.
    fn day_box(&self, s: &State, i: usize) -> Rectangle {
        let column = (s.width - 6.0 * SPACE_50) / 7.0;
        let grid_y = CONTROL + SPACE_100 + week_row() + SPACE_100;
        Rectangle { x: (i % 7) as f32 * (column + SPACE_50), y: grid_y + (i / 7) as f32 * (column + SPACE_50), width: column, height: column }
    }

    /// Where a spot sits, from the content's top left.
    fn spot(&self, s: &State, spot: Spot) -> Rectangle {
        match spot {
            Spot::Prev => Rectangle { x: 0.0, y: 0.0, width: BUTTON, height: CONTROL },
            Spot::Title => Rectangle { x: BUTTON + SPACE_100, y: 0.0, width: s.width - 2.0 * (BUTTON + SPACE_100), height: CONTROL },
            Spot::Next => Rectangle { x: s.width - BUTTON, y: 0.0, width: BUTTON, height: CONTROL },
        }
    }

    /// The month name takes a click only away from this month (Caelestia's `disabled`).
    /// The title takes you to today: from another month; in the left panel also from
    /// another day of this one (his ask 2026-11-23: "click the month button at the top
    /// to go to the current day within that same month").
    fn live(&self, s: &State, spot: Spot) -> bool {
        spot != Spot::Title || s.target != self.this_month() || (self.month.is_some() && self.picked != Some(self.today))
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
        State {
            target: self.start(),
            shown: self.start(),
            leaving: false,
            dir: -1.0,
            slide: Tween::new(0.0, motion::SPATIAL),
            fade: Tween::new(1.0, motion::EFFECTS),
            hovered: None,
            tints: [Tween::new(0.0, motion::EFFECTS); 3],
            day: None,
            picked: self.picked,
            width: 0.0,
            wheel: 0.0,
        }
    }

    fn size(&self, s: &mut State) -> Size {
        let side = self.side();
        s.width = 7.0 * side + 6.0 * SPACE_50;
        Size::new(s.width, height(side))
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
        let hovered = at.and_then(|p| SPOTS.into_iter().find(|&k| self.live(s, k) && self.spot(s, k).contains(p)));
        s.day = at.filter(|_| self.days && hovered.is_none()).and_then(|p| (0..42).find(|&i| self.day_box(s, i).contains(p)));
        if hovered != s.hovered {
            s.hovered = hovered;
            for (tint, spot) in s.tints.iter_mut().zip(SPOTS) {
                tint.go(if hovered == Some(spot) { style::HOVER } else { 0.0 }, now);
            }
        }
        match event {
            // A day: its serial (`as usize` and back is exact, days before 1970 too).
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if s.day.is_some() => Reply::Pick((first(s.shown) + s.day.unwrap_or(0) as i64) as usize),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let to = match s.hovered {
                    Some(Spot::Prev) => add(s.target, -1),
                    Some(Spot::Next) => add(s.target, 1),
                    // The left panel's: today picked (its month comes with it).
                    Some(Spot::Title) if self.month.is_some() => return Reply::Pick(ics::serial(self.today) as usize),
                    Some(Spot::Title) => self.this_month(),
                    None => return Reply::None,
                };
                self.turn(s, to, now)
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if at.is_some() => {
                // Caelestia: wheel up = the month before.
                let by = mp_ui::scroll::steps(&mut s.wheel, *delta);
                if by == 0 {
                    return Reply::Used;
                }
                self.turn(s, add(s.target, -by), now)
            }
            _ => Reply::None,
        }
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let colours = &self.colours;
        let at = |r: Rectangle| r + Vector::new(c.x, c.y);
        let shade = |colour: Color, a: f32| Color { a: colour.a * a, ..colour };

        // The arrow buttons (`wash`, the one corner), then the hover layers: an 8%
        // patch of the text colour.
        for spot in [Spot::Prev, Spot::Next] {
            renderer.fill_quad(quad(at(self.spot(s, spot)), None), shade(colours.secondary_container, alpha));
        }
        for (tint, spot) in s.tints.iter().zip(SPOTS) {
            let a = tint.value(now).clamp(0.0, 1.0) * alpha;
            if a > 0.0 {
                renderer.fill_quad(quad(at(self.spot(s, spot)), None), shade(colours.on_surface, a));
            }
        }
        for (picture, spot) in [(&self.prev, Spot::Prev), (&self.next, Spot::Next)] {
            let r = at(self.spot(s, spot));
            let side = style::ICON as f32;
            let icon = Rectangle { x: r.x + SPACE_150, y: r.y + (CONTROL - side) / 2.0, width: side, height: side };
            renderer.draw_image(image::Image { opacity: alpha, ..image::Image::new(picture.clone()) }, icon, r);
        }

        // Whole-pixel slide: a part-covered edge pixel would be left behind.
        let dx = Vector::new(s.slide.value(now).round(), 0.0);
        let shown_alpha = alpha * s.fade.value(now).clamp(0.0, 1.0);
        let title = at(self.spot(s, Spot::Title)) + dx;
        let name = format!("{} {}", MONTHS[s.shown.1 as usize], s.shown.0);
        let centred = |r: Rectangle, content: String, size: f32| words(content, size, r.size(), text::Alignment::Center, Vertical::Center);
        renderer.fill_text(centred(title, name, style::BODY), title.center(), shade(colours.on_surface, shown_alpha), title);

        // The weekday row: its own grid, no gaps, so each name centres on a seventh.
        let week_y = c.y + CONTROL + SPACE_100;
        let seventh = s.width / 7.0;
        for (i, day) in WEEKDAYS.iter().enumerate() {
            let r = Rectangle { x: c.x + i as f32 * seventh, y: week_y, width: seventh, height: week_row() - SPACE_50 };
            renderer.fill_text(centred(r, day.to_string(), SMALL), r.center(), shade(colours.outline, alpha), r);
        }

        // Six weeks of day boxes: Card, the one corner, the number top left;
        // today in the accent with its ring; the picked one an accent pill, its number
        // `on_accent`; the hovered one under a patch, as the arrows; other months' days
        // at 40%.
        let start = first(s.shown);
        for i in 0..42 {
            let day = ics::day_of(start + i as i64);
            let r = at(self.day_box(s, i)) + dx;
            let column = r.width;
            let a = shown_alpha * if (day.0, day.1) == s.shown { 1.0 } else { style::FADED };
            let picked = self.picked == Some(day);
            let face = if picked { colours.primary } else { colours.surface_container };
            renderer.fill_quad(quad(r, (day == self.today).then_some(shade(colours.primary, a))), shade(face, a));
            if s.day == Some(i) && !s.leaving {
                renderer.fill_quad(quad(r, None), shade(colours.on_surface, style::HOVER * a));
            }
            let number = Rectangle { x: r.x + SPACE_150, y: r.y + DAY_PAD, width: column - 2.0 * SPACE_150, height: column - DAY_PAD };
            let colour = if picked { colours.on_primary } else { colours.on_surface };
            // Body, as the power menu's names (his call 2026-10-29; Windows: small).
            let digits = words(day.2.to_string(), style::BODY, number.size(), text::Alignment::Left, Vertical::Top);
            renderer.fill_text(digits, number.position(), shade(colour, a), r);
            if self.marks.as_ref().is_some_and(|m| m.has(day)) {
                let under = number.x + width_in(&day.2.to_string(), style::BODY, crate::BOLD) / 2.0;
                let dot = Rectangle { x: (under - DOT / 2.0).round(), y: r.y + column - SPACE_100 - DOT, width: DOT, height: DOT };
                renderer.fill_quad(quad(dot, None), shade(if picked { colours.on_primary } else { colours.on_surface_variant }, a));
            }
        }
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.leaving || s.slide.moving(now) || s.fade.moving(now) || s.tints.iter().any(|t| t.moving(now))
    }

    fn clickable(&self, s: &State) -> bool {
        s.hovered.is_some() || s.day.is_some()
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
}
