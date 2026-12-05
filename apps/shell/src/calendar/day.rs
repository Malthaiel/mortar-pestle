//! The day's hours (Calendar Panel plan step 4, the approved new part), the left panel's
//! third box under the tasks: Google Calendar's day view on a phone. The day's 24 hours,
//! each `HOUR` tall, its name ("9 AM", the tasks' 12-hour form) small and `muted` on the
//! left, each hour a `raised` box joined to the next (`press::joined`, no round where
//! they meet: his pick 2026-11-22), the gap between them the hour's line; on today a
//! line in `accent` at the time now (moved by the shell's own minute tick, nothing of its
//! own); the day's timed events as `accent` blocks inside the boxes, their name and times
//! `on_accent` and centred down the block (his ask 2026-11-23), ones at the same time
//! side by side, their corners easing as Settings' side-list rows while one is held to
//! move (`press::Corners`; a stretch by its bottom keeps them: his ask 2026-11-23); its
//! all-day events as `accent` pills above the hours.
//!
//! Making and changing, on 15-minute steps (Google's): a click on an empty hour makes a
//! 1-hour event there with its name box (the panel's naming); a press dragged over empty
//! hours, start to end; a block dragged moves it on its day; its bottom edge dragged
//! stretches it, its top edge pulls its start (his ask 2026-11-23: "from the top or
//! bottom"); a right-click opens Delete / Duplicate. The drag lives in the widget
//! (the block drawn where it would go): the panel hears only that it began (held open)
//! and, once let go, what changed. Held at the box's top or bottom edge the hours scroll
//! by themselves (every list's way, `mp_ui::scroll::styled`, twice the wheel's pace: his
//! checks); the wheel moves them while one is held too (his picks 2026-11-22: both).
//! The first picture scrolls them to an hour before now (today) or to 8 AM; reopened,
//! the panel puts them back where they were instead (`mod.rs` `Kept`).
//!
//! At full size the same hours show the picked day's week (Left Panel Full Size step 3,
//! his picks 2026-11-26; its look his pick 2026-12-04 off a compare page: today's hour
//! boxes per day): Monday to Sunday side by side, the columns `SPACE_25` apart as the
//! hours are, one names column; only the week's own four corners round (`WEEK_ENDS`, his
//! ask: "the top left/right and bottom left/right corners are the only ones much wider");
//! the month's day squares over them (`header`), each day its own all-day pills and its
//! blocks laid on its own; a block dragged sideways goes to that day. The hours stretch
//! to fill the box (never under `HOUR`), read off the room the list gets (`responsive`).

use std::sync::OnceLock;

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::widget::{Id, Row, column, container, mouse_area, pin, responsive, row, space, stack};
use iced::{Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, border, window};

use super::Act;
use super::ics::{self, Day, When};
use super::store::Item;
use super::tasks::clock;
use crate::colours::Colours;
use iced::time::Instant;
use mp_ui::press::{self, Corners};
use mp_ui::style::{BODY, CONTROL_LG, CORNER_EXTRA_LARGE, CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_LARGE, CORNER_MEDIUM, CORNER_SMALL, HOVER, LINE_TIGHT, SMALL, SPACE_25, SPACE_50, SPACE_100, SPACE_150, STROKE};
use mp_ui::{BOLD, MEDIUM};

/// An hour's least height: the rulebook's large control, so a 15-minute step is 11,
/// whole dots. Where the box has more room, the hours share it (`view`).
const HOUR: f32 = CONTROL_LG;
/// The week's days apart: the hours' own gap.
const COLUMNS_GAP: f32 = SPACE_25;
/// The week's four outer corners (his ask 2026-12-04: Google's segmented list's ends, as
/// on the compare page he picked from); every other hour corner `BETWEEN`.
const WEEK_ENDS: f32 = CORNER_LARGE;
/// Google's step, in minutes; a day's minutes.
pub(super) const STEP: u32 = 15;
pub(super) const DAY: u32 = 24 * 60;
/// The line at the time now.
const NOW: f32 = 2.0;
/// A block's top and bottom that pull its start and end (a third of a block shorter
/// than three, so a middle is left to move it by).
const GRIP: f32 = SPACE_100;
/// The hour boxes' corners where two meet: Settings' middle rows' (his ask 2026-11-22,
/// over the square ones first built).
const BETWEEN: f32 = CORNER_EXTRA_SMALL;
/// A block's corners (`mp_ui::press`, his asks 2026-11-22): at rest the hour boxes'
/// own small ones, so a block fills its boxes; held to move, they round to a lone
/// Settings row's (cut to half a short block). His "REVERSE" of the first try (28
/// easing to 4). A stretch keeps the rest ones (his ask 2026-11-23).
const BLOCK: f32 = BETWEEN;
const BLOCK_HELD: f32 = CORNER_EXTRA_LARGE;

/// The hours' scrolling list: the panel scrolls it.
pub fn scroll_id() -> Id {
    Id::new("calendar-hours")
}

/// A new event's name box: the panel puts your typing there.
pub fn name_id() -> Id {
    Id::new("calendar-event-name")
}

/// Minute `min` of `day` as the file writes a time (24:00 is the next day's 0:00).
pub fn when(day: Day, min: i64) -> When {
    let all = ics::serial(day) * DAY as i64 + min;
    When { day: ics::day_of(all.div_euclid(DAY as i64)), min: Some(all.rem_euclid(DAY as i64) as u32) }
}

/// A time moved `by` minutes, over midnight if it must.
pub fn later(w: When, by: i64) -> When {
    when(w.day, w.min.unwrap_or(0) as i64 + by)
}

fn y(min: u32, hour: f32) -> f32 {
    min as f32 * hour / 60.0
}

fn minute(y: f32, hour: f32) -> f32 {
    y / hour * 60.0
}

/// Day `i` of `n`'s room across the hours `width` wide, from their left: the days share
/// what the names column leaves, `COLUMNS_GAP` apart.
fn day_room(width: f32, gutter: f32, n: usize, i: usize) -> (f32, f32) {
    let w = (width - gutter - COLUMNS_GAP * (n - 1) as f32) / n as f32;
    let left = gutter + i as f32 * (w + COLUMNS_GAP);
    (left, left + w)
}

/// Each span (its day's column, start, end) laid across its own day's room
/// (`day_room`), side by side with the others on that day only (`lay`). In the spans'
/// order.
fn across(spans: &[(usize, u32, u32)], n: usize, column: impl Fn(usize) -> (f32, f32)) -> Vec<(f32, f32)> {
    let mut out = vec![(0.0, 0.0); spans.len()];
    for day in 0..n {
        let mine: Vec<usize> = (0..spans.len()).filter(|&i| spans[i].0 == day).collect();
        let (left, right) = column(day);
        let laid = lay(&mine.iter().map(|&i| (spans[i].1, spans[i].2)).collect::<Vec<_>>(), left, right);
        mine.into_iter().zip(laid).for_each(|(i, room)| out[i] = room);
    }
    out
}

