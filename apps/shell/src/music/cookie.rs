//! Caelestia's media cover (caelestia-dots/shell `modules/dashboard/media/
//! CoverVisualiser.qml` + `components/widgets/CoverArt.qml` at 0e6da61; his ask
//! 2026-11-21): the playing song's picture cut to Material's 9-sided cookie
//! (`MaterialShape.Cookie9Sided`, m3shapes `cookie9Sided`: `star(9, 1, 0.8, rounding
//! 0.5)` turned -90 degrees and fitted to its square), `COVER` across, the cut turning
//! once each 23.5 s while a song plays (the picture stays upright); round it 60 bars
//! pointing out, moved by cava (`cava.rs`), each `SPACING` off the shape's edge, up to
//! `REACH` long, `STROKE` wide with round ends.
//!
//! His changes (2026-11-21): the bars are the volume, read as a clock: from the top round
//! clockwise the bars up to the volume `accent`, the rest `wash` (Caelestia's slider
//! pair, fill and track; his pick "Volume part strong"), the wheel over the box turning
//! it; and when the music stops the bars freeze where they are, the turning with them,
//! slowing to a stop on `motion::SPATIAL` and back up the same way (his picks). No glow
//! round the cut (his rule: covers stay plain).

use std::f32::consts::TAU;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use mp_ui::motion::{self, Tween};
use tiny_skia::{FillRule, FilterQuality, LineCap, Paint, PathBuilder, Pattern, Pixmap, Shader, SpreadMode, Stroke, Transform};

use crate::music::cava::{self, BARS, Cava};

/// Caelestia's `mediaSectionWidth`: the cover and its bars' room, square.
pub const SECTION: f32 = 300.0;
/// `mediaCoverArtSize`.
pub const COVER: u32 = 200;
/// `spacing.medium`: from the shape's edge to a bar's start.
const SPACING: f32 = 12.0;
/// `maxMagnitude`: the room each side less the spacing.
const REACH: f32 = (SECTION - COVER as f32) / 2.0 - SPACING;
/// A bar's width: its share of the circle less `spacing.small` / 4.
const STROKE: f32 = 360.0 / BARS as f32 - 8.0 / 4.0;
/// Seconds a turn (`CoverArt.qml`'s 23500 ms, 360 to 0: against the clock).
const TURN: f32 = 23.5;
/// The bars' and the turning's frames: cava's rate.
const FRAME: Duration = Duration::from_nanos((1e9 / cava::RATE) as u64);
/// The shape's edge from its middle, by angle (from the right, clockwise), unturned.
const TABLE: usize = 1440;

/// The cookie's outline in its unit square (m3shapes' `normalized`), and its edge's
/// distance from the square's middle at `TABLE` angles.
static SHAPE: LazyLock<(Vec<(f32, f32)>, Vec<f32>)> = LazyLock::new(|| {
    let outline = cookie9();
    let table = (0..TABLE)
        .map(|k| {
            let a = k as f32 * TAU / TABLE as f32;
            let (dx, dy) = (a.cos(), a.sin());
            // The ray from the middle meets the outline once: the shape is star-shaped.
            outline.iter().zip(outline.iter().cycle().skip(1)).filter_map(|(&p, &q)| hit((dx, dy), (p.0 - 0.5, p.1 - 0.5), (q.0 - 0.5, q.1 - 0.5))).fold(0.0f32, f32::max)
        })
        .collect();
    (outline, table)
});

/// m3shapes' `cookie9Sided` (`shapes::LOADING`'s second: 18 corners alternating out and
/// in, each cut round, a bump at the top), 25 points round each corner, in the unit square
/// as Caelestia fits it (`normalized`, by the curves' handles): 3.7% inside the square
/// (his pick 2026-11-26, Right Panel Split chat 5; fitted by its drawn edge, 7 dots
/// bigger on the cover, before).
fn cookie9() -> Vec<(f32, f32)> {
    crate::shapes::LOADING[1].points(24)
}

/// Where the ray from the middle along `d` meets the segment `p`-`q`, if it does.
fn hit(d: (f32, f32), p: (f32, f32), q: (f32, f32)) -> Option<f32> {
    let e = (q.0 - p.0, q.1 - p.1);
    let den = d.0 * e.1 - d.1 * e.0;
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (p.0 * e.1 - p.1 * e.0) / den;
    let u = (p.0 * d.1 - p.1 * d.0) / den;
    (t > 0.0 && (-1e-6..=1.0 + 1e-6).contains(&u)).then_some(t)
}

