//! The left panel's timer clock (Calendar Timer plan, step 2; his pictures 2 and 3, picks
//! 5-11 and 18, the numbers its test page measured off picture 2, his "Build it"
//! 2026-12-08): Material's 12-bump cookie (`shapes::MELT`) in `primary` (his ask
//! 2026-12-08: "make the clock itself accent color"; `primary_container` before), twelve
//! dots round its edge and the time in big stacked digits behind two hands, beside the
//! compact month in its box. A click starts the last kind or pauses it; a right-click
//! opens the clock's menu (`mod.rs`). It draws itself, as the month does (`menu::Body`).
//!
//! - Digits: the time left, minutes over seconds ("24" over "13"); past an hour, hours
//!   over minutes; counting up, the time gone. The words font's Regular (the picture's
//!   is Google Sans), `DIGITS` of the bumps' reach tall, every digit centred in a slot as wide as
//!   the widest, `on_primary` at `SOFT`, paused or not (his ask 2026-12-08 dropped pick
//!   18's fade while paused: only the hands stopping show it).
//! - Dots: `DOT` across (his asks 2026-12-08: "a bit larger", then "even larger"; 4,
//!   picture 2's, before) on a circle `DOTS` of the reach, one for each 5 minutes, lit
//!   `on_primary` for the time left (at most 12), the rest at `SOFT`; counting up, the 5
//!   minutes gone round the dial.
//! - Hands: Google's Material You clock's two (Android 12's, his picture 2026-12-08,
//!   measured: `THICK` wide, round ends, the long one over the short), both `on_primary`
//!   (pick 20). The short one the minutes left on a 60-minute dial, full past an hour
//!   (counting up, round it); the long one the seconds (his pick: no seconds dot, so
//!   nothing rides over the edge dots); both walk back to the top. They sweep, not tick
//!   (his ask 2026-12-08: "constantly move"): drawn at the time to the millisecond, a
//!   picture each time the long hand's tip has gone `STEP` (`wake`), not every screen
//!   frame. A jump (a new timer, a stop) glides the short way round on `motion::SPATIAL`.
//! - A Pomodoro break melts the bumps round (pick 9, on `motion::SPATIAL`), back for focus.
//! - No colour change pointed at or held (his ask 2026-12-08); held, the whole clock
//!   shrinks to `HELD` about its middle and grows back on let go, on `motion::EFFECTS`
//!   as the shared picture button (`press::picture`).
//!
//! `SOFT` is the drawn page's (the picture's own tone step was near invisible in dark
//! mode); every mark on the face is the accent's own ink, `on_primary`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, mouse};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{Frame, Path, Stroke, stroke::LineCap};
use iced::{Event, Pixels, Point, Rectangle, Renderer, Size, Transformation, Vector};

use super::timer::{self, Kind, Run};
use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::shapes::MELT;

/// Picked off the clock: a click, a right-click.
pub const CLICK: usize = 0;
pub const MENU: usize = 1;

/// Of the bumps' reach (picture 2, measured): the dots' circle, the digits' height, the
/// gap between the two rows.
const DOTS: f32 = 0.863;
const DIGITS: f32 = 0.47;
const ROWS_APART: f32 = 0.077;
/// Of the bumps' reach (Android 12's clock, measured): both hands' width, the short and
/// the long hand's reach from the middle to the end of their round tips.
const THICK: f32 = 0.163;
const SHORT: f32 = 0.49;
const LONG: f32 = 0.682;
/// A dot across.
const DOT: f32 = 8.0;
/// How far the long hand's tip goes between two pictures, dots: a quarter dot reads as a
/// smooth sweep at a few dozen pictures a second, where every screen frame would be 240.
const STEP: f32 = 0.25;
/// A hand moved more than this, in turns (a second of the long hand), jumped: it glides.
const JUMP: f32 = 1.0 / 60.0;
/// The digits' and the unlit dots' ink.
const SOFT: f32 = 0.35;
/// Its size while held, his pick 2026-12-08 between two tries: the picture button's 0.8
/// (`press::picture`) "gets too small" on a clock this big, 0.95 was "too little".
const HELD: f32 = 0.9;
/// What a dot stands for, ms.
const FIVE: i64 = 5 * 60_000;

/// The cookie's bumps' reach from its square's middle, of the square.
static REACH: LazyLock<f32> = LazyLock::new(|| MELT.at(0.0).map(|(x, y)| (x - 0.5).hypot(y - 0.5)).fold(0.0, f32::max));

/// The words font's Regular digits, of their font size: ink height, the blank over the ink on a
/// 1.5 line, the widest digit's width. Read once drawn (the fonts load with the surface).
fn digits() -> [f32; 3] {
    static KEPT: OnceLock<[f32; 3]> = OnceLock::new();
    *KEPT.get_or_init(|| {
        let [_, top, _, bottom] = mp_ui::words::blank("0", 100.0, 150.0, mp_ui::REGULAR);
        let slot = (0..10).map(|d| mp_ui::words::width_in(&d.to_string(), 100.0, mp_ui::REGULAR)).fold(0.0, f32::max);
        [(150.0 - top - bottom) / 100.0, top / 100.0, slot / 100.0]
    })
}