/// The widest hour name, measured once a clock (12 and 24 hours).
fn widest() -> f32 {
    static W: [OnceLock<f32>; 2] = [OnceLock::new(), OnceLock::new()];
    *W[mp_ui::time::region::hours24() as usize].get_or_init(|| (1..24).map(|h| mp_ui::words::width(&clock(h * 60), SMALL)).fold(0.0, f32::max).ceil())
}

/// The hour names' column: the widest name and, to the boxes, as much room as the
/// card's edge leaves on its left (`padding`), so the space each side of it is even
/// (his ask 2026-11-22); each name is centred over the widest one's room.
fn gutter() -> f32 {
    widest() + mp_ui::scroll::margin().left
}

/// A timed event as the hours show it: minutes of its day, the day's column.
#[derive(Clone)]
struct Block {
    at: usize,
    col: usize,
    start: u32,
    end: u32,
    name: String,
}

/// The day's timed events, by start. One running past midnight shows to the day's end;
/// one with no end, one step long.
fn blocks(items: &[Item], day: Day) -> Vec<Block> {
    let mut b: Vec<Block> = items
        .iter()
        .filter(|i| !i.task)
        .filter_map(|i| {
            let start = i.start?.min?;
            let end = match i.end {
                Some(e) if e.day > day => DAY,
                Some(e) => e.min.unwrap_or(DAY),
                None => start,
            };
            Some(Block { at: i.at, col: 0, start, end: end.max(start + STEP).min(DAY), name: i.name.clone() })
        })
        .collect();
    b.sort_by_key(|k| (k.start, std::cmp::Reverse(k.end)));
    b
}

/// Each span's room across, from `left` to `right`, side by side where they meet
/// (Google's columns): ones that overlap share the width, each in the first column free
/// at its start. In the spans' order.
fn lay(spans: &[(u32, u32)], left: f32, right: f32) -> Vec<(f32, f32)> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| (spans[i].0, std::cmp::Reverse(spans[i].1)));
    let (mut col, mut cols) = (vec![0; spans.len()], vec![1; spans.len()]);
    let (mut group, mut reach, mut ends) = (Vec::new(), 0, Vec::<u32>::new());
    for i in order {
        let (start, end) = spans[i];
        // All before have ended: a new group.
        if start >= reach {
            group.drain(..).for_each(|g: usize| cols[g] = ends.len());
            ends.clear();
        }
        col[i] = ends.iter().position(|&e| e <= start).unwrap_or(ends.len());
        if col[i] == ends.len() {
            ends.push(end);
        } else {
            ends[col[i]] = end;
        }
        group.push(i);
        reach = reach.max(end);
    }
    group.into_iter().for_each(|g| cols[g] = ends.len());
    (0..spans.len())
        .map(|i| {
            let w = (right - left) / cols[i] as f32;
            (left + w * col[i] as f32, left + w * (col[i] + 1) as f32)
        })
        .collect()
}

/// A block's words, centred down it (his ask 2026-11-23: at its top, a held block's
/// round corner cut off the top of its first letter): the first line's middle from the
/// block's top, and whether the name and times both fit (else one line, "Name, 9 AM").
/// The new event's name box sits by it too (`view`), so the name stays put on Enter.
fn lines(height: f32) -> (f32, bool) {
    let (name_h, time_h) = (BODY * LINE_TIGHT, SMALL * LINE_TIGHT);
    if height >= SPACE_50 + name_h + time_h { ((height - name_h - time_h) / 2.0 + name_h / 2.0, true) } else { (height / 2.0, false) }
}

fn words(content: String, size: f32, bounds: Size, align_x: text::Alignment) -> text::Text<String> {
    text::Text { content, bounds, size: Pixels(size), line_height: LINE_TIGHT.into(), font: MEDIUM, align_x, align_y: Vertical::Center, shaping: text::Shaping::Basic, wrapping: text::Wrapping::None }
}

/// What a press holds: nothing (a new event), a block to move, its bottom (its end) or
/// its top (its start).
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Empty,
    Move(usize),
    Stretch(usize),
    Start(usize),
}

impl Grab {
    /// The block it holds.
    fn block(self) -> Option<usize> {
        match self {
            Grab::Empty => None,
            Grab::Move(i) | Grab::Stretch(i) | Grab::Start(i) => Some(i),
        }
    }
}

/// A press held: from where (down the hours, the day's column), to where now; past one
/// step it is a drag.
#[derive(Clone, Copy)]
struct Drag {
    what: Grab,
    col: usize,
    to_col: usize,
    from: f32,
    to: f32,
    moved: bool,
}

struct State {
    drag: Option<Drag>,
    /// The first picture scrolled the hours to their hour.
    scrolled: bool,
    /// The block pressed (its item) and its corners, kept till they are back at rest.
    held: Option<(usize, Corners)>,
    /// The empty hour under the pointer (its day's column, the hour): its hover patch
    /// (Material Look app step 4, his pick 2026-12-04: today's look plus the patches).
    over: Option<(usize, u32)>,
    now: Instant,
}

impl Default for State {
    fn default() -> Self {
        Self { drag: None, scrolled: false, held: None, over: None, now: Instant::now() }
    }
}

struct Hours {
    blocks: Vec<Block>,
    /// The days shown, one column each: the picked day, or its week at full size.
    days: Vec<Day>,
    /// Today's column and the time now in minutes, when today shows.
    now: Option<(usize, u32)>,
    /// The minute the first picture puts at the top; none when the panel put its lists
    /// back where they were (reopened as it shut).
    top: Option<u32>,
    /// The new event being named (its day's column, start, end), drawn as a block (its
    /// name box over it).
    new: Option<(usize, u32, u32)>,
    gutter: f32,
    /// An hour's height: `HOUR`, or the room's share (`view`).
    hour: f32,
    colours: Colours,
}

impl Hours {
    fn y(&self, min: u32) -> f32 {
        y(min, self.hour)
    }

    fn minute(&self, y: f32) -> f32 {
        minute(y, self.hour)
    }

    /// Day `c`'s room across, from the hours' left: the hour boxes' whole width (his ask
    /// 2026-11-22: blocks to their edges, so a held block, its corners eased to the
    /// boxes', fills them).
    fn column(&self, b: Rectangle, c: usize) -> (f32, f32) {
        day_room(b.width, self.gutter, self.days.len(), c)
    }

