//! Caelestia's "finding lyrics" shape (caelestia-dots/shell `components/controls/
//! LoadingIndicator.qml` @0e6da61, `containsIcon`; his name for it 2026-11-26): Material's
//! shapes (`shapes::LOADING`) turning one into the next on a beat. The recorder's button
//! (Right Panel Split step 2, his redesign 2026-11-26); his picks: the shapes only, no
//! round backing; whole inside its box, as Caelestia's lyrics shape sits in its section
//! (his ask 2026-11-26, after a first build cut by the box's top, left and bottom); still
//! at rest, moving while a recording runs; "caelesita's numbers, plain way - but make sure the
//! animations look identical".
//!
//! Caelestia's: every `BEAT` (a `Timer`, its first at once) the next shape, the change
//! driven by a spring (`STIFFNESS`, `DAMPING`, settled once under `THRESHOLD`:
//! `springDuration`) capped at 1, the shape turned `MORPH_TURN` times the spring's place
//! on top of the changes before (added up), puffed by the spring's speed (`PUFF`), and
//! turning once each `TURN` besides; colour `primary` = our `accent`. The picture
//! (`on_accent`) sits at its middle, upright (Caelestia's lyrics shape holds none).
//! Ours: when the recording ends, the change in flight settles and all of it holds there
//! (Caelestia's stops dead, mid-change, and its steady turn starts again from 0); no
//! redraw at rest.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::music::wavy::skia;
use crate::shapes::{LOADING, Morph};

/// The `Timer`'s interval.
const BEAT: Duration = Duration::from_millis(650);
/// Seconds a steady turn (`rotateAnim`, 4666 ms, linear).
const TURN: f32 = 4.666;
const STIFFNESS: f32 = 180.0;
const DAMPING: f32 = 0.6;
const THRESHOLD: f32 = 0.075;
/// Degrees a change turns it (`morphAnimRotation`).
const MORPH_TURN: f32 = 60.0;
/// `morphScale`.
const PUFF: f32 = 0.14;

/// Each shape into the next: `MORPHS[i]` from `LOADING[i]`.
static MORPHS: LazyLock<Vec<Morph>> = LazyLock::new(|| (0..LOADING.len()).map(|i| Morph::new(&LOADING[i], &LOADING[(i + 1) % LOADING.len()])).collect());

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
/// the room it moves in, each side of its middle.
static REACH: LazyLock<f32> = LazyLock::new(|| {
    let top = STIFFNESS.sqrt() * (-DAMPING * DAMPING.acos() / (1.0 - DAMPING * DAMPING).sqrt()).exp();
    MORPHS.iter().map(Morph::reach).fold(0.0, f32::max) * (1.0 + top * puff())
});

/// The shape `size` across, `picture` at its middle; `live` moves it. A square as wide as
/// its reach both ways, so no turn or puff leaves it.
pub fn morph<'a, Message: 'a>(live: bool, size: f32, colour: Color, picture: image::Handle) -> Element<'a, Message> {
    Element::new(Shaped { live, size, colour, picture })
}

struct Shaped {
    live: bool,
    size: f32,
    colour: Color,
    picture: image::Handle,
}

struct State {
    /// The shape it is turning into (`shapeIndex`); at rest the first, whole.
    index: usize,
    progress: f32,
    /// Degrees: the steady turn (`cRotation`), the changes before this one added up
    /// (`lRotation`), this one's (`thisLRotation`).
    spin: f32,
    turns: f32,
    turn: f32,
    scale: f32,
    /// When this change began, till its spring settles.
    change: Option<Instant>,
    /// The next beat, while live.
    next: Option<Instant>,
    last: Option<Instant>,
    picture: Option<Arc<[u32]>>,
    /// What the picture was painted from: a change of any repaints it.
    drawn: Option<(usize, [u32; 3], [u8; 4], (u32, u32))>,
}

