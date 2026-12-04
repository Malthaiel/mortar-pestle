//! Caelestia's playback bar (caelestia-dots/shell `modules/dashboard/media/Details.qml`'s
//! position row + `components/controls/StyledSlider.qml` with `wavy`, and the
//! `WavyLine` it draws with, at 0e6da61; his ask 2026-11-21 "copy over the caelestia
//! playback bar"): the time heard, the bar, the song's length, `SPACE_100` apart, the times
//! each as wide as the longer one's digits made 0s. The bar at its 12: what was played
//! a wavy line (`LINE` wide, `AMP` high, `WAVES` waves across, moving one wave each
//! `WAVE` while a song plays), a gap-1, the handle (4 wide, 3x the bar's height, 3.5x
//! held, on `SPATIAL_FAST`), a gap-1, the rest a flat track (round at its far end), a
//! dot at the end; `accent` and `wash` (Caelestia's `primary` / `secondaryContainer`),
//! faded `ink` when it can't seek. A press and drag moves the handle from where it was;
//! the seek goes on release (or to the spot clicked). As the cookie's bars, the wave slows
//! to a stop when the music stops (his pick 2026-11-21).

use std::sync::Arc;
use std::time::Duration;

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self as words, Renderer as _, Shaping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::widget::{container, row, text};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use mp_ui::colours::Colours;
use mp_ui::motion::{self, Tween};
use mp_ui::style::{SPACE_100, LINE_TIGHT, SMALL};
use tiny_skia::{FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::music::now::{self, Command, Now};

/// The bar's height (`implicitHeight` 12).
const BAR: f32 = 12.0;
/// Gaps either side of the handle (`spacing.extraSmall`).
const GAP: f32 = 4.0;
const HANDLE: f32 = 4.0;
/// The handle's height: the bar's 3x, held 3.5x (`lerp(3, 1.2)` / `lerp(3.5, 1.5)` at 12).
const TALL: f32 = BAR * 3.0;
const HELD: f32 = BAR * 3.5;
/// `lineWidth: root.height * 0.7`, kept whole as Caelestia's `int`.
const LINE: f32 = 8.0;
/// `amplitudeMultiplier` 0.5.
const AMP: f32 = LINE * 0.5;
/// `waveFrequency` 5 over the bar's length.
const WAVES: f32 = 5.0;
/// `waveDuration` 2000 ms a wave.
const WAVE: f32 = 2.0;
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// The row: the times and the bar between.
pub fn playback<'a, Message: 'a>(now: &'a Now, c: Colours) -> Element<'a, Message> {
    let can = now.loaded() && now.length > 0.0;
    let at = Instant::now();
    let (heard, length) = if can { (clock(now.position(at)), clock(now.length)) } else { (clock(0.0), clock(0.0)) };
    let zeros = |s: &str| s.chars().map(|ch| if ch.is_ascii_digit() { '0' } else { ch }).collect::<String>();
    let wide = mp_ui::words::shaped(&zeros(if heard.len() > length.len() { &heard } else { &length }), SMALL, Shaping::Basic).ceil();
    let time = |s: String| container(text(s).size(SMALL).line_height(LINE_TIGHT).color(c.on_surface_variant)).width(wide).center_x(wide);
    row![Element::new(Heard { now, wide, colour: c.on_surface_variant }), Element::new(Wavy { now, colours: c }), time(length)].spacing(SPACE_100).align_y(iced::Alignment::Center).into()
}

/// The time heard, drawn from the song's live spot at each draw and redrawn at the
/// clock's next second while it plays (the seek bar's way, `seek.rs`). Written into the
/// box's layout as the length is, it stood still till the box rebuilt for something else
/// (his find 2026-11-24: 0:02 for ~20 s after Play; the player sends nothing while a
/// song just plays on).
struct Heard<'a> {
    now: &'a Now,
    wide: f32,
    colour: Color,
}

impl<Message> Widget<Message, Theme, Renderer> for Heard<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.wide), Length::Fixed(SMALL * LINE_TIGHT))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(self.wide), Length::Fixed(SMALL * LINE_TIGHT), Size::ZERO))
    }

    fn update(&mut self, _: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        if let Event::Window(window::Event::RedrawRequested(at)) = event
            && self.now.playing
        {
            let pos = self.now.position(*at);
            shell.request_redraw_at(*at + Duration::from_secs_f64((pos.floor() + 1.0 - pos).max(0.01)));
        }
    }

    fn draw(&self, _: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let b = layout.bounds();
        let can = self.now.loaded() && self.now.length > 0.0;
        let heard = clock(if can { self.now.position(Instant::now()) } else { 0.0 });
        let line = words::Text { align_x: words::Alignment::Center, ..mp_ui::words::text("", SMALL, b.width, false) };
        renderer.fill_text(line.with_content(heard), b.center(), self.colour, b);
    }
}