    /// The day's column at `x` across the hours (from their left): the one it is in, or
    /// the nearest (the names column the first, a gap the nearer side).
    fn col_at(&self, b: Rectangle, x: f32) -> usize {
        (0..self.days.len()).find(|&c| x < self.column(b, c).1 + COLUMNS_GAP / 2.0).unwrap_or(self.days.len() - 1)
    }

    /// Day `c`'s hour `h` `raised` box on the hours at `b`, joined to the next (small
    /// corners where they meet, Settings' middle rows): the gap between them is the
    /// hour's line. A day alone rounds its first and last box's ends; the week only its
    /// own four corners (`WEEK_ENDS`).
    fn hour(&self, b: Rectangle, c: usize, h: u32) -> (Rectangle, border::Radius) {
        let top = self.y(h * 60) + if h > 0 { SPACE_25 / 2.0 } else { 0.0 };
        let bottom = self.y((h + 1) * 60) - if h < 23 { SPACE_25 / 2.0 } else { 0.0 };
        let n = self.days.len();
        let [top_left, top_right, bottom_right, bottom_left] = if n == 1 {
            press::joined(h as usize, 24, BETWEEN)
        } else {
            let end = |side: bool, row: bool| if side && row { WEEK_ENDS } else { BETWEEN };
            [end(c == 0, h == 0), end(c + 1 == n, h == 0), end(c + 1 == n, h == 23), end(c == 0, h == 23)]
        };
        let (left, right) = self.column(b, c);
        let (x, top, bottom) = ((b.x + left).round(), (b.y + top).round(), (b.y + bottom).round());
        (Rectangle { x, y: top, width: (b.x + right).round() - x, height: bottom - top }, border::Radius { top_left, top_right, bottom_right, bottom_left })
    }

    /// Every block where it shows (a held one where the press puts it: `drag`), then the
    /// new ones (dragged out over empty hours, being named): each one's box and times,
    /// laid side by side as letting go will lay them. TRAP: a layer paints all its boxes
    /// before all its words (`patches/iced_tiny_skia` `engine.rs`), so a block can never
    /// hide another's words: one drawn across the room over another put both their
    /// words on one spot (his find 2026-11-23, a new event named over a 3-4 AM one).
    /// Every block drawn and pressed goes through here; `view` pins the name box by it.
    fn laid(&self, drag: Option<Drag>, b: Rectangle) -> Vec<(Rectangle, u32, u32)> {
        let held = |i: usize| drag.filter(|d| d.what.block() == Some(i)).map(|d| self.place(&d));
        let mut spans: Vec<(usize, u32, u32)> = self.blocks.iter().enumerate().map(|(i, k)| held(i).unwrap_or((k.col, k.start, k.end))).collect();
        spans.extend(drag.filter(|d| d.what == Grab::Empty && d.moved).map(|d| self.place(&d)));
        spans.extend(self.new);
        across(&spans, self.days.len(), |c| self.column(b, c)).into_iter().zip(spans).map(|((l, r), (_, start, end))| (self.span(b, l, r, start, end), start, end)).collect()
    }

    /// From `left` to `right` across, `start` to `end` down, whole dots, a line short of
    /// its neighbours.
    fn span(&self, b: Rectangle, left: f32, right: f32, start: u32, end: u32) -> Rectangle {
        let (x, top) = ((b.x + left).round(), (b.y + self.y(start)).round());
        Rectangle { x, y: top, width: (b.x + right).round() - x - STROKE, height: ((b.y + self.y(end)).round() - top - STROKE).max(STROKE) }
    }

    /// What a press at `p` (from the top left) would hold: a block's top, bottom or
    /// middle, or nothing.
    fn under(&self, p: Point, b: Rectangle) -> Grab {
        let p = Point::new(p.x + b.x, p.y + b.y);
        let found = self.laid(None, b).into_iter().take(self.blocks.len()).enumerate().find_map(|(i, (r, ..))| {
            let grip = GRIP.min(r.height / 3.0);
            r.contains(p).then_some(match p.y {
                y if y > r.y + r.height - grip => Grab::Stretch(i),
                y if y < r.y + grip => Grab::Start(i),
                _ => Grab::Move(i),
            })
        });
        found.unwrap_or(Grab::Empty)
    }

    /// Where a press puts what it holds (its day's column, start, end), as it stands: a
    /// click, an hour from the hour pressed; a drag over empty hours, start to end, on the
    /// day pressed; a block moved (onto the day under the pointer) or stretched, on whole
    /// steps, kept inside the day.
    fn place(&self, d: &Drag) -> (usize, u32, u32) {
        let (a, b) = (self.minute(d.from), self.minute(d.to));
        let step = |m: f32, up: bool| ((if up { (m / STEP as f32).ceil() } else { (m / STEP as f32).floor() }) as u32 * STEP).min(DAY);
        match d.what {
            Grab::Empty if !d.moved => {
                let h = (a as u32 / 60 * 60).min(DAY - 60);
                (d.col, h, h + 60)
            }
            Grab::Empty => {
                let lo = step(a.min(b), false).min(DAY - STEP);
                (d.col, lo, step(a.max(b), true).max(lo + STEP))
            }
            Grab::Move(i) => {
                let k = &self.blocks[i];
                let by = (((b - a) / STEP as f32).round() as i64 * STEP as i64).clamp(-(k.start as i64), (DAY - k.end) as i64);
                (d.to_col, (k.start as i64 + by) as u32, (k.end as i64 + by) as u32)
            }
            Grab::Stretch(i) => {
                let k = &self.blocks[i];
                (k.col, k.start, ((((k.end as f32 + b - a) / STEP as f32).round().max(0.0) as u32) * STEP).max(k.start + STEP).min(DAY))
            }
            Grab::Start(i) => {
                let k = &self.blocks[i];
                (k.col, ((((k.start as f32 + b - a) / STEP as f32).round().max(0.0) as u32) * STEP).min(k.end - STEP), k.end)
            }
        }
    }

    /// The block held to move: its corners to `BLOCK_HELD` while the press lasts, back to
    /// `BLOCK` after; forgotten once at rest (or once its block is gone). Only a move: a
    /// pull by its top or bottom keeps them (his ask 2026-11-23).
    fn ease(&self, s: &mut State, b: Rectangle, shell: &mut Shell<'_, Act>) {
        let Some((at, corners)) = s.held.as_mut() else { return };
        let Some(i) = self.blocks.iter().position(|k| k.at == *at) else {
            s.held = None;
            return;
        };
        let r = self.laid(s.drag, b)[i].0;
        let held = s.drag.is_some_and(|d| d.what == Grab::Move(i));
        corners.aim([BLOCK; 4], held.then_some([BLOCK_HELD; 4]), r.width.min(r.height) / 2.0, s.now);
        if corners.moving(s.now) {
            shell.request_redraw();
        } else if !held {
            s.held = None;
        }
    }