impl<Message> Widget<Message, Theme, Renderer> for Shaped {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { index: 0, progress: 1.0, spin: 0.0, turns: 0.0, turn: 0.0, scale: 1.0, change: None, next: None, last: None, picture: None, drawn: None })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.side()), Length::Fixed(self.side()))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let w = self.side();
        layout::Node::new(limits.resolve(Length::Fixed(w), Length::Fixed(w), Size::new(w, w)))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let (now, s) = (*now, tree.state.downcast_mut::<State>());
        let moving = self.live || s.change.is_some();
        let dt = s.last.filter(|_| moving).map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32().min(0.1));
        s.last = moving.then_some(now);
        // The beat (`Timer`, `triggeredOnStart`): the next shape, from the one it reached.
        if self.live {
            let next = *s.next.get_or_insert(now);
            if now >= next {
                s.index = (s.index + 1) % LOADING.len();
                s.progress = 0.0;
                s.turns = (s.turns + s.turn) % 360.0;
                s.turn = 0.0;
                s.change = Some(now);
                s.next = Some((next + BEAT).max(now));
            }
        } else {
            s.next = None;
        }
        if moving {
            s.spin = (s.spin + dt * 360.0 / TURN) % 360.0;
        }
        // The spring (`FrameAnimation`): once settled its last values hold.
        if let Some(start) = s.change {
            let t = now.saturating_duration_since(start).as_secs_f32();
            if t >= settle() {
                s.change = None;
            } else {
                let (pos, vel) = spring(t);
                // "Overshooting the morph looks weird" (Caelestia's).
                s.progress = pos.min(1.0);
                s.turn = pos * MORPH_TURN;
                s.scale = 1.0 + vel * puff();
            }
        }
        let b = layout.bounds();
        let (w, h) = (b.width.round().max(1.0) as u32, b.height.round().max(1.0) as u32);
        let key = (s.index, [s.progress, s.spin + s.turns + s.turn, s.scale].map(f32::to_bits), self.colour.into_rgba8(), (w, h));
        if s.drawn != Some(key) {
            s.drawn = Some(key);
            s.picture = Some(self.paint(s, w, h));
        }
        if self.live || s.change.is_some() {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let Some(picture) = &tree.state.downcast_ref::<State>().picture else { return };
        let b = layout.bounds();
        let at = Rectangle::new(Point::new(b.x.round(), b.y.round()), Size::new(b.width.round().max(1.0), b.height.round().max(1.0)));
        // Its own layer: a dot picture draws under its layer's boxes, and the card's
        // ground is one of them; the picture in one more over it.
        renderer.with_layer(at, |r| r.draw_pixels(at, at.width as u32, picture.clone()));
        let image::Handle::Rgba { width, height, .. } = &self.picture else { return };
        let (pw, ph) = (*width as f32, *height as f32);
        let spot = Rectangle::new(Point::new((at.x + (at.width - pw) / 2.0).round(), (at.y + (at.height - ph) / 2.0).round()), Size::new(pw, ph));
        renderer.with_layer(at, |r| r.draw_image(image::Image::new(self.picture.clone()), spot, at));
    }
}

impl Shaped {
    fn side(&self) -> f32 {
        (2.0 * self.size * *REACH).ceil()
    }

    /// The shape now, `w` x `h`, as the window's premultiplied `0xAARRGGBB`.
    fn paint(&self, s: &State, w: u32, h: u32) -> Arc<[u32]> {
        let Some(mut px) = Pixmap::new(w, h) else { return Arc::from(Vec::new()) };
        let (mx, my, d) = (w as f32 / 2.0, h as f32 / 2.0, self.size * s.scale);
        let (sin, cos) = (s.spin + s.turns + s.turn).to_radians().sin_cos();
        let mut path = PathBuilder::new();
        for (k, (x, y)) in MORPHS[(s.index + LOADING.len() - 1) % LOADING.len()].at(s.progress).enumerate() {
            let (x, y) = ((x - 0.5) * d, (y - 0.5) * d);
            let (x, y) = (mx + x * cos - y * sin, my + x * sin + y * cos);
            if k == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
        }
        path.close();
        if let Some(path) = path.finish() {
            let mut paint = Paint { anti_alias: true, ..Paint::default() };
            paint.set_color(skia(self.colour));
            px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
        px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_has_caelestias_numbers() {
        // `springDuration` about 0.35 s, inside the 650 ms beat; there its place is past 1
        // (held as the turn: 64.5 degrees a change, the progress capped at 1).
        let t = settle();
        assert!((t - 0.3495).abs() < 1e-3, "{t}");
        assert!((spring(t).0 - 1.075).abs() < 2e-3, "{}", spring(t).0);
        // The puff's top, at the spring's fastest (0.086 s in): near 1.07.
        let top = (0..350).map(|ms| spring(ms as f32 / 1000.0).1).fold(0.0, f32::max);
        assert!((1.0 + top * puff() - 1.0698).abs() < 1e-3, "{}", 1.0 + top * puff());
        assert!(*REACH > 0.5 && *REACH < 0.8, "{}", *REACH);
    }
}