/// `turn` (0..1) moved by whole turns to lie nearest `from`: where a hand at `from` glides
/// to point at `turn` the short way round.
fn short_way(from: f32, turn: f32) -> f32 {
    turn + (from - turn).round()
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
    /// Its size: `HELD` while held, else 1.
    squeeze: Tween,
    /// The hands' turns, minutes then seconds, not wrapped to 0..1 while gliding (a turn
    /// on is the same place), so a step past the top glides the short way.
    hands: [Tween; 2],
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

    /// Where the hands point, in turns from the top, to the millisecond: minutes on a
    /// 60-minute dial (full past an hour; counting up, round it), seconds.
    fn turns(&self) -> [f32; 2] {
        const HOUR: i64 = 3_600_000;
        let (ms, up) = self.ms();
        let minutes = if up { ms % HOUR } else { ms.min(HOUR) };
        [minutes as f32 / HOUR as f32, (ms % 60_000) as f32 / 60_000.0]
    }

    /// The time left (counting up, gone), ms, and whether it counts up.
    fn ms(&self) -> (i64, bool) {
        match &self.run {
            Some(r) => (r.left(timer::now()).max(0), r.kind == Kind::Up),
            None => (timer::length(self.last), self.last == Kind::Up),
        }
    }

    /// The time shown, whole seconds, and whether it counts up.
    fn shown(&self) -> (i64, bool) {
        let (ms, up) = self.ms();
        (if up { ms / 1000 } else { (ms + 999) / 1000 }, up)
    }
}

impl Body for Face {
    type State = State;

    fn state(&self) -> State {
        State { round: Tween::new(self.resting(), motion::SPATIAL), squeeze: Tween::new(1.0, motion::EFFECTS), hands: self.turns().map(|t| Tween::new(t, motion::SPATIAL)), over: false, held: false }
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
        let reply = match event {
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
        };
        s.squeeze.go(if s.held { HELD } else { 1.0 }, now);
        for (hand, turn) in s.hands.iter_mut().zip(self.turns()) {
            let aim = short_way(hand.value(now), turn);
            if hand.moving(now) {
                hand.follow(aim);
            } else if (aim - hand.value(now)).abs() > JUMP {
                hand.go(aim, now);
            } else {
                hand.set(turn);
            }
        }
        reply
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let colours = &self.colours;
        let (side, mid) = (self.side, self.side / 2.0);
        let reach = *REACH * side;
        let t = s.round.value(now).clamp(0.0, 1.1);
        let (secs, up) = self.shown();
        // Squeezed about its middle while held, its square's sides on whole dots: at a part
        // dot the painter left a dark line along the top and left sides (his find
        // 2026-12-08, filmed: it rode the squeezed side, columns 37-39).
        let (cx, cy, half) = (c.center_x(), c.center_y(), side / 2.0);
        let scale = 1.0 - ((1.0 - s.squeeze.value(now)) * half).round() / half;
        let squeeze = Transformation::translate(cx, cy) * Transformation::scale(scale) * Transformation::translate(-cx, -cy);
        renderer.with_transformation(squeeze, |renderer| {
            // The face and the dots.
            let mut f = Frame::new(renderer, Size::new(side, side));
            let shape = Path::new(|b| {
                for (k, p) in self.outline(t).enumerate() {
                    if k == 0 { b.move_to(p) } else { b.line_to(p) }
                }
                b.close();
            });
            f.fill(&shape, colours.primary.scale_alpha(alpha));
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
            let colour = colours.on_primary.scale_alpha(SOFT * alpha);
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
                            font: mp_ui::REGULAR,
                            align_x: text::Alignment::Center,
                            align_y: Vertical::Top,
                            shaping: text::Shaping::Basic,
                            wrapping: text::Wrapping::None,
                        };
                        r.fill_text(line, Point::new(c.x + x, c.y + ink_top - blank * size), colour, c);
                    }
                }
            });

            // The hands over the digits, the long one over the short.
            let mut h = Frame::new(renderer, Size::new(side, side));
            let wide = THICK * reach;
            for (hand, long) in [(&s.hands[0], SHORT * reach), (&s.hands[1], LONG * reach)] {
                let (a, colour) = (-FRAC_PI_2 + hand.value(now) * TAU, colours.on_primary);
                let end = Point::new(mid + (long - wide / 2.0) * a.cos(), mid + (long - wide / 2.0) * a.sin());
                h.stroke(&Path::line(Point::new(mid, mid), end), Stroke::default().with_width(wide).with_color(colour.scale_alpha(alpha)).with_line_cap(LineCap::Round));
            }
            renderer.with_layer(c, |r| r.with_translation(Vector::new(c.x, c.y), |r| r.draw_geometry(h.into_geometry())));
        });
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.round.moving(now) || s.squeeze.moving(now) || s.hands.iter().any(|h| h.moving(now))
    }

    fn clickable(&self, s: &State) -> bool {
        s.over
    }

    /// Running: the next picture when the long hand's tip has gone `STEP`, or sooner when
    /// the shown second changes.
    fn wake(&self, _: &State, _: Instant) -> Option<Instant> {
        let r = self.run.as_ref().filter(|r| !r.paused())?;
        let ms = r.left(timer::now());
        let digit = if r.kind == Kind::Up { 1000 - ms.rem_euclid(1000) } else { ms.rem_euclid(1000).max(1) };
        let sweep = 60_000.0 * STEP / (TAU * LONG * *REACH * self.side);
        Some(Instant::now() + Duration::from_secs_f32(((digit as f32).min(sweep) + 5.0) / 1000.0))
    }
}

#[cfg(test)]
mod tests {
    use super::short_way;

    #[test]
    fn hands_glide_the_short_way_past_the_top() {
        // Counting down from 1:00 to 0:59: back past the top, not a whole turn forward.
        assert!((short_way(0.0, 59.0 / 60.0) + 1.0 / 60.0).abs() < 1e-6);
        // Counting up from 0:59 to 1:00: on past the top.
        assert!((short_way(59.0 / 60.0, 0.0) - 1.0).abs() < 1e-6);
        // An ordinary step stays put.
        assert!((short_way(0.5, 0.49) - 0.49).abs() < 1e-6);
    }
}
