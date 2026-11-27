//! Caelestia's "finding lyrics" shape (caelestia-dots/shell `components/controls/
//! LoadingIndicator.qml` @0e6da61, `containsIcon`; his name for it 2026-11-26): Material's
//! shapes (`shapes::LOADING`), one turning into another on a spring. The recorder's and
//! the screenshots' buttons (Right Panel Split step 2, his redesign 2026-11-26); his
//! picks: the shapes only, no round backing; "caelesita's numbers, plain way - but make
//! sure the animations look identical".
//!
//! Each grows out of a corner of its box (`card::section`): its middle `OUT` in from both
//! edges, the box hiding the rest (his asks 2026-11-26: "growing" out of that corner, a
//! quarter showing, "a bit further out of the corners"). On it a circle of options (his
//! ask the same day: "imagine all the shapes as circles. the user only sees 1/4th of that
//! circle ... the user can scroll up or down to cycle between these"): the picked one's
//! picture at the middle of the quarter, the ones before and after it smaller, beside it
//! on the same circle, the wheel turning them round it (down brings the lower one to the
//! middle, as a list); each option its own shape, so a turn changes the shape; while it
//! runs (a recording) the wheel rests and the shape turns steadily.
//!
//! Caelestia's change: driven by a spring (`STIFFNESS`, `DAMPING`, settled once under
//! `THRESHOLD`: `springDuration`) capped at 1, the shape turned `MORPH_TURN` times the
//! spring's place on top of the changes before (added up; ours the wheel's way), puffed
//! by the spring's speed (`PUFF`); its steady turn once each `TURN`; colour `primary` =
//! our `accent`. The pictures (`on_accent`) stay upright, sliding on the same spring.
//! Ours: the size is the smallest whose visible part holds the pictures at every turn,
//! puff aside (`INNER`, measured off the shapes); no redraw at rest.

use std::f32::consts::FRAC_PI_4;
use std::sync::{Arc, LazyLock};

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use mp_ui::scroll;
use mp_ui::style::{FADED, GAP_2, GAP_4, SECTION_CORNER};
use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, Transform};

use crate::music::wavy::skia;
use crate::shapes::{LOADING, Morph};

/// Seconds a steady turn (`rotateAnim`, 4666 ms, linear).
const TURN: f32 = 4.666;
const STIFFNESS: f32 = 180.0;
const DAMPING: f32 = 0.6;
const THRESHOLD: f32 = 0.075;
/// Degrees a change turns it (`morphAnimRotation`).
const MORPH_TURN: f32 = 60.0;
/// `morphScale`.
const PUFF: f32 = 0.14;
/// How far in from its box's corner the shape's middle sits.
const OUT: f32 = GAP_4;
/// Radians between two pictures on the circle: the ones beside the middle sit straight
/// out from the shape's middle along the two edges, the next ones past the box.
const STEP: f32 = FRAC_PI_4;

/// Every shape into every other: `MORPHS[a * n + b]` from `LOADING[a]` into `LOADING[b]`
/// (all 36 in 2 ms, measured 2026-11-26).
static MORPHS: LazyLock<Vec<Morph>> = LazyLock::new(|| {
    let n = LOADING.len();
    (0..n * n).map(|k| Morph::new(&LOADING[k / n], &LOADING[k % n])).collect()
});

/// The spring's place and speed `t` seconds in (`spring`).
fn spring(t: f32) -> (f32, f32) {
    let wn = STIFFNESS.sqrt();
    let (za, wd) = (DAMPING * wn, wn * (1.0 - DAMPING * DAMPING).sqrt());
    let (e, (sin, cos)) = ((-za * t).exp(), (wd * t).sin_cos());
    (1.0 - e * (cos + za / wd * sin), e * wn * wn / wd * sin)
}

/// Seconds till the spring counts as settled (`springDuration`, about 0.35).
fn settle() -> f32 {
    let c = 1.0 / (1.0 - DAMPING * DAMPING).sqrt();
    (THRESHOLD / c).ln() / (-DAMPING * STIFFNESS.sqrt())
}

