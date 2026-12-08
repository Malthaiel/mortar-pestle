//! The left panel's timer clock (Calendar Timer plan, step 2; his pictures 2 and 3, picks
//! 5-11 and 18, the numbers its test page measured off picture 2, his "Build it"
//! 2026-12-08): Material's 12-bump cookie (`shapes::MELT`) in `primary` (his ask
//! 2026-12-08: "make the clock itself accent color"; `primary_container` before), twelve
//! dots round its edge and the time in big stacked digits behind two hands, beside the
//! compact month in its box. A click starts the last kind or pauses it; a right-click
//! opens the clock's menu (`mod.rs`). It draws itself, as the month does (`menu::Body`).
//!
//! - Digits: the time left, minutes over seconds ("24" over "13"); past an hour, hours
//!   over minutes; counting up, the time gone. Rubik Medium (the picture's is Google
//!   Sans), `DIGITS` of the bumps' reach tall, every digit centred in a slot as wide as
//!   the widest, `on_primary` at `SOFT`, `FAINT` while paused (pick 18).
//! - Dots: `DOT` across on a circle `DOTS` of the reach, one for each 5 minutes, lit
//!   `on_primary` for the time left (at most 12), the rest at `SOFT`; counting up, the 5
//!   minutes gone round the dial.
//! - Hands, both `on_primary`: the thick one the minutes left on a 60-minute dial, full
//!   past an hour; the thin one the seconds; both walk back to the top.
//!   No hour hand. They move a second at a time: a picture each second while it runs and
//!   the panel shows (`wake`).
//! - A Pomodoro break melts the bumps round (pick 9, on `motion::SPATIAL`), back for focus.
//! - Pointed at: Material's state layer of `on_primary`, on the drawn shape.
//!
//! `SOFT` and `FAINT` are the drawn page's (the picture's own tone step was near invisible
//! in dark mode); every mark on the face is the accent's own ink, `on_primary`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, mouse};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{Frame, Path, Stroke, stroke::LineCap};
use iced::{Event, Pixels, Point, Rectangle, Renderer, Size, Vector};

use super::timer::{self, Kind, Run};
use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::shapes::MELT;
use crate::style::{HOVER, PRESS};

/// Picked off the clock: a click, a right-click.
pub const CLICK: usize = 0;
pub const MENU: usize = 1;

/// Of the bumps' reach (picture 2, measured): the dots' circle, the digits' height, the
/// gap between the two rows, the thick hand's width and length, the thin hand's length.
const DOTS: f32 = 0.863;
const DIGITS: f32 = 0.47;
const ROWS_APART: f32 = 0.077;
const THICK: f32 = 0.158;
const THICK_LONG: f32 = 0.60;
/// Short of the picture's 0.905, which crosses Material's deeper dips.
const THIN_LONG: f32 = 0.86;
/// A dot across; the thin hand's width.
const DOT: f32 = 4.0;
const THIN: f32 = 2.0;
/// The digits' and the unlit dots' ink, and the digits' while paused.
const SOFT: f32 = 0.35;
const FAINT: f32 = 0.12;
/// What a dot stands for, ms.
const FIVE: i64 = 5 * 60_000;

/// The cookie's bumps' reach from its square's middle, of the square.
static REACH: LazyLock<f32> = LazyLock::new(|| MELT.at(0.0).map(|(x, y)| (x - 0.5).hypot(y - 0.5)).fold(0.0, f32::max));

/// Rubik Medium's digits, of their font size: ink height, the blank over the ink on a
/// 1.5 line, the widest digit's width. Read once drawn (the fonts load with the surface).
fn digits() -> [f32; 3] {
    static KEPT: OnceLock<[f32; 3]> = OnceLock::new();
    *KEPT.get_or_init(|| {
        let [_, top, _, bottom] = mp_ui::words::blank("0", 100.0, 150.0, mp_ui::MEDIUM);
        let slot = (0..10).map(|d| mp_ui::words::width_in(&d.to_string(), 100.0, mp_ui::MEDIUM)).fold(0.0, f32::max);
        [(150.0 - top - bottom) / 100.0, top / 100.0, slot / 100.0]
    })
}

pub struct Face {
    pub run: Option<Run>,
    /// What a click on the idle clock starts (shown full while idle).
    pub last: Kind,
    /// Across: the month's height beside it.
    pub side: f32,
    pub colours: Colours,
}

pub struct State {
    /// 0 the cookie, 1 the circle.
    round: Tween,
    over: bool,
    held: bool,
}

impl Face {
    fn resting(&self) -> f32 {
        self.run.as_ref().is_some_and(Run::resting) as u8 as f32
    }

    /// The outline `t` of the way to round, on the face.
    fn outline(&self, t: f32) -> impl Iterator<Item = Point> + '_ {
        MELT.at(t).map(|(x, y)| Point::new(x * self.side, y * self.side))
    }

    /// Whether `p` is on the drawn shape (an even-odd count across its outline).
    fn on(&self, t: f32, p: Point) -> bool {
        let pts: Vec<Point> = self.outline(t).collect();
        let mut inside = false;
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }

    /// The time shown, whole seconds, and whether it counts up.
    fn shown(&self) -> (i64, bool) {
        match &self.run {
            Some(r) if r.kind == Kind::Up => (r.left(timer::now()).max(0) / 1000, true),
            Some(r) => ((r.left(timer::now()).max(0) + 999) / 1000, false),
            None => (timer::length(self.last) / 1000, self.last == Kind::Up),
        }
    }
}