/// The edge's distance from the middle, in the unit square, at screen angle `a` with
/// the shape turned by `turn` (both radians, clockwise).
fn edge(a: f32, turn: f32) -> f32 {
    let table = &SHAPE.1;
    let k = ((a - turn).rem_euclid(TAU) / TAU * TABLE as f32).round() as usize % TABLE;
    table[k]
}

/// The cover and its bars. `cover`: the song's picture `COVER` square, premultiplied.
pub fn cookie<'a, Message: 'a>(cover: Option<Arc<Pixmap>>, playing: bool, volume: f64, accent: Color, wash: Color) -> Element<'a, Message> {
    Element::new(Cookie { cover, playing, volume: volume.clamp(0.0, 1.0) as f32, accent, wash })
}

struct Cookie {
    cover: Option<Arc<Pixmap>>,
    playing: bool,
    volume: f32,
    accent: Color,
    wash: Color,
}

struct State {
    reader: mp_tap::Reader,
    /// Made for the stream's rate when the first sound comes.
    cava: Option<Cava>,
    heard: Vec<f64>,
    bars: [f64; BARS],
    /// How fast the bars and the turning go: 1 playing, 0 stopped, eased between.
    speed: Tween,
    turn: f32,
    volume: Tween,
    last: Option<Instant>,
    picture: Option<Arc<[u32]>>,
    /// What the picture was drawn from: a change of any repaints it.
    drawn: Option<(usize, [u8; 4], [u8; 4], f32)>,
}

impl<Message> Widget<Message, Theme, Renderer> for Cookie {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            reader: mp_tap::Reader::default(),
            cava: None,
            heard: vec![0.0; 1024],
            bars: [0.0; BARS],
            speed: Tween::new(self.playing as u8 as f32, motion::SPATIAL),
            turn: 0.0,
            volume: Tween::new(self.volume, motion::EFFECTS),
            last: None,
            picture: None,
            drawn: None,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(SECTION), Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(SECTION), Length::Fill, Size::new(SECTION, SECTION)))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let (now, s) = (*now, tree.state.downcast_mut::<State>());
        s.speed.go(if self.playing { 1.0 } else { 0.0 }, now);
        s.volume.go(self.volume, now);
        let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32().min(0.1));
        s.last = Some(now);
        // SPATIAL's small overshoot is kept off a speed.
        let speed = s.speed.value(now).clamp(0.0, 1.0);
        if speed > 0.0 {
            s.turn -= speed * dt * TAU / TURN;
            s.hear(speed as f64);
        }
        let key = (self.cover.as_ref().map_or(0, |c| Arc::as_ptr(c) as usize), self.accent.into_rgba8(), self.wash.into_rgba8(), s.volume.value(now));
        if speed > 0.0 || s.drawn != Some(key) {
            s.drawn = Some(key);
            s.picture = Some(s.paint(self.cover.as_deref(), self.accent, self.wash, key.3));
        }
        if speed > 0.0 || s.speed.moving(now) || s.volume.moving(now) {
            shell.request_redraw_at(now + FRAME);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let Some(picture) = &tree.state.downcast_ref::<State>().picture else { return };
        let c = layout.bounds().center();
        let at = Rectangle::new(Point::new((c.x - SECTION / 2.0).round(), (c.y - SECTION / 2.0).round()), Size::new(SECTION, SECTION));
        // Its own layer: a dot picture draws under its layer's boxes, and the card's
        // ground is one of them.
        renderer.with_layer(at, |r| r.draw_pixels(at, SECTION as u32, picture.clone()));
    }
}

impl State {
    /// One frame of cava on the sound being heard, the bars moving `speed` of the way to
    /// it (all of it while playing; less and less as the music stops).
    fn hear(&mut self, speed: f64) {
        let heard = self.reader.heard(&mut self.heard);
        if let Some(h) = &heard
            && self.cava.as_ref().is_none_or(|c| c.rate != h.rate)
        {
            let cava = Cava::new(h.rate);
            // The longest transform's samples, read from the next frame on.
            self.heard = vec![0.0; cava.samples.len()];
            self.cava = Some(cava);
            return;
        }
        let Some(cava) = self.cava.as_mut() else { return };
        if heard.is_some() {
            cava.samples.copy_from_slice(&self.heard);
        } else {
            cava.samples.fill(0.0);
        }
        let mut next = cava.frame();
        cava::monstercat(&mut next);
        for (b, n) in self.bars.iter_mut().zip(next) {
            *b += speed * (n - *b);
        }
    }