/// The puff a unit of the spring's speed gives. Caelestia's `springMaxVelocity` reads
/// `z`, which there is the item's stacking order (0), not the damping, so the top speed
/// it divides by comes out as `wn` and the puff peaks near 1.07, not 1.14: kept, for the
/// same look.
fn puff() -> f32 {
    PUFF / STIFFNESS.sqrt()
}

/// The shape's farthest reach from its middle, turned and puffed, as a share of its size:
/// the room it moves in from its middle.
static REACH: LazyLock<f32> = LazyLock::new(|| {
    let top = STIFFNESS.sqrt() * (-DAMPING * DAMPING.acos() / (1.0 - DAMPING * DAMPING).sqrt()).exp();
    MORPHS.iter().map(Morph::reach).fold(0.0, f32::max) * (1.0 + top * puff())
});

/// The shape's nearest point to its middle, any shape, any time in a change, as a share of
/// its size: the round room at its middle that it always covers.
static INNER: LazyLock<f32> = LazyLock::new(|| {
    let near = |m: &Morph, t| m.at(t).map(|(x, y)| (x - 0.5).hypot(y - 0.5)).fold(f32::MAX, f32::min);
    MORPHS.iter().flat_map(|m| (0..=20).map(move |k| near(m, k as f32 / 20.0))).fold(f32::MAX, f32::min)
});

/// Which corner of its box the shape grows out of.
#[derive(Clone, Copy)]
pub enum Corner {
    TopLeft,
    BottomRight,
}

/// One option on a circle: the shape it shows (`shapes::LOADING`), its picture at the
/// middle's size and at the sides', and out of reach now (drawn at `FADED`).
pub struct Choice {
    pub shape: usize,
    pub big: image::Handle,
    pub small: image::Handle,
    pub faded: bool,
}

/// The circle's radius from the shape's middle and the shape's size, for pictures `big`
/// and `small` across: the middle one and the one beside it `GAP_2` apart one above the
/// other, the middle one's far corner on the room the shape always covers.
fn fit(big: f32, small: f32) -> (f32, f32) {
    let ring = ((big + small) / 2.0 + GAP_2) / (FRAC_PI_4.sin() - (FRAC_PI_4 - STEP).sin());
    (ring, (ring + big / std::f32::consts::SQRT_2) / *INNER)
}

/// Where the picture `d` steps from the middle one sits, from the corner of a box `w` x
/// `h` (the bottom-right: turned half round, so its next one is the lower one too).
fn spot(corner: Corner, ring: f32, d: f32, w: f32, h: f32) -> Point {
    match corner {
        Corner::TopLeft => {
            let (sin, cos) = (FRAC_PI_4 + d * STEP).sin_cos();
            Point::new(OUT + ring * cos, OUT + ring * sin)
        }
        Corner::BottomRight => {
            let (sin, cos) = (FRAC_PI_4 - d * STEP).sin_cos();
            Point::new(w - OUT - ring * cos, h - OUT - ring * sin)
        }
    }
}

/// The shape on `corner` showing option `pick` of `choices`; `live` turns it steadily
/// (and rests the wheel); the wheel's notches go out through `on_turn` (+1 the next).
pub fn dial<'a, Message: 'a>(live: bool, corner: Corner, pick: usize, choices: Vec<Choice>, colour: Color, on_turn: Option<Box<dyn Fn(i32) -> Message + 'a>>) -> Element<'a, Message> {
    let width = |h: &image::Handle| if let image::Handle::Rgba { width, .. } = h { *width as f32 } else { 0.0 };
    let (big, small) = choices.first().map_or((0.0, 0.0), |c| (width(&c.big), width(&c.small)));
    let (ring, size) = fit(big, small);
    Element::new(Shaped { live, corner, pick, choices, colour, ring, size, big, small, on_turn })
}

struct Shaped<'a, Message> {
    live: bool,
    corner: Corner,
    pick: usize,
    choices: Vec<Choice>,
    colour: Color,
    ring: f32,
    size: f32,
    big: f32,
    small: f32,
    on_turn: Option<Box<dyn Fn(i32) -> Message + 'a>>,
}