struct Wavy<'a> {
    now: &'a Now,
    colours: Colours,
}

struct State {
    /// A press: where across, and the spot the handle was at.
    press: Option<(f32, f32)>,
    drag: f32,
    /// Sent to the player and not heard back yet: shown until it is, or a second goes.
    sent: Option<(f32, Instant)>,
    fill: Tween,
    handle: Tween,
    speed: Tween,
    /// How far along a wave (0 to 1).
    phase: f32,
    last: Option<Instant>,
    picture: Option<Arc<[u32]>>,
    drawn: Option<(u32, u32, [u8; 4], [u8; 4], bool, u32)>,
}

impl Wavy<'_> {
    fn can(&self) -> bool {
        self.now.loaded() && self.now.length > 0.0
    }

    fn spot(&self, at: Instant) -> f32 {
        if self.can() { (self.now.position(at) / self.now.length).clamp(0.0, 1.0) as f32 } else { 0.0 }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Wavy<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let at = Instant::now();
        tree::State::new(State {
            press: None,
            drag: 0.0,
            sent: None,
            fill: Tween::new(self.spot(at), motion::SPATIAL),
            handle: Tween::new(TALL, motion::SPATIAL_FAST),
            speed: Tween::new(self.now.playing as u8 as f32, motion::SPATIAL),
            phase: 0.0,
            last: None,
            picture: None,
            drawn: None,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(TALL))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fixed(TALL), Size::ZERO))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let across = |p: Point| ((p.x - b.x) / b.width.max(1.0)).clamp(0.0, 1.0);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if self.can() => {
                if let Some(p) = cursor.position_over(b) {
                    s.press = Some((p.x, s.fill.value(Instant::now())));
                    s.drag = s.press.map_or(0.0, |(_, at)| at);
                    s.handle.go(HELD, Instant::now());
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some((x, at)) = s.press {
                    s.drag = (at + (position.x - x) / b.width.max(1.0)).clamp(0.0, 1.0);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some((x, _)) = s.press.take() {
                    let to = match cursor.position() {
                        Some(p) if p.x == x => across(p),
                        _ => s.drag,
                    };
                    now::send(Command::Seek(to as f64 * self.now.length));
                    s.sent = Some((to, Instant::now()));
                    s.handle.go(TALL, Instant::now());
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(at)) => {
                let at = *at;
                let heard = self.spot(at);
                if s.sent.is_some_and(|(to, when)| (heard - to).abs() < 0.01 || at.saturating_duration_since(when) > Duration::from_secs(1)) {
                    s.sent = None;
                }
                let to = if s.press.is_some() { s.drag } else { s.sent.map_or(heard, |(to, _)| to) };
                // A jump (a seek, a new song) glides; the steady going on is followed.
                if (to - s.fill.value(at)).abs() > 0.01 {
                    s.fill.go(to, at)
                } else {
                    s.fill.follow(to)
                }
                s.speed.go(if self.now.playing { 1.0 } else { 0.0 }, at);
                let dt = s.last.map_or(0.0, |l| at.saturating_duration_since(l).as_secs_f32().min(0.1));
                s.last = Some(at);
                let speed = s.speed.value(at).clamp(0.0, 1.0);
                s.phase = (s.phase + speed * dt / WAVE).fract();
                let c = &self.colours;
                let key = ((s.fill.value(at) * 10_000.0) as u32, b.width as u32, c.primary.into_rgba8(), c.secondary_container.into_rgba8(), self.can(), (s.handle.value(at) * 10.0) as u32);
                if speed > 0.0 || s.drawn != Some(key) {
                    s.drawn = Some(key);
                    s.picture = Some(paint(b.width, s.fill.value(at), s.handle.value(at), s.phase, c, self.can()));
                }
                if speed > 0.0 || self.now.playing || s.fill.moving(at) || s.handle.moving(at) || s.speed.moving(at) {
                    shell.request_redraw_at(at + FRAME);
                }
            }
            _ => {}
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let Some(picture) = &tree.state.downcast_ref::<State>().picture else { return };
        let b = layout.bounds();
        let at = Rectangle::new(Point::new(b.x.round(), (b.center_y() - HELD / 2.0).round()), Size::new(b.width.round(), HELD));
        // Its own layer: a dot picture draws under its layer's boxes (the card's ground).
        renderer.with_layer(at, |r| r.draw_pixels(at, b.width.round().max(1.0) as u32, picture.clone()));
    }

    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if self.can() && cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

/// A box `w` x `h` at `x`, `y`, its left corners `left` round and its right `right`.
fn rounded(x: f32, y: f32, w: f32, h: f32, left: f32, right: f32) -> Option<Path> {
    let (l, r) = (left.min(h / 2.0).min(w / 2.0), right.min(h / 2.0).min(w / 2.0));
    // A quarter circle's handles (4/3 tan 22.5 degrees).
    let k = 0.552_284_8;
    let mut p = PathBuilder::new();
    p.move_to(x + l, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - r + r * k, y, x + w, y + r - r * k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - r + r * k, x + w - r + r * k, y + h, x + w - r, y + h);
    p.line_to(x + l, y + h);
    p.cubic_to(x + l - l * k, y + h, x, y + h - l + l * k, x, y + h - l);
    p.line_to(x, y + l);
    p.cubic_to(x, y + l - l * k, x + l - l * k, y, x + l, y);
    p.close();
    p.finish()
}

/// `c` as tiny-skia takes a colour (the cookie's too).
pub(crate) fn skia(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba(c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0), c.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK)
}

/// The bar `w` across, `HELD` tall (room for the held handle), as the window's
/// premultiplied `0xAARRGGBB`.
fn paint(w: f32, fill: f32, handle: f32, phase: f32, c: &Colours, can: bool) -> Arc<[u32]> {
    let (wide, tall) = (w.round().max(1.0) as u32, HELD as u32);
    let Some(mut px) = Pixmap::new(wide, tall) else { return Arc::from(Vec::new()) };
    let faded = |a: f32| Color { a, ..c.on_surface };
    let (fg, bg) = if can { (c.primary, c.secondary_container) } else { (faded(0.38), faded(0.1)) };
    let paint = |colour: Color, alpha: f32| {
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color(skia(colour.scale_alpha(alpha)));
        p
    };
    let mid = HELD / 2.0;
    let length = (w - HANDLE - GAP).max(1.0);
    let filled = length * fill.clamp(0.0, 1.0);
    // The wave, a point each whole pixel from its round end to the other.
    let mut wave = PathBuilder::new();
    let mut x = LINE / 2.0;
    while x <= filled - LINE / 2.0 {
        let y = mid + AMP * (WAVES * std::f32::consts::TAU * x / length + phase * std::f32::consts::TAU).sin();
        if wave.is_empty() {
            wave.move_to(x, y)
        } else {
            wave.line_to(x, y)
        }
        x += 1.0;
    }
    if let Some(wave) = wave.finish() {
        px.stroke_path(&wave, &paint(fg, 1.0), &Stroke { width: LINE, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
    }
    let x = filled + GAP;
    if let Some(h) = rounded(x, mid - handle / 2.0, HANDLE, handle, HANDLE, HANDLE) {
        px.fill_path(&h, &paint(fg, 1.0), FillRule::Winding, Transform::identity(), None);
    }
    // The rest: fading out with its last 12 pixels (Caelestia's `opacity`), round at
    // its far end, 2 at the handle (`extraSmall / 2`).
    let x = x + HANDLE + GAP;
    let rest = w - x;
    let shown = (rest.min(BAR) / BAR).max(0.0);
    if shown > 0.0 {
        let h = BAR * shown;
        if let Some(r) = rounded(x, mid - h / 2.0, rest, h, 2.0, BAR) {
            px.fill_path(&r, &paint(bg, shown), FillRule::Winding, Transform::identity(), None);
        }
        let d = 4.0 * shown;
        if let Some(dot) = rounded(w - d - d, mid - d / 2.0, d, d, d, d) {
            px.fill_path(&dot, &paint(fg, shown), FillRule::Winding, Transform::identity(), None);
        }
    }
    px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
}

/// `m:ss`, or `h:mm:ss` past an hour.
pub(crate) fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