impl Body for Face {
    type State = State;

    fn state(&self) -> State {
        State { round: Tween::new(self.resting(), motion::SPATIAL), over: false, held: false }
    }

    fn size(&self, _: &mut State) -> Size {
        Size::new(self.side, self.side)
    }

    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        s.round.go(self.resting(), now);
        let t = s.round.value(now).clamp(0.0, 1.1);
        let over = at.is_some_and(|p| self.on(t, p));
        let moved = over != s.over;
        s.over = over;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.held = true;
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                if over { Reply::Pick(CLICK) } else { Reply::Used }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => Reply::Pick(MENU),
            _ if moved => Reply::Redraw,
            _ => Reply::None,
        }
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let colours = &self.colours;
        let (side, mid) = (self.side, self.side / 2.0);
        let reach = *REACH * side;
        let t = s.round.value(now).clamp(0.0, 1.1);
        let (secs, up) = self.shown();
        let paused = self.run.as_ref().is_some_and(Run::paused);

        // The face, its state layer worked out as one colour, and the dots.
        let mut f = Frame::new(renderer, Size::new(side, side));
        let shape = Path::new(|b| {
            for (k, p) in self.outline(t).enumerate() {
                if k == 0 { b.move_to(p) } else { b.line_to(p) }
            }
            b.close();
        });
        let layer = if s.held && s.over {
            PRESS
        } else if s.over {
            HOVER
        } else {
            0.0
        };
        f.fill(&shape, mp_ui::paint::mix(colours.primary, colours.on_primary, layer).scale_alpha(alpha));
        let ms = secs * 1000;
        let lit = if up { ms / FIVE % 12 } else { ((ms + FIVE - 1) / FIVE).min(12) };
        for k in 1..=12 {
            let a = -FRAC_PI_2 + k as f32 * PI / 6.0;
            let at = Point::new(mid + DOTS * reach * a.cos(), mid + DOTS * reach * a.sin());
            f.fill(&Path::circle(at, DOT / 2.0), colours.on_primary.scale_alpha(if k <= lit { 1.0 } else { SOFT } * alpha));
        }
        renderer.with_translation(Vector::new(c.x, c.y), |r| r.draw_geometry(f.into_geometry()));

        // The digits, a layer over the face (a layer paints its words after its shapes).
        let (top, bottom) = if secs >= 3600 { (secs / 3600, secs / 60 % 60) } else { (secs / 60, secs % 60) };
        let [ink, blank, slot] = digits();
        let size = DIGITS * reach / ink;
        let (tall, gap) = (DIGITS * reach, ROWS_APART * reach);
        let colour = colours.on_primary.scale_alpha(if paused { FAINT } else { SOFT } * alpha);
        renderer.with_layer(c, |r| {
            for (n, ink_top) in [(top, mid - gap / 2.0 - tall), (bottom, mid + gap / 2.0)] {
                let word = format!("{n:02}");
                let count = word.chars().count() as f32;
                for (i, d) in word.chars().enumerate() {
                    let x = mid + (i as f32 - (count - 1.0) / 2.0) * slot * size;
                    let line = text::Text {
                        content: d.to_string(),
                        bounds: Size::new(slot * size, 1.5 * size),
                        size: Pixels(size),
                        line_height: text::LineHeight::Absolute(Pixels(1.5 * size)),
                        font: mp_ui::MEDIUM,
                        align_x: text::Alignment::Center,
                        align_y: Vertical::Top,
                        shaping: text::Shaping::Basic,
                        wrapping: text::Wrapping::None,
                    };
                    r.fill_text(line, Point::new(c.x + x, c.y + ink_top - blank * size), colour, c);
                }
            }
        });

        // The hands over the digits: minutes on a 60-minute dial (full past an hour; counting
        // up, round it), seconds.
        let minutes = if up { (secs / 60 % 60) as f32 / 60.0 } else { secs.min(3600) as f32 / 3600.0 };
        let mut h = Frame::new(renderer, Size::new(side, side));
        for (turn, wide, long, colour) in [(minutes, THICK * reach, THICK_LONG * reach, colours.on_primary), ((secs % 60) as f32 / 60.0, THIN, THIN_LONG * reach, colours.on_primary)] {
            let a = -FRAC_PI_2 + turn * TAU;
            let end = Point::new(mid + (long - wide / 2.0) * a.cos(), mid + (long - wide / 2.0) * a.sin());
            h.stroke(&Path::line(Point::new(mid, mid), end), Stroke::default().with_width(wide).with_color(colour.scale_alpha(alpha)).with_line_cap(LineCap::Round));
        }
        renderer.with_layer(c, |r| r.with_translation(Vector::new(c.x, c.y), |r| r.draw_geometry(h.into_geometry())));
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.round.moving(now)
    }

    fn clickable(&self, s: &State) -> bool {
        s.over
    }

    /// Running: the next picture when the shown second changes.
    fn wake(&self, _: &State, _: Instant) -> Option<Instant> {
        let r = self.run.as_ref().filter(|r| !r.paused())?;
        let ms = r.left(timer::now());
        let wait = if r.kind == Kind::Up { 1000 - ms.rem_euclid(1000) } else { ms.rem_euclid(1000).max(1) };
        Some(Instant::now() + Duration::from_millis(wait as u64 + 5))
    }
}