struct State {
    /// The shapes it is changing from and into, and how far.
    from: usize,
    to: usize,
    progress: f32,
    /// Degrees: the steady turn (`cRotation`), the changes before this one added up
    /// (`lRotation`), this one's (`thisLRotation`).
    spin: f32,
    turns: f32,
    turn: f32,
    scale: f32,
    /// The circle's place in options, not wrapped round: now, at this change's start, its
    /// goal; which way this change goes (1 the next, -1 the one before).
    at: f32,
    start: f32,
    goal: f32,
    way: f32,
    /// The pick last seen.
    pick: usize,
    /// The wheel's part notches (`scroll::steps`).
    carry: f32,
    /// When this change began, till its spring settles.
    change: Option<Instant>,
    last: Option<Instant>,
    picture: Option<Arc<[u32]>>,
    /// What the picture was painted from: a change of any repaints it.
    drawn: Option<((usize, usize), [u32; 3], [u8; 4], (u32, u32))>,
}

impl<Message> Widget<Message, Theme, Renderer> for Shaped<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        // Back open (the tools fold for a shot): on the option it was left on.
        let shape = self.choices.get(self.pick).map_or(0, |c| c.shape);
        let at = self.pick as f32;
        tree::State::new(State { from: shape, to: shape, progress: 1.0, spin: 0.0, turns: 0.0, turn: 0.0, scale: 1.0, at, start: at, goal: at, way: 1.0, pick: self.pick, carry: 0.0, change: None, last: None, picture: None, drawn: None })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.side()), Length::Fixed(self.side()))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let w = self.side();
        layout::Node::new(limits.resolve(Length::Fixed(w), Length::Fixed(w), Size::new(w, w)))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            if let Some(on_turn) = &self.on_turn
                && cursor.is_over(layout.bounds())
            {
                // Up is positive; down brings the next (the lower one) to the middle.
                let n = scroll::steps(&mut s.carry, *delta);
                if n != 0 {
                    shell.publish(on_turn(-n));
                }
                shell.capture_event();
            }
            return;
        }
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let now = *now;
        let moving = self.live || s.change.is_some();
        let dt = s.last.filter(|_| moving).map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32().min(0.1));
        s.last = moving.then_some(now);
        // A new pick: the short way round to it, the shape changing from the one it was
        // changing into. shortcut: a pick mid-change starts from that shape whole (a small
        // jump), fine for a notch at a time; blend from the shape shown if fast wheels show it.
        if s.pick != self.pick {
            let n = self.choices.len().max(1) as i32;
            let d = (self.pick as i32 - s.pick as i32 + n + n / 2).rem_euclid(n) - n / 2;
            (s.pick, s.start, s.goal, s.way) = (self.pick, s.at, s.goal + d as f32, d.signum() as f32);
            (s.from, s.to) = (s.to, self.choices.get(self.pick).map_or(s.to, |c| c.shape));
            s.progress = 0.0;
            s.turns = (s.turns + s.turn) % 360.0;
            s.turn = 0.0;
            s.change = Some(now);
        }
        if self.live {
            s.spin = (s.spin + dt * 360.0 / TURN) % 360.0;
        }
        // The spring (`FrameAnimation`): once settled its last values hold.
        if let Some(start) = s.change {
            let t = now.saturating_duration_since(start).as_secs_f32();
            if t >= settle() {
                (s.change, s.progress, s.at) = (None, 1.0, s.goal);
            } else {
                let (pos, vel) = spring(t);
                // "Overshooting the morph looks weird" (Caelestia's).
                s.progress = pos.min(1.0);
                s.at = s.start + (s.goal - s.start) * s.progress;
                s.turn = pos * MORPH_TURN * s.way;
                s.scale = 1.0 + vel * puff();
            }
        }
        let b = layout.bounds();
        let (w, h) = (b.width.round().max(1.0) as u32, b.height.round().max(1.0) as u32);
        let key = ((s.from, s.to), [s.progress, s.spin + s.turns + s.turn, s.scale].map(f32::to_bits), self.colour.into_rgba8(), (w, h));
        if s.drawn != Some(key) {
            s.drawn = Some(key);
            s.picture = Some(self.paint(s, w, h));
        }
        if self.live || s.change.is_some() {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let Some(picture) = &s.picture else { return };
        let b = layout.bounds();
        let at = Rectangle::new(Point::new(b.x.round(), b.y.round()), Size::new(b.width.round().max(1.0), b.height.round().max(1.0)));
        // Its own layer: a dot picture draws under its layer's boxes, and the card's
        // ground is one of them; the pictures in one more over it.
        renderer.with_layer(at, |r| r.draw_pixels(at, at.width as u32, picture.clone()));
        let n = self.choices.len() as i32;
        if n == 0 {
            return;
        }
        renderer.with_layer(at, |r| {
            // Two each side of the middle: the one leaving past one edge comes in past the
            // other (the same option, round the back).
            for k in (s.at - 2.0).floor() as i32..=(s.at + 2.0).ceil() as i32 {
                let d = k as f32 - s.at;
                if d.abs() > 2.0 {
                    continue;
                }
                let choice = &self.choices[k.rem_euclid(n) as usize];
                let side = self.small + (self.big - self.small) * (1.0 - d.abs()).max(0.0);
                // At rest each its own drawn size, sharp; between, the big one scaled.
                let handle = if (side - self.small).abs() < 0.5 { &choice.small } else { &choice.big };
                let middle = spot(self.corner, self.ring, d, at.width, at.height);
                let place = Rectangle::new(Point::new((at.x + middle.x - side / 2.0).round(), (at.y + middle.y - side / 2.0).round()), Size::new(side, side));
                let mut picture = image::Image::new(handle.clone());
                picture.opacity = if choice.faded { FADED } else { 1.0 };
                r.draw_image(picture, place, at);
            }
        });
    }
}

