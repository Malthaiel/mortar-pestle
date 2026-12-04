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

use std::sync::OnceLock;

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::widget::{Id, column, container, mouse_area, pin, row, space, stack};
use iced::{Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, border, window};

use super::Act;
use super::ics::{self, Day, When};
use super::store::Item;
use super::tasks::clock;
use crate::colours::Colours;
use iced::time::Instant;
use mp_ui::MEDIUM;
use mp_ui::press::{self, Corners};
use mp_ui::style::{BODY, CONTROL_LG, HOVER, SPACE_50, SPACE_100, SPACE_150, SPACE_25, LINE_TIGHT, CORNER_FULL, CORNER_EXTRA_LARGE, CORNER_EXTRA_SMALL, SMALL, STROKE};

/// An hour's height: the rulebook's large control, so a 15-minute step is 11, whole dots.
const HOUR: f32 = CONTROL_LG;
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

fn y(min: u32) -> f32 {
    min as f32 * HOUR / 60.0
}

fn minute(y: f32) -> f32 {
    y / HOUR * 60.0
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

/// A timed event as the hours show it: minutes of its day.
struct Block {
    at: usize,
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
            Some(Block { at: i.at, start, end: end.max(start + STEP).min(DAY), name: i.name.clone() })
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

/// A press held: from where (down the hours), to where now; past one step it is a drag.
#[derive(Clone, Copy)]
struct Drag {
    what: Grab,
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
    /// The empty hour under the pointer: its hover patch (Material Look app step 4, his
    /// pick 2026-12-04: today's look plus the patches).
    over: Option<u32>,
    now: Instant,
}

impl Default for State {
    fn default() -> Self {
        Self { drag: None, scrolled: false, held: None, over: None, now: Instant::now() }
    }
}

struct Hours {
    blocks: Vec<Block>,
    day: Day,
    /// The time now in minutes, on today.
    now: Option<u32>,
    /// The minute the first picture puts at the top; none when the panel put its lists
    /// back where they were (reopened as it shut).
    top: Option<u32>,
    /// The new event being named, drawn as a block (its name box over it).
    new: Option<(u32, u32)>,
    gutter: f32,
    colours: Colours,
}

impl Hours {
    /// Hour `h`'s `raised` box on the hours at `b`, joined to the next (small corners
    /// where they meet, Settings' middle rows): the gap between them is the hour's line.
    fn hour(&self, b: Rectangle, h: u32) -> (Rectangle, border::Radius) {
        let top = y(h * 60) + if h > 0 { SPACE_25 / 2.0 } else { 0.0 };
        let bottom = y((h + 1) * 60) - if h < 23 { SPACE_25 / 2.0 } else { 0.0 };
        let [top_left, top_right, bottom_right, bottom_left] = press::joined(h as usize, 24, BETWEEN);
        let at = Rectangle { x: b.x + self.gutter, y: (b.y + top).round(), width: b.width - self.gutter, height: bottom - top };
        (at, border::Radius { top_left, top_right, bottom_right, bottom_left })
    }

    /// The blocks' room across: the hour boxes' whole width (his ask 2026-11-22: to
    /// their edges, so a held block, its corners eased to the boxes', fills them).
    fn room(&self, b: Rectangle) -> (f32, f32) {
        (self.gutter, b.width)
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
        let mut spans: Vec<(u32, u32)> = self.blocks.iter().enumerate().map(|(i, k)| held(i).unwrap_or((k.start, k.end))).collect();
        spans.extend(drag.filter(|d| d.what == Grab::Empty && d.moved).map(|d| self.place(&d)));
        spans.extend(self.new);
        let (left, right) = self.room(b);
        lay(&spans, left, right).into_iter().zip(spans).map(|((l, r), (start, end))| (self.span(b, l, r, start, end), start, end)).collect()
    }

    /// From `left` to `right` across, `start` to `end` down, whole dots, a line short of
    /// its neighbours.
    fn span(&self, b: Rectangle, left: f32, right: f32, start: u32, end: u32) -> Rectangle {
        let (x, top) = ((b.x + left).round(), (b.y + y(start)).round());
        Rectangle { x, y: top, width: (b.x + right).round() - x - STROKE, height: ((b.y + y(end)).round() - top - STROKE).max(STROKE) }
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

    /// Where a press puts what it holds, as it stands: a click, an hour from the hour
    /// pressed; a drag over empty hours, start to end; a block moved or stretched, on
    /// whole steps, kept inside the day.
    fn place(&self, d: &Drag) -> (u32, u32) {
        let (a, b) = (minute(d.from), minute(d.to));
        let step = |m: f32, up: bool| ((if up { (m / STEP as f32).ceil() } else { (m / STEP as f32).floor() }) as u32 * STEP).min(DAY);
        match d.what {
            Grab::Empty if !d.moved => {
                let h = (a as u32 / 60 * 60).min(DAY - 60);
                (h, h + 60)
            }
            Grab::Empty => {
                let lo = step(a.min(b), false).min(DAY - STEP);
                (lo, step(a.max(b), true).max(lo + STEP))
            }
            Grab::Move(i) => {
                let k = &self.blocks[i];
                let by = (((b - a) / STEP as f32).round() as i64 * STEP as i64).clamp(-(k.start as i64), (DAY - k.end) as i64);
                ((k.start as i64 + by) as u32, (k.end as i64 + by) as u32)
            }
            Grab::Stretch(i) => {
                let k = &self.blocks[i];
                (k.start, ((((k.end as f32 + b - a) / STEP as f32).round().max(0.0) as u32) * STEP).max(k.start + STEP).min(DAY))
            }
            Grab::Start(i) => {
                let k = &self.blocks[i];
                (((((k.start as f32 + b - a) / STEP as f32).round().max(0.0) as u32) * STEP).min(k.end - STEP), k.end)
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
    fn track(&self, d: &mut Drag, to: f32) {
        d.to = to;
        let lands = d.what.block().is_some_and(|i| self.place(d) != (self.blocks[i].start, self.blocks[i].end));
        d.moved |= lands || (to - d.from).abs() >= y(STEP);
    }

    /// What letting go makes. Each act it can send ends the panel's hold in one place
    /// (`mod.rs` `act`, its first lines): a new one goes in that list too.
    fn let_go(&self, d: &Drag) -> Act {
        let (start, end) = self.place(d);
        match d.what {
            Grab::Empty => Act::New(start, end),
            // A click on a block, not a drag: its details page (step 5).
            Grab::Move(i) | Grab::Stretch(i) | Grab::Start(i) if !d.moved => Act::Open(self.blocks[i].at, self.day),
            Grab::Move(i) if start != self.blocks[i].start => Act::Move(self.blocks[i].at, self.day, start as i64 - self.blocks[i].start as i64),
            Grab::Stretch(i) if end != self.blocks[i].end => Act::Stretch(self.blocks[i].at, self.day, end),
            Grab::Start(i) if start != self.blocks[i].start => Act::Begin(self.blocks[i].at, self.day, start),
            _ => Act::Let,
        }
    }

    /// An event's block, its name and times on it as they fit: two lines, else one.
    fn block(&self, renderer: &mut Renderer, r: Rectangle, named: Option<(&str, u32, u32)>, radius: border::Radius) {
        let c = self.colours;
        renderer.fill_quad(renderer::Quad { bounds: r, border: iced::Border { radius, ..Default::default() }, ..Default::default() }, c.primary);
        let Some((name, start, end)) = named else { return };
        let room = r.width - 2.0 * SPACE_100;
        let (name_h, time_h) = (BODY * LINE_TIGHT, SMALL * LINE_TIGHT);
        let (first, two) = lines(r.height);
        let at = |middle: f32| Point::new(r.x + SPACE_100, r.y + middle);
        let size = |h: f32| Size::new(room, h);
        if two {
            let times = format!("{} \u{2013} {}", clock(start), clock(end % DAY));
            renderer.fill_text(words(mp_ui::words::cut(name, BODY, room), BODY, size(name_h), text::Alignment::Left), at(first), c.on_primary, r);
            renderer.fill_text(words(mp_ui::words::cut(&times, SMALL, room), SMALL, size(time_h), text::Alignment::Left), at(first + (name_h + time_h) / 2.0), c.on_primary, r);
        } else {
            let line = format!("{name}, {}", clock(start));
            renderer.fill_text(words(mp_ui::words::cut(&line, SMALL, room), SMALL, size(time_h), text::Alignment::Left), at(first), c.on_primary, r);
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

    /// The first and last hour's boxes, for the list's bar where it meets the card's
    /// corners (`mp_ui::scroll`, `press::Face`).
    fn operate(&mut self, _: &mut Tree, layout: Layout<'_>, _: &Renderer, operation: &mut dyn Operation) {
        for h in [0, 23] {
            let (at, radius) = self.hour(layout.bounds(), h);
            operation.custom(None, at, &mut press::Face(radius));
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(y(DAY)))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(limits.max().width, y(DAY)))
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
        let over = at.filter(|p| s.drag.is_none() && cursor.is_over(*viewport) && p.x >= self.gutter && self.under(*p, b) == Grab::Empty).map(|p| (minute(p.y) / 60.0).clamp(0.0, 23.0) as u32);
        if over != s.over {
            s.over = over;
            shell.request_redraw();
        }
        match event {
            // The first picture: scrolled to its hour (the viewport is the part shown).
            Event::Window(window::Event::RedrawRequested(_)) if !s.scrolled => {
                s.scrolled = true;
                if let Some(top) = self.top {
                    shell.publish(Act::Scroll(y(top) - (viewport.y - b.y)));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = at {
                    let what = self.under(p, b);
                    s.drag = Some(Drag { what, from: p.y, to: p.y, moved: false });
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
                    shell.publish(Act::Menu(self.blocks[i].at, self.day));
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
        let to = (p.y - b.y).clamp(0.0, b.height);
        if to != d.to {
            self.track(d, to);
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let c = self.colours;
        let across = |top: f32, h: f32| Rectangle { x: b.x + self.gutter, y: (b.y + top).round(), width: b.width - self.gutter, height: h };
        let label = Size::new(widest(), SMALL * LINE_TIGHT);
        for h in 0..24 {
            let (bounds, radius) = self.hour(b, h);
            let face = if s.over == Some(h) { mp_ui::paint::mix(c.surface_container_high, c.on_surface, HOVER) } else { c.surface_container_high };
            renderer.fill_quad(renderer::Quad { bounds, border: iced::Border { radius, ..Default::default() }, ..Default::default() }, face);
        }
        for h in 0..24 {
            if h > 0 {
                // Its own box as its clip: the engine cuts a word only where that box
                // runs past the list's edge (a wider clip, the part shown, let the names
                // scrolled above the box draw over the tasks, 2026-11-22).
                let at = Point::new(b.x + label.width / 2.0, b.y + y(h * 60));
                let own = Rectangle::new(Point::new(b.x, at.y - label.height / 2.0), label);
                renderer.fill_text(words(clock(h * 60), SMALL, label, text::Alignment::Center), at, c.on_surface_variant, own);
            }
        }
        // The blocks, then a drag over empty hours and the new event being named (no
        // words: its name box is over it), side by side (`laid`).
        for (i, (r, start, end)) in self.laid(s.drag, b).into_iter().enumerate() {
            let Some(k) = self.blocks.get(i) else {
                self.block(renderer, r, None, border::radius(BLOCK));
                continue;
            };
            let radius = match s.held {
                Some((at, corners)) if at == k.at => corners.radius(s.now),
                _ => border::radius(BLOCK),
            };
            self.block(renderer, r, Some((&k.name, start, end)), radius);
        }
        if let Some(now) = self.now {
            renderer.fill_quad(renderer::Quad { bounds: across(y(now) - NOW / 2.0, NOW), ..Default::default() }, c.primary);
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

/// The new event's name box, over its block: `on_accent` words on the block's accent.
fn name_box<'a>(name: &'a str, c: Colours) -> iced::widget::TextInput<'a, Act> {
    mp_ui::field::on("Add a title", name, c.on_primary).id(name_id()).on_input(Act::Name).on_submit(Act::Named).padding([SPACE_50, SPACE_100])
}

/// The hours box's insides: the day's all-day pills (when it has some), then the hours,
/// scrolling, gliding on the wheel (`mp_ui::scroll::smooth`). `now`: the time now, on
/// today; `new`: the new event being named, with what is typed; `first`: scrolled to
/// their first hour on their first picture (not when the panel put them back).
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(items: &[Item], day: Day, now: Option<u32>, new: Option<(u32, u32)>, name: &'a str, c: Colours, width: f32, first: bool) -> Element<'a, Act> {
    let gutter = gutter();
    let pills = items.iter().filter(|i| !i.task && i.start.is_some_and(|s| s.min.is_none())).map(|i| {
        let words = iced::widget::text(mp_ui::words::cut(&i.name, SMALL, width - 2.0 * SPACE_150)).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(c.on_primary);
        let pill = container(words).padding([SPACE_50, SPACE_150]).style(move |_| container::Style { background: Some(c.primary.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
        mouse_area(pill).on_press(Act::Open(i.at, day)).on_right_press(Act::Menu(i.at, day)).interaction(iced::mouse::Interaction::Pointer).into()
    });
    let pills: Vec<Element<'a, Act>> = pills.collect();
    // Always one first child, so the list keeps its place as pills come and go.
    let top: Element<'a, Act> = if pills.is_empty() { space().into() } else { container(row(pills).spacing(SPACE_50).wrap().vertical_spacing(SPACE_50)).padding(iced::Padding { bottom: SPACE_100, ..Default::default() }).into() };
    let shown = blocks(items, day);
    let field: Element<'a, Act> = match new {
        // In the new block's column (`Hours::laid`: the same spans, the room `width`
        // across as the hours' own), its words where the block's name will be
        // (`lines`): the box's own padding above them.
        Some((start, end)) => {
            let spans: Vec<(u32, u32)> = shown.iter().map(|k| (k.start, k.end)).chain([(start, end)]).collect();
            let (left, right) = lay(&spans, gutter, width)[shown.len()];
            pin(container(name_box(name, c)).width(right.round() - left.round() - STROKE)).x(left.round()).y(y(start) + lines(y(end) - y(start) - STROKE).0 - BODY * LINE_TIGHT / 2.0 - SPACE_50).into()
        }
        None => space().into(),
    };
    let hours = Element::new(Hours { blocks: shown, day, now, top: first.then(|| now.map_or(8 * 60, |n| n.saturating_sub(60))), new, gutter, colours: c });
    let list = mp_ui::scroll::list(container(stack![hours, field]).padding(iced::Padding { top: 0.0, ..mp_ui::scroll::clear() }), c).id(scroll_id()).height(Length::Fill).card(false);
    column![top, list].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Day = (2026, 10, 23);

    fn event(at: usize, from: u32, to: Option<When>) -> Item {
        Item { at, task: false, name: format!("e{at}"), start: Some(When { day: MON, min: Some(from) }), end: to, done: false, repeats: false, remind: Vec::new() }
    }

    fn till(min: u32) -> Option<When> {
        Some(When { day: MON, min: Some(min) })
    }

    fn hours(items: &[Item]) -> Hours {
        Hours { blocks: blocks(items, MON), day: MON, now: None, top: None, new: None, gutter: 0.0, colours: mp_ui::colours::load() }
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
        let drag = |what, from: u32, to: u32| Drag { what, from: y(from), to: y(to), moved: from.abs_diff(to) >= STEP };
        // A click: the hour pressed, an hour long; at 11:50 PM, the day's last hour.
        assert_eq!(h.place(&drag(Grab::Empty, 560, 565)), (540, 600));
        assert_eq!(h.place(&drag(Grab::Empty, 1430, 1430)), (1380, DAY));
        // Over empty hours, either way: out to whole steps.
        assert_eq!(h.place(&drag(Grab::Empty, 550, 620)), (540, 630));
        assert_eq!(h.place(&drag(Grab::Empty, 620, 550)), (540, 630));
        // A block moved by the nearest step, kept inside the day; stretched, one step at least.
        assert_eq!(h.place(&drag(Grab::Move(0), 560, 597)), (570, 630));
        assert_eq!(h.place(&drag(Grab::Move(0), 560, 1440)), (1380, DAY));
        assert_eq!(h.place(&drag(Grab::Stretch(0), 600, 650)), (540, 645));
        assert_eq!(h.place(&drag(Grab::Stretch(0), 600, 0)), (540, 555));
        // Its top pulled: the start alone, one step short of its end at most.
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 510)), (510, 600));
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 700)), (585, 600));
        assert_eq!(h.place(&drag(Grab::Start(0), 540, 0)), (0, 600));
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
        h.new = Some((210, 270));
        let across = |h: &Hours, drag| h.laid(drag, b).iter().map(|(r, ..)| (r.x, r.width)).collect::<Vec<_>>();
        assert_eq!(across(&h, None), [(0.0, 99.0), (100.0, 99.0)]);
        // A press finds the old block in its own half only.
        assert!(h.under(Point::new(50.0, y(200)), b) == Grab::Move(0));
        assert!(h.under(Point::new(150.0, y(200)), b) == Grab::Empty);
        // 9-10 held over 11-12 (each alone at rest): beside it while held, as once let go.
        let h = hours(&[event(0, 540, till(600)), event(1, 660, till(720))]);
        let held = Drag { what: Grab::Move(0), from: y(570), to: y(690), moved: true };
        assert_eq!(h.place(&held), (660, 720));
        assert_eq!(across(&h, None), [(0.0, 199.0), (0.0, 199.0)]);
        assert_eq!(across(&h, Some(held)), [(0.0, 99.0), (100.0, 99.0)]);
        // A new one dragged out over 9-10: beside it too.
        let out = Drag { what: Grab::Empty, from: y(570), to: y(630), moved: true };
        assert_eq!(across(&h, Some(out)), [(0.0, 99.0), (0.0, 199.0), (100.0, 99.0)]);
    }

    #[test]
    fn a_drag_shown_is_a_drag_let_go() {
        // 9-10, its bottom pulled up 8 dots (under a step, over half): drawn and let go at 9:45.
        let h = hours(&[event(0, 540, till(600))]);
        let pulled = |by: f32| {
            let mut d = Drag { what: Grab::Stretch(0), from: y(600), to: y(600), moved: false };
            h.track(&mut d, y(600) - by);
            d
        };
        assert_eq!(h.place(&pulled(8.0)), (540, 585));
        assert!(matches!(h.let_go(&pulled(8.0)), Act::Stretch(0, MON, 585)));
        // 3 dots: nothing would move, a click.
        assert!(matches!(h.let_go(&pulled(3.0)), Act::Open(0, MON)));
    }

    #[test]
    fn times_cross_midnight() {
        assert_eq!(when(MON, DAY as i64), When { day: (2026, 10, 24), min: Some(0) });
        assert_eq!(later(When { day: MON, min: Some(23 * 60 + 30) }, 60).text(), "20261124T003000");
        assert_eq!(later(When { day: (2026, 11, 1), min: Some(30) }, -60).text(), "20261130T233000");
    }
}