    /// The cover in its turned cut and the bars round it, `SECTION` square, as the
    /// window's premultiplied `0xAARRGGBB`.
    fn paint(&self, cover: Option<&Pixmap>, accent: Color, wash: Color, volume: f32) -> Arc<[u32]> {
        let side = SECTION as u32;
        let Some(mut px) = Pixmap::new(side, side) else { return Arc::from(Vec::new()) };
        let mid = SECTION / 2.0;
        let stroke = Stroke { width: STROKE, line_cap: LineCap::Round, ..Stroke::default() };
        for i in 0..BARS {
            let a = i as f32 * TAU / BARS as f32;
            let (dx, dy) = (a.cos(), a.sin());
            let from = edge(a, self.turn) * COVER as f32 + SPACING + STROKE / 2.0;
            let to = from + (self.bars[i] as f32).clamp(1e-2, 1.0) * REACH;
            // The clock: bar `(i + 15) % BARS` from the top; the one the volume ends in
            // part lit.
            let lit = (volume * BARS as f32 - ((i + BARS / 4) % BARS) as f32).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * lit;
            let mut paint = Paint::default();
            paint.set_color(super::wavy::skia(Color { r: mix(wash.r, accent.r), g: mix(wash.g, accent.g), b: mix(wash.b, accent.b), a: mix(wash.a, accent.a) }));
            paint.anti_alias = true;
            let mut line = PathBuilder::new();
            line.move_to(mid + dx * from, mid + dy * from);
            line.line_to(mid + dx * to, mid + dy * to);
            if let Some(line) = line.finish() {
                px.stroke_path(&line, &paint, &stroke, Transform::identity(), None);
            }
        }
        // The cut, turned about the middle, the picture upright under it.
        let mut cut = PathBuilder::new();
        let (sin, cos) = self.turn.sin_cos();
        let half = COVER as f32 / 2.0;
        for (k, &(x, y)) in SHAPE.0.iter().enumerate() {
            let (x, y) = ((x - 0.5) * COVER as f32, (y - 0.5) * COVER as f32);
            let (x, y) = (mid + x * cos - y * sin, mid + x * sin + y * cos);
            if k == 0 { cut.move_to(x, y) } else { cut.line_to(x, y) }
        }
        cut.close();
        if let Some(cut) = cut.finish() {
            let mut paint = Paint { anti_alias: true, ..Paint::default() };
            match cover {
                Some(c) => paint.shader = Pattern::new(c.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::from_translate(mid - half, mid - half)),
                None => paint.shader = Shader::SolidColor(super::wavy::skia(wash)),
            }
            px.fill_path(&cut, &paint, FillRule::Winding, Transform::identity(), None);
        }
        px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
    }
}

/// The song's picture for the cookie: `COVER` square (as `object-fit: cover`),
/// premultiplied for tiny-skia.
pub fn cut(picture: &::image::DynamicImage) -> Option<Arc<Pixmap>> {
    let rgba = picture.resize_to_fill(COVER, COVER, ::image::imageops::FilterType::Triangle).into_rgba8();
    let mut px = Pixmap::new(COVER, COVER)?;
    for (o, p) in px.pixels_mut().iter_mut().zip(rgba.pixels()) {
        let [r, g, b, a] = p.0;
        *o = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    Some(Arc::new(px))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cookie_sits_in_its_square_as_caelestias_with_a_bump_on_top() {
        let (outline, table) = &*SHAPE;
        let (y0, x0, x1) = outline.iter().fold((f32::MAX, f32::MAX, f32::MIN), |(y, lo, hi), p| (y.min(p.1), lo.min(p.0), hi.max(p.0)));
        // Caelestia's fit: centred across, 3.7% inside the square (its handles reach the
        // square's sides, not its edge).
        assert!((x0 - (1.0 - x1)).abs() < 1e-3 && (x1 - x0 - 0.963).abs() < 2e-3, "{x0} {x1}");
        // A bump straight up, its tip the top of the outline.
        let up = table[TABLE * 3 / 4];
        assert!(up >= table[TABLE * 3 / 4 - 1] && up >= table[TABLE * 3 / 4 + 1], "up {up}");
        assert!((0.5 - up - y0).abs() < 1e-2, "top {y0} vs {up}");
        // 9 bumps, 40 degrees apart: the edge's highest within 10 degrees either side
        // (the outline's drawn as short straight steps, so a tip holds tiny ripples).
        let near = TABLE / 36;
        let peaks = (0..TABLE).filter(|&k| (1..=near).all(|d| table[k] > table[(k + d) % TABLE] && table[k] >= table[(k + TABLE - d) % TABLE])).count();
        assert_eq!(peaks, 9);
    }
}