    /// The press now at `to`: a drag once it has gone a step, or once what it holds
    /// would land somewhere else. `place` rounds, so a block is drawn at its next step
    /// from half a step on, and letting go there must move it too: a stretch from an hour
    /// to 45 minutes (8 dots) showed the new end but opened the details page, as a click
    /// (his find 2026-11-23). What is drawn and what letting go does read this one flag.
    fn track(&self, d: &mut Drag, to: f32, to_col: usize) {
        (d.to, d.to_col) = (to, to_col);
        let lands = d.what.block().is_some_and(|i| self.place(d) != (self.blocks[i].col, self.blocks[i].start, self.blocks[i].end));
        d.moved |= lands || (to - d.from).abs() >= self.y(STEP);
    }

    /// What letting go makes. Each act it can send ends the panel's hold in one place
    /// (`mod.rs` `act`, its first lines): a new one goes in that list too.
    fn let_go(&self, d: &Drag) -> Act {
        let (on, start, end) = self.place(d);
        let k = |i: usize| (&self.blocks[i], self.days[self.blocks[i].col]);
        match d.what {
            Grab::Empty => Act::New(self.days[on], start, end),
            // A click on a block, not a drag: its details page (step 5).
            Grab::Move(i) | Grab::Stretch(i) | Grab::Start(i) if !d.moved => Act::Open(k(i).0.at, k(i).1),
            // Onto another day: a day's minutes for each column across (the week's days
            // follow each other), over midnight by `later`.
            Grab::Move(i) if (on, start) != (k(i).0.col, k(i).0.start) => Act::Move(k(i).0.at, k(i).1, start as i64 - k(i).0.start as i64 + DAY as i64 * (on as i64 - k(i).0.col as i64)),
            Grab::Stretch(i) if end != k(i).0.end => Act::Stretch(k(i).0.at, k(i).1, end),
            Grab::Start(i) if start != k(i).0.start => Act::Begin(k(i).0.at, k(i).1, start),
            _ => Act::Let,
        }
    }

    /// The line at the time now, across today's column, when today shows.
    fn now_line(&self, b: Rectangle) -> Option<Rectangle> {
        let (day, now) = self.now?;
        let (left, right) = self.column(b, day);
        let x = (b.x + left).round();
        Some(Rectangle { x, y: (b.y + self.y(now) - NOW / 2.0).round(), width: (b.x + right).round() - x, height: NOW })
    }

    /// An event's block, its name and times on it as they fit: two lines, else one. The
    /// event happening now (`line` crosses it) is Material's progress bar (`progress`), its
    /// words in the wider part, cut to it, in that part's ink: they never cross the gap (a
    /// text's clip box did not cut the letters in our painter, his photo 2026-12-05: two
    /// inks drawn whole made the words hollow).
    fn block(&self, renderer: &mut Renderer, r: Rectangle, named: Option<(&str, u32, u32)>, radius: border::Radius, line: Option<Rectangle>) {
        let c = self.colours;
        let face = |renderer: &mut Renderer, bounds: Rectangle, radius: border::Radius, colour| renderer.fill_quad(renderer::Quad { bounds, border: iced::Border { radius, ..Default::default() }, ..Default::default() }, colour);
        let parts = line.and_then(|l| progress(r, radius, l));
        let inks: Vec<(Rectangle, iced::Color)> = match &parts {
            None => {
                face(renderer, r, radius, c.primary);
                vec![(r, c.on_primary)]
            }
            Some(p) => {
                if let Some((bounds, radius)) = p.done {
                    face(renderer, bounds, radius, c.primary);
                }
                if let Some((bounds, radius)) = p.rest {
                    face(renderer, bounds, radius, c.secondary_container);
                }
                if let Some(bounds) = p.stop {
                    face(renderer, bounds, border::radius(STOP / 2.0), c.primary);
                }
                [p.done.map(|d| (d.0, c.on_primary)), p.rest.map(|t| (t.0, c.on_secondary_container))].into_iter().flatten().max_by(|a, b| a.0.width.total_cmp(&b.0.width)).into_iter().collect()
            }
        };
        let Some((name, start, end)) = named else { return };
        let (name_h, time_h) = (BODY * LINE_TIGHT, SMALL * LINE_TIGHT);
        let (first, two) = lines(r.height);
        let Some((r, ink)) = inks.into_iter().next() else { return };
        let room = r.width - 2.0 * SPACE_100;
        let at = |middle: f32| Point::new(r.x + SPACE_100, r.y + middle);
        let size = |h: f32| Size::new(room, h);
        if two {
            let times = format!("{} \u{2013} {}", clock(start), clock(end % DAY));
            renderer.fill_text(words(mp_ui::words::cut(name, BODY, room), BODY, size(name_h), text::Alignment::Left), at(first), ink, r);
            renderer.fill_text(words(mp_ui::words::cut(&times, SMALL, room), SMALL, size(time_h), text::Alignment::Left), at(first + (name_h + time_h) / 2.0), ink, r);
        } else {
            let line = format!("{name}, {}", clock(start));
            renderer.fill_text(words(mp_ui::words::cut(&line, SMALL, room), SMALL, size(time_h), text::Alignment::Left), at(first), ink, r);
        }
    }
}