impl<Message> Shaped<'_, Message> {
    fn side(&self) -> f32 {
        (self.size * *REACH + OUT).ceil()
    }

    /// The shape now, `w` x `h`, as the window's premultiplied `0xAARRGGBB`.
    fn paint(&self, s: &State, w: u32, h: u32) -> Arc<[u32]> {
        let Some(mut px) = Pixmap::new(w, h) else { return Arc::from(Vec::new()) };
        let middle = spot(self.corner, 0.0, 0.0, w as f32, h as f32);
        let d = self.size * s.scale;
        let (sin, cos) = (s.spin + s.turns + s.turn).to_radians().sin_cos();
        let mut path = PathBuilder::new();
        for (k, (x, y)) in MORPHS[s.from * LOADING.len() + s.to].at(s.progress).enumerate() {
            let (x, y) = ((x - 0.5) * d, (y - 0.5) * d);
            let (x, y) = (middle.x + x * cos - y * sin, middle.y + x * sin + y * cos);
            if k == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
        }
        path.close();
        if let Some(path) = path.finish() {
            let mut paint = Paint { anti_alias: true, ..Paint::default() };
            paint.set_color(skia(self.colour));
            px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), self.rounded(w, h).as_ref());
        }
        px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
    }

    /// The square less what the box's round corner (`SECTION_CORNER`) cuts off it.
    fn rounded(&self, w: u32, h: u32) -> Option<Mask> {
        let (r, k) = (SECTION_CORNER, SECTION_CORNER * (1.0 - 0.552_284_8));
        let mut mask = Mask::new(w, h)?;
        let mut path = PathBuilder::new();
        path.move_to(0.0, r);
        path.cubic_to(0.0, k, k, 0.0, r, 0.0);
        path.line_to(w as f32, 0.0);
        path.line_to(w as f32, h as f32);
        path.line_to(0.0, h as f32);
        path.close();
        let (cw, ch) = (w as f32, h as f32);
        // Drawn for the top-left; the bottom-right is it turned half round.
        let turn = match self.corner {
            Corner::TopLeft => Transform::identity(),
            Corner::BottomRight => Transform::from_row(-1.0, 0.0, 0.0, -1.0, cw, ch),
        };
        mask.fill_path(&path.finish()?, FillRule::Winding, true, turn);
        Some(mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_ui::style::{ICON_LG, ICON_XL};

    #[test]
    fn the_spring_has_caelestias_numbers() {
        // `springDuration` about 0.35 s; there its place is past 1 (held as the turn:
        // 64.5 degrees a change, the progress capped at 1).
        let t = settle();
        assert!((t - 0.3495).abs() < 1e-3, "{t}");
        assert!((spring(t).0 - 1.075).abs() < 2e-3, "{}", spring(t).0);
        // The puff's top, at the spring's fastest (0.086 s in): near 1.07.
        let top = (0..350).map(|ms| spring(ms as f32 / 1000.0).1).fold(0.0, f32::max);
        assert!((1.0 + top * puff() - 1.0698).abs() < 1e-3, "{}", 1.0 + top * puff());
        assert!(*REACH > 0.5 && *REACH < 0.8, "{}", *REACH);
    }

    /// Ray casting: `p` inside the closed outline `poly`.
    fn inside(poly: &[(f32, f32)], p: (f32, f32)) -> bool {
        let mut hit = false;
        for (i, &(ax, ay)) in poly.iter().enumerate() {
            let (bx, by) = poly[(i + 1) % poly.len()];
            if (ay > p.1) != (by > p.1) && p.0 < ax + (p.1 - ay) * (bx - ax) / (by - ay) {
                hit = !hit;
            }
        }
        hit
    }

    #[test]
    fn the_circle_fits_its_corner() {
        // Measured 2026-11-26: the oval's middle is the nearest, 0.370 of the size.
        assert!((*INNER - 0.370).abs() < 5e-3, "{}", *INNER);
        let (big, small) = (ICON_XL as f32, ICON_LG as f32);
        let (ring, size) = fit(big, small);
        let box_side = size * *REACH + OUT;
        for corner in [Corner::TopLeft, Corner::BottomRight] {
            let at = |d| spot(corner, ring, d, box_side, box_side);
            // The ones beside the middle whole in the box, the next ones wholly past it.
            for d in [-1.0, 1.0] {
                let p = at(d);
                assert!(p.x - small / 2.0 >= 0.0 && p.y - small / 2.0 >= 0.0 && p.x + small / 2.0 <= box_side && p.y + small / 2.0 <= box_side, "{d}: {p:?}");
                let q = at(2.0 * d);
                assert!(q.x + small / 2.0 <= 0.0 || q.y + small / 2.0 <= 0.0 || q.x - small / 2.0 >= box_side || q.y - small / 2.0 >= box_side, "{}: {q:?}", 2.0 * d);
                // Beside the middle one, with a gap.
                let m = at(0.0);
                assert!((m.y - p.y).abs().max((m.x - p.x).abs()) >= (big + small) / 2.0 + GAP_2 - 1e-3, "{d}");
            }
            // Wheel down brings the lower one to the middle: the next sits lower.
            assert!(at(1.0).y > at(-1.0).y);
        }
        // Every picture's corners on every shape at every turn, read off the shapes' own
        // outlines (not `INNER`): the middle one, and the ones at either side. Half a dot in,
        // the shape's soft edge: the middle one's far corner is on the oval's edge by design.
        let middle = spot(Corner::TopLeft, 0.0, 0.0, box_side, box_side);
        for shape in 0..LOADING.len() {
            let outline: Vec<_> = MORPHS[shape * LOADING.len() + shape].at(0.0).collect();
            for degrees in (0..360).step_by(3) {
                let (sin, cos) = (degrees as f32).to_radians().sin_cos();
                let poly: Vec<_> = outline.iter().map(|&(x, y)| ((x - 0.5) * size, (y - 0.5) * size)).map(|(x, y)| (middle.x + x * cos - y * sin, middle.y + x * sin + y * cos)).collect();
                for (d, side) in [(0.0, big), (-1.0, small), (1.0, small)] {
                    let c = spot(Corner::TopLeft, ring, d, box_side, box_side);
                    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let p = (c.x + dx * (side / 2.0 - 0.5), c.y + dy * (side / 2.0 - 0.5));
                        assert!(inside(&poly, p), "shape {shape} at {degrees}: picture {d} corner {p:?}");
                    }
                }
            }
        }
    }
}