impl Widget<Act, Theme, Renderer> for Hours {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    /// The last day's first and last hour boxes, for the list's bar beside them where it
    /// meets the card's corners (`mp_ui::scroll`, `press::Face`).
    fn operate(&mut self, _: &mut Tree, layout: Layout<'_>, _: &Renderer, operation: &mut dyn Operation) {
        for h in [0, 23] {
            let (at, radius) = self.hour(layout.bounds(), self.days.len() - 1, h);
            operation.custom(None, at, &mut press::Face(radius));
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.y(DAY)))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(limits.max().width, self.y(DAY)))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Act>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let at = cursor.position_in(b);
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        self.ease(s, b, shell);
        // Material's hover layer on the empty hour under the pointer, at once; none while a
        // press is held, on a block, or where the list's box hides the hours.
        let over = at.filter(|p| s.drag.is_none() && cursor.is_over(*viewport) && p.x >= self.gutter && self.under(*p, b) == Grab::Empty).map(|p| (self.col_at(b, p.x), (self.minute(p.y) / 60.0).clamp(0.0, 23.0) as u32));
        if over != s.over {
            s.over = over;
            shell.request_redraw();
        }
        match event {
            // The first picture: scrolled to its hour (the viewport is the part shown).
            Event::Window(window::Event::RedrawRequested(_)) if !s.scrolled => {
                s.scrolled = true;
                if let Some(top) = self.top {
                    shell.publish(Act::Scroll(self.y(top) - (viewport.y - b.y)));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = at {
                    let (what, col) = (self.under(p, b), self.col_at(b, p.x));
                    s.drag = Some(Drag { what, col, to_col: col, from: p.y, to: p.y, moved: false });
                    if let Grab::Move(i) = what {
                        s.held = Some((self.blocks[i].at, Corners::new([BLOCK; 4])));
                        self.ease(s, b, shell);
                    }
                    shell.publish(Act::Held);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(i) = at.and_then(|p| self.under(p, b).block()) {
                    shell.publish(Act::Menu(self.blocks[i].at, self.days[self.blocks[i].col]));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(d) = s.drag.take() {
                    self.ease(s, b, shell);
                    shell.publish(self.let_go(&d));
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            _ => {}
        }
        // While held: the pointer followed, even off the box (`land`: the list hands it
        // on lifted once it is outside).
        let Some(d) = s.drag.as_mut() else { return };
        let Some(p) = cursor.land().position() else { return };
        let (to, to_col) = ((p.y - b.y).clamp(0.0, b.height), self.col_at(b, p.x - b.x));
        if (to, to_col) != (d.to, d.to_col) {
            self.track(d, to, to_col);
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let c = self.colours;
        let label = Size::new(widest(), SMALL * LINE_TIGHT);
        for day in 0..self.days.len() {
            for h in 0..24 {
                let (bounds, radius) = self.hour(b, day, h);
                let face = if s.over == Some((day, h)) { mp_ui::paint::mix(c.surface_container_high, c.on_surface, HOVER) } else { c.surface_container_high };
                renderer.fill_quad(renderer::Quad { bounds, border: iced::Border { radius, ..Default::default() }, ..Default::default() }, face);
            }
        }
        for h in 0..24 {
            if h > 0 {
                // Its own box as its clip: the engine cuts a word only where that box
                // runs past the list's edge (a wider clip, the part shown, let the names
                // scrolled above the box draw over the tasks, 2026-11-22).
                let at = Point::new(b.x + label.width / 2.0, b.y + self.y(h * 60));
                let own = Rectangle::new(Point::new(b.x, at.y - label.height / 2.0), label);
                renderer.fill_text(words(clock(h * 60), SMALL, label, text::Alignment::Center), at, c.on_surface_variant, own);
            }
        }
        // The blocks, then a drag over empty hours and the new event being named (no
        // words: its name box is over it), side by side (`laid`).
        // The line at the time now, only where no event is happening: such an event shows
        // the time itself (`progress`), and a line under it would show in its gap.
        let line = self.now_line(b);
        let laid = self.laid(s.drag, b);
        if let Some(l) = line {
            let mut taken: Vec<(f32, f32)> = laid.iter().map(|k| k.0).filter(|r| crosses(*r, l)).map(|r| (r.x, r.x + r.width)).collect();
            taken.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut x = l.x;
            for (from, to) in taken.into_iter().chain([(l.x + l.width, l.x + l.width)]) {
                if from > x {
                    renderer.fill_quad(renderer::Quad { bounds: Rectangle { x, width: from - x, ..l }, ..Default::default() }, c.primary);
                }
                x = x.max(to);
            }
        }
        for (i, (r, start, end)) in laid.into_iter().enumerate() {
            let Some(k) = self.blocks.get(i) else {
                self.block(renderer, r, None, border::radius(BLOCK), line);
                continue;
            };
            let radius = match s.held {
                Some((at, corners)) if at == k.at => corners.radius(s.now),
                _ => border::radius(BLOCK),
            };
            self.block(renderer, r, Some((&k.name, start, end)), radius, line);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        let shown = |what, held| match what {
            Grab::Stretch(_) | Grab::Start(_) => mouse::Interaction::ResizingVertically,
            Grab::Move(_) if held => mouse::Interaction::Grabbing,
            Grab::Move(_) => mouse::Interaction::Grab,
            Grab::Empty => mouse::Interaction::Pointer,
        };
        if let Some(d) = tree.state.downcast_ref::<State>().drag {
            return shown(d.what, true);
        }
        let b = layout.bounds();
        cursor.position_in(b).map_or(mouse::Interaction::None, |p| shown(self.under(p, b), false))
    }
}

/// Material's progress bar (`LinearProgressIndicatorTokens`, the Material Sheet's Progress
/// indicators row): `TrackActiveSpace` 4 between the done part and the rest, `StopSize` 4
/// (they move into mp-ui with Material Look app step 7, sliders and progress bars).
const TRACK_GAP: f32 = SPACE_50;
const STOP: f32 = 4.0;

/// The event happening now drawn as Material's progress bar (his pick 2026-12-05 off a
/// compare page, over a line split round the event: a short one had no room): the part
/// done `primary`, `TRACK_GAP`, the rest `secondary_container` with the `primary` stop dot
/// `STOP` in from its end; inside corners `slider::INSIDE` (the bar's full round at 4
/// thick). How much is done is read off where `line` crosses the block (a block's height is
/// its minutes), so a block laid narrow or still being dragged fills the same.
struct Progress {
    done: Option<(Rectangle, border::Radius)>,
    rest: Option<(Rectangle, border::Radius)>,
    stop: Option<Rectangle>,
}

fn progress(r: Rectangle, radius: border::Radius, l: Rectangle) -> Option<Progress> {
    use mp_ui::slider::INSIDE;
    if !crosses(r, l) {
        return None;
    }
    let share = ((l.y + l.height / 2.0 - r.y) / r.height).clamp(0.0, 1.0);
    let at = (r.x + r.width * share).round();
    let half = TRACK_GAP / 2.0;
    let done = Rectangle { width: at - half - r.x, ..r };
    let rest = Rectangle { x: at + half, width: r.x + r.width - at - half, ..r };
    let stop = (rest.width > 3.0 * STOP).then(|| Rectangle::new(Point::new(rest.x + rest.width - 2.0 * STOP, (r.y + (r.height - STOP) / 2.0).round()), Size::new(STOP, STOP)));
    Some(Progress {
        done: (done.width > 0.0).then_some((done, border::Radius { top_right: INSIDE, bottom_right: INSIDE, ..radius })),
        rest: (rest.width > 0.0).then_some((rest, border::Radius { top_left: INSIDE, bottom_left: INSIDE, ..radius })),
        stop,
    })
}

/// Whether line `l` crosses block `r`.
fn crosses(r: Rectangle, l: Rectangle) -> bool {
    l.x < r.x + r.width && r.x < l.x + l.width && l.y < r.y + r.height && r.y < l.y + l.height
}

/// The new event's name box, over its block: `on_accent` words on the block's accent.
fn name_box<'a>(name: &'a str, c: Colours) -> iced::widget::TextInput<'a, Act> {
    mp_ui::field::on("Add a title", name, c.on_primary).id(name_id()).on_input(Act::Name).on_submit(Act::Named).padding([SPACE_50, SPACE_100])
}

/// Cells over the days' columns of hours `width` wide (`day_room`): the names column
/// left blank, each cell as wide as its day, on the whole dots the hours round to.
fn over_columns<'a>(cells: Vec<Element<'a, Act>>, width: f32, gutter: f32) -> Row<'a, Act> {
    let n = cells.len();
    let (mut at, mut out) = (0.0, Row::new());
    for (i, cell) in cells.into_iter().enumerate() {
        let (left, right) = day_room(width, gutter, n, i);
        let (left, right) = (left.round(), right.round());
        out = out.push(space().width(left - at)).push(container(cell).width(right - left));
        at = right;
    }
    out
}

/// The week's day squares over its columns: the month's days (`month.rs`: the weekday
/// over a 40 square, rounded 12 and 8 while held, acting on release with Material's
/// hover layer; the picked day `primary`, today `secondary_container`); a click picks it.
fn header<'a>(days: &[Day], picked: Day, today: Day, c: Colours) -> Vec<Element<'a, Act>> {
    let cells = days.iter().enumerate().map(|(i, &day)| {
        let (face, ink) = match day {
            d if d == picked => (c.primary, c.on_primary),
            d if d == today => (c.secondary_container, c.on_secondary_container),
            _ => (iced::Color::TRANSPARENT, c.on_surface),
        };
        let number = container(iced::widget::text(day.2.to_string()).size(BODY).font(BOLD).color(ink)).center(super::month::DAY);
        let look = press::Look { face, words: ink, rest: [CORNER_MEDIUM; 4], held: Some([CORNER_SMALL; 4]) };
        let square = press::button(number, look, Some(Act::Day(day))).width(press::Width::Fixed(super::month::DAY)).height(super::month::DAY);
        let name = iced::widget::text(super::month::WEEKDAYS[i]).size(SMALL).font(BOLD).line_height(LINE_TIGHT).color(c.outline);
        column![name, square].spacing(SPACE_50).align_x(iced::Alignment::Center).width(Length::Fill).into()
    });
    cells.collect()
}

/// The hours box's insides: over a week its day squares (`header`); the days' all-day
/// pills (when they have some), then the hours, scrolling, gliding on the wheel
/// (`mp_ui::scroll::smooth`). `days`: the days shown and their items, one column each
/// (the picked day, or its week at full size); `now`: today and the time now; `new`: the
/// new event being named (its day, start, end), with what is typed; `width`: the hours'
/// width, for what sits over them; `first`: scrolled to their first hour on their first
/// picture (not when the panel put them back).
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(days: Vec<(Day, Vec<Item>)>, picked: Day, now: (Day, u32), new: Option<(Day, u32, u32)>, name: &'a str, c: Colours, width: f32, first: bool) -> Element<'a, Act> {
    let gutter = gutter();
    let n = days.len();
    let shown: Vec<Day> = days.iter().map(|(d, _)| *d).collect();
    let col = |day: Day| shown.iter().position(|d| *d == day);
    let room = |n: usize| day_room(width, gutter, n, 0);
    let pills = |items: &[Item], day: Day, room: f32| -> Vec<Element<'a, Act>> {
        let pills = items.iter().filter(|i| !i.task && i.start.is_some_and(|s| s.min.is_none())).map(|i| {
            let words = iced::widget::text(mp_ui::words::cut(&i.name, SMALL, room - 2.0 * SPACE_150)).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(c.on_primary);
            let pill = container(words).padding([SPACE_50, SPACE_150]).style(move |_| container::Style { background: Some(c.primary.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
            mouse_area(pill).on_press(Act::Open(i.at, day)).on_right_press(Act::Menu(i.at, day)).interaction(iced::mouse::Interaction::Pointer).into()
        });
        pills.collect()
    };
    let wrap = |pills: Vec<Element<'a, Act>>| -> Element<'a, Act> { row(pills).spacing(SPACE_50).wrap().vertical_spacing(SPACE_50).into() };
    // A day alone: its pills across the whole box, as before the week.
    let all_day: Option<Element<'a, Act>> = if n == 1 {
        let one = pills(&days[0].1, days[0].0, width);
        (!one.is_empty()).then(|| wrap(one))
    } else {
        let each: Vec<Vec<Element<'a, Act>>> = days.iter().map(|(d, items)| pills(items, *d, room(n).1 - room(n).0)).collect();
        each.iter().any(|p| !p.is_empty()).then(|| over_columns(each.into_iter().map(wrap).collect(), width, gutter).into())
    };
    // The week's list starts `PANEL_PAD` over its first hours (`list` below), so what
    // sits over it keeps no room of its own under it.
    let week = n > 1;
    let under = if week { iced::Padding { top: SPACE_100, ..Default::default() } } else { iced::Padding { bottom: SPACE_100, ..Default::default() } };
    // Always one first child, so the list keeps its place as pills come and go.
    let top: Element<'a, Act> = all_day.map_or_else(|| space().into(), |pills| container(pills).padding(under).into());
    let over: Element<'a, Act> = if week { over_columns(header(&shown, picked, now.0, c), width, gutter).into() } else { space().into() };
    let blocks: Vec<Block> = days.iter().enumerate().flat_map(|(col, (d, items))| blocks(items, *d).into_iter().map(move |k| Block { col, ..k })).collect();
    let now = col(now.0).map(|i| (i, now.1));
    let new = new.and_then(|(on, start, end)| col(on).map(|i| (i, start, end)));
    let top_minute = first.then(|| now.map_or(8 * 60, |(_, m)| m.saturating_sub(60)));
    // The hours share the room the list gets (measured as it is laid out, never worked
    // out from the panel's sizes), on whole quarter dots so a day adds up exactly; never
    // under `HOUR`, where they scroll.
    let list = responsive(move |room| {
        // The week's list takes its top as a card's (his ask 2026-12-04: "top right
        // (where the scroll bar goes to the top) does the same thing as the bottom"): its
        // bar flows round the first hours as at the bottom, so they sit `PANEL_PAD` under
        // its top as the last hours over its bottom. A lone day's top is under the corner
        // button's notch: a plain end.
        let clear = mp_ui::scroll::clear();
        let pad = iced::Padding { top: if week { clear.top } else { 0.0 }, ..clear };
        let hour = (((room.height - pad.top - pad.bottom) / 24.0 * 4.0).floor() / 4.0).max(HOUR);
        let width = room.width - clear.left - clear.right;
        let field: Element<'a, Act> = match new {
            // In the new block's place (`Hours::laid`: the same spans, the same columns
            // of the hours' own width), its words where the block's name will be
            // (`lines`): the box's own padding above them.
            Some((on, start, end)) => {
                let spans: Vec<(usize, u32, u32)> = blocks.iter().map(|k| (k.col, k.start, k.end)).chain([(on, start, end)]).collect();
                let (left, right) = across(&spans, n, |c| day_room(width, gutter, n, c))[blocks.len()];
                let (top, bottom) = (y(start, hour), y(end, hour));
                pin(container(name_box(name, c)).width(right.round() - left.round() - STROKE)).x(left.round()).y(top + lines(bottom - top - STROKE).0 - BODY * LINE_TIGHT / 2.0 - SPACE_50).into()
            }
            None => space().into(),
        };
        let hours = Element::new(Hours { blocks: blocks.clone(), days: shown.clone(), now, top: top_minute, new, gutter, hour, colours: c });
        mp_ui::scroll::list(container(stack![hours, field]).padding(pad), c).id(scroll_id()).height(Length::Fill).card(week).into()
    });
    column![over, top, list].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_event_happening_now_is_a_progress_bar() {
        let r = Rectangle::new(Point::new(10.0, 100.0), Size::new(200.0, 88.0));
        let round = border::radius(BLOCK);
        let line = |y: f32| Rectangle::new(Point::new(0.0, y - NOW / 2.0), Size::new(400.0, NOW));
        assert!(progress(r, round, line(300.0)).is_none(), "an event not happening now is a plain block");
        let half = progress(r, round, line(144.0)).expect("half way through");
        let (done, rest) = (half.done.unwrap(), half.rest.unwrap());
        assert_eq!((done.0.x, done.0.width), (10.0, 98.0));
        assert_eq!((rest.0.x, rest.0.width), (112.0, 98.0), "TRACK_GAP between the parts");
        assert_eq!((done.1.top_left, done.1.top_right), (BLOCK, mp_ui::slider::INSIDE));
        assert_eq!((rest.1.bottom_left, rest.1.bottom_right), (mp_ui::slider::INSIDE, BLOCK));
        assert_eq!(half.stop.map(|s| s.x + s.width), Some(210.0 - STOP));
        let short = Rectangle::new(Point::new(10.0, 100.0), Size::new(200.0, HOUR / 4.0));
        assert!(progress(short, round, line(104.0)).is_some_and(|p| p.done.is_some() && p.rest.is_some()), "a 15-minute event fills too");
        assert!(progress(r, round, line(100.5)).is_some_and(|p| p.done.is_none()), "just started: nothing done yet");
    }

    const MON: Day = (2026, 10, 23);

    fn event(at: usize, from: u32, to: Option<When>) -> Item {
        Item { at, task: false, name: format!("e{at}"), start: Some(When { day: MON, min: Some(from) }), end: to, done: false, repeats: false, remind: Vec::new() }
    }

    fn till(min: u32) -> Option<When> {
        Some(When { day: MON, min: Some(min) })
    }

    /// Down the hours at their least height.
    fn y(min: u32) -> f32 {
        super::y(min, HOUR)
    }

    fn hours(items: &[Item]) -> Hours {
        Hours { blocks: blocks(items, MON), days: vec![MON], now: None, top: None, new: None, gutter: 0.0, hour: HOUR, colours: mp_ui::colours::load() }
    }

    #[test]
    fn ones_that_meet_share_the_width() {
        // 9-10 and 9:30-10:30 meet; 10-11 takes the first column again; 11-12 alone.
        let spans = [(540, 600), (570, 630), (600, 660), (660, 720)];
        assert_eq!(lay(&spans, 0.0, 200.0), [(0.0, 100.0), (100.0, 200.0), (0.0, 100.0), (0.0, 200.0)]);
        // In any order: each keeps its own place.
        assert_eq!(lay(&[(660, 720), (570, 630), (540, 600)], 0.0, 200.0), [(0.0, 200.0), (100.0, 200.0), (0.0, 100.0)]);
        // Past midnight: to the day's end; no end: one step.
        let late = [event(0, 23 * 60, Some(When { day: (2026, 10, 24), min: Some(60) })), event(1, 600, None)];
        let ends: Vec<_> = blocks(&late, MON).iter().map(|k| (k.start, k.end)).collect();
        assert_eq!(ends, [(600, 615), (1380, DAY)]);
    }

    #[test]
    fn presses_land_on_steps() {
        let h = hours(&[event(0, 540, till(600))]);
        let drag = |what, from: u32, to: u32| Drag { what, col: 0, to_col: 0, from: y(from), to: y(to), moved: from.abs_diff(to) >= STEP };
        // A click: the hour pressed, an hour long; at 11:50 PM, the day's last hour.
        assert_eq!(h.place(&drag(Grab::Empty, 560, 565)), (0, 540, 600));
        assert_eq!(h.place(&drag(Grab::Empty, 1430, 1430)), (0, 1380, DAY));
        // Over empty hours, either way: out to whole steps.
        assert_eq!(h.place(&drag(Grab::Empty, 550, 620)), (0, 540, 630));
        assert_eq!(h.place(&drag(Grab::Empty, 620, 550)), (0, 540, 630));
        // A block moved by the nearest step, kept inside the day; stretched, one step at least.
        assert_eq!(h.place(&drag(Grab::Move(0), 560, 597)), (0, 570, 630));
        assert_eq!(h.place(&drag(Grab::Move(0), 560, 1440)), (0, 1380, DAY));
        assert_eq!(h.place(&drag(Grab::Stretch(0), 600, 650)), (0, 540, 645));
        assert_eq!(h.place(&drag(Grab::Stretch(0), 600, 0)), (0, 540, 555));
        // Its top pulled: the start alone, one step short of its end at most.
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 510)), (0, 510, 600));
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 700)), (0, 585, 600));
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 0)), (0, 0, 600));
        assert!(matches!(h.let_go(&drag(Grab::Start(0), 540, 510)), Act::Begin(0, MON, 510)));
        assert!(matches!(h.let_go(&drag(Grab::Start(0), 540, 542)), Act::Open(0, MON)));
        // A press on its top, middle and bottom.
        let b = Rectangle::new(Point::ORIGIN, Size::new(300.0, y(DAY)));
        assert!(h.under(Point::new(10.0, y(540) + 2.0), b) == Grab::Start(0));
        assert!(h.under(Point::new(10.0, y(570)), b) == Grab::Move(0));
        assert!(h.under(Point::new(10.0, y(600) - 3.0), b) == Grab::Stretch(0));
        assert!(h.under(Point::new(10.0, y(700)), b) == Grab::Empty);
        assert!(matches!(h.let_go(&drag(Grab::Move(0), 560, 565)), Act::Open(0, MON)));
        assert!(matches!(h.let_go(&drag(Grab::Stretch(0), 600, 603)), Act::Open(0, MON)));
        assert!(matches!(h.let_go(&drag(Grab::Move(0), 560, 600)), Act::Move(0, MON, 45)));
    }

    #[test]
    fn new_and_held_blocks_sit_beside_the_rest() {
        // 3-4 AM, and a new one 3:30-4:30 being named over it: halves, words apart (his
        // find 2026-11-23: both drawn across, the old times under the typed name).
        let b = Rectangle::new(Point::ORIGIN, Size::new(200.0, y(DAY)));
        let mut h = hours(&[event(0, 180, till(240))]);
        h.new = Some((0, 210, 270));
        let across = |h: &Hours, drag| h.laid(drag, b).iter().map(|(r, ..)| (r.x, r.width)).collect::<Vec<_>>();
        assert_eq!(across(&h, None), [(0.0, 99.0), (100.0, 99.0)]);
        // A press finds the old block in its own half only.
        assert!(h.under(Point::new(50.0, y(200)), b) == Grab::Move(0));
        assert!(h.under(Point::new(150.0, y(200)), b) == Grab::Empty);
        // 9-10 held over 11-12 (each alone at rest): beside it while held, as once let go.
        let h = hours(&[event(0, 540, till(600)), event(1, 660, till(720))]);
        let held = Drag { what: Grab::Move(0), col: 0, to_col: 0, from: y(570), to: y(690), moved: true };
        assert_eq!(h.place(&held), (0, 660, 720));
        assert_eq!(across(&h, None), [(0.0, 199.0), (0.0, 199.0)]);
        assert_eq!(across(&h, Some(held)), [(0.0, 99.0), (100.0, 99.0)]);
        // A new one dragged out over 9-10: beside it too.
        let out = Drag { what: Grab::Empty, col: 0, to_col: 0, from: y(570), to: y(630), moved: true };
        assert_eq!(across(&h, Some(out)), [(0.0, 99.0), (0.0, 199.0), (100.0, 99.0)]);
    }

    #[test]
    fn a_drag_shown_is_a_drag_let_go() {
        // 9-10, its bottom pulled up 8 dots (under a step, over half): drawn and let go at 9:45.
        let h = hours(&[event(0, 540, till(600))]);
        let pulled = |by: f32| {
            let mut d = Drag { what: Grab::Stretch(0), col: 0, to_col: 0, from: y(600), to: y(600), moved: false };
            h.track(&mut d, y(600) - by, 0);
            d
        };
        assert_eq!(h.place(&pulled(8.0)), (0, 540, 585));
        assert!(matches!(h.let_go(&pulled(8.0)), Act::Stretch(0, MON, 585)));
        // 3 dots: nothing would move, a click.
        assert!(matches!(h.let_go(&pulled(3.0)), Act::Open(0, MON)));
    }

    #[test]
    fn a_week_lays_each_day_alone_and_moves_blocks_across_days() {
        // Monday 9-10 and Wednesday 9:30-10:30: each its own day's whole width.
        let days: Vec<Day> = (0..7).map(|i| ics::day_of(ics::serial(MON) + i)).collect();
        let wed = days[2];
        let late = Item { start: Some(When { day: wed, min: Some(570) }), end: Some(When { day: wed, min: Some(630) }), ..event(1, 0, None) };
        let mut shown = blocks(&[event(0, 540, till(600))], MON);
        shown.extend(blocks(&[late], wed).into_iter().map(|k| Block { col: 2, ..k }));
        let h = Hours { blocks: shown, days: days.clone(), now: None, top: None, new: None, gutter: 0.0, hour: HOUR, colours: mp_ui::colours::load() };
        // Seven days 100 wide, `COLUMNS_GAP` apart.
        let b = Rectangle::new(Point::ORIGIN, Size::new(700.0 + 6.0 * COLUMNS_GAP, y(DAY)));
        assert_eq!(h.laid(None, b).iter().map(|(r, ..)| (r.x, r.width)).collect::<Vec<_>>(), [(0.0, 99.0), (204.0, 99.0)]);
        // Only the week's own four corners round (his ask 2026-12-04).
        let corners = |c, hour| h.hour(b, c, hour).1;
        assert_eq!((corners(0, 0).top_left, corners(0, 0).top_right, corners(6, 0).top_right, corners(6, 23).bottom_right, corners(0, 23).bottom_left), (WEEK_ENDS, BETWEEN, WEEK_ENDS, WEEK_ENDS, WEEK_ENDS));
        assert_eq!((corners(3, 0).top_left, corners(6, 12).top_right), (BETWEEN, BETWEEN));
        // The day a press lands on: the one it is in, in a gap the nearer side.
        assert_eq!([50.0, 100.5, 101.5, 711.0].map(|x| h.col_at(b, x)), [0, 0, 1, 6]);
        assert!(h.under(Point::new(250.0, y(600)), b) == Grab::Move(1));
        assert!(h.under(Point::new(50.0, y(700)), b) == Grab::Empty);
        // Monday 9-10 dragged onto Thursday, half an hour lower: three days and 30
        // minutes on, landing at 9:30 on Thursday.
        let held = Drag { what: Grab::Move(0), col: 0, to_col: 0, from: y(560), to: y(560), moved: false };
        let mut d = held;
        h.track(&mut d, y(590), 3);
        assert_eq!(h.place(&d), (3, 570, 630));
        assert!(matches!(h.let_go(&d), Act::Move(0, MON, 4350)));
        assert_eq!(later(When { day: MON, min: Some(540) }, 4350).text(), "20261126T093000");
        // Sideways only, the same hours: still a move, a day on.
        let mut d = held;
        h.track(&mut d, y(561), 1);
        assert!(matches!(h.let_go(&d), Act::Move(0, MON, 1440)));
        // A new one dragged out stays on the day pressed, wherever the pointer goes.
        let mut d = Drag { what: Grab::Empty, col: 4, to_col: 4, from: y(600), to: y(600), moved: false };
        h.track(&mut d, y(660), 5);
        assert!(matches!(h.let_go(&d), Act::New(day, 600, 660) if day == days[4]));
    }

    #[test]
    fn times_cross_midnight() {
        assert_eq!(when(MON, DAY as i64), When { day: (2026, 10, 24), min: Some(0) });
        assert_eq!(later(When { day: MON, min: Some(23 * 60 + 30) }, 60).text(), "20261124T003000");
        assert_eq!(later(When { day: (2026, 11, 1), min: Some(30) }, -60).text(), "20261130T233000");
    }
}
