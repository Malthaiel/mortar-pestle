//! The File Explorer's side list as a watch face (Side List Look plan, his pick 2026-12-08
//! over the music panel's joined-button stack): the places on a ring, the one at 3 o'clock
//! picked; round the edge four arcs with live numbers, a pill with the last change. Every
//! number is measured off his screenshot of Google's Pixel Watch face video (1920 x 1080,
//! his 1080p screen) in that picture's dots, the face's middle at 0,0, then his tweaks; the
//! test page holding them all is the Citadel's `.trash/side-list-ideas-2026-12-07/watch.html`.
//! Angles: 0 at 3 o'clock, clockwise (the screen's y runs down). Drawn as paths on a canvas,
//! icons too (`icon::outline`), so every part stays sharp at any size and turn. Colours are
//! Material's progress roles (his pick): empty parts, circles and the pill
//! `secondary_container`, filled parts `primary`, the picked place `primary` / `on_primary`.
//! Lives in Files until a second app wants it (his pick). Step 1: drawn still, a click
//! picks; motion, the wheel and drops are plan steps 2-3.

use std::sync::{Arc, Mutex, OnceLock};

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, LineHeight, Shaping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::widget::canvas::{Fill, Frame, Path, Stroke, Text, fill::Rule, path::Arc as Curve, stroke::LineCap};
use iced::{Color, Element, Event, Font, Length, Pixels, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};
use mp_ui::colours::Colours;
use mp_ui::icon::{Outline, outline};
use mp_ui::paint::mix;
use mp_ui::pic;
use mp_ui::style::LINE_TIGHT;
use mp_ui::words;

/// Rubik Medium with no added letter room, as the test page draws it.
const FONT: Font = Font { weight: mp_ui::style::WEIGHT, ..mp_ui::FONT };

/// His asks 2026-12-08: the edge arcs, their words and icons 25% over the watch's (`OUTER`),
/// then 40% thicker again growing outward (`THICK`); every inner part 15% under (`INNER`).
const OUTER: f32 = 1.25;
const INNER: f32 = 0.85;
const THICK: f32 = 1.4;
/// The watch's edge ring: its middle and width.
const WATCH_RING: f32 = 328.9;
const WATCH_WIDE: f32 = 21.51;
/// The edge arcs' inner edge and width; `E` the face's outer edge.
const IN_EDGE: f32 = WATCH_RING + WATCH_WIDE / 2.0 - WATCH_WIDE * OUTER;
const WIDE: f32 = WATCH_WIDE * OUTER * THICK;
const E: f32 = IN_EDGE + WIDE;
/// The scale that fit the 180 side list before the ring grew outward (the page's small copy).
const SMALLEST: f32 = 180.0 / (2.0 * (WATCH_RING + WATCH_WIDE / 2.0));
/// An edge label: the words' cap height, the icon's ink, icon to words, words to arc.
const LAB_CAP: f32 = 22.0 * OUTER * THICK;
const LAB_ICON: f32 = 28.0 * OUTER * THICK;
const LAB_GAP_ICON: f32 = 11.0 * OUTER * THICK;
const LAB_GAP_ARC: f32 = 10.5 * OUTER * THICK;
/// The edge arcs: [the icon's far edge, the arc's free end, reading way (1 clockwise)]: drive
/// used, Files' memory share, this folder's size against free space, the Bin against 1 GB.
const EDGES: [(f32, f32, f32); 4] = [(279.75, 350.03, 1.0), (81.16, 9.95, -1.0), (168.47, 101.54, -1.0), (190.05, 258.36, 1.0)];
/// A place icon's ink against its circle's radius (the watch's big button).
const ICON_REST: f32 = 85.0 / 81.91;
/// A pin's letter's cap height against its icon's ink (my pick, his "first letter").
const LETTER: f32 = 0.7;

/// The narrowest side column: the face at the page's small copy.
pub fn least_width() -> f32 {
    (2.0 * E * SMALLEST).ceil()
}

/// A spot on the ring as the watch has it: [x, y, outer radius, ring middle, ring width, gap
/// middle (degrees), gap half, the icon in the gap, its drop, the number's cap, its lift].
type Raw = [f32; 11];
const GA: Raw = [187.43, -32.56, 98.8, 86.46, 24.68, 91.4, 43.2, 51.0, 69.6, 31.0, -5.9];
const GB: Raw = [91.87, 168.69, 87.5, 75.98, 23.05, 91.05, 37.15, 38.0, 66.3, 38.0, -3.7];
const GC: Raw = [-102.78, 174.66, 71.33, 62.47, 17.72, 89.05, 43.58, 36.0, 51.8, 31.0, -0.2];

/// The watch's round buttons carry gauge A's ring shrunk to their size.
fn button(x: f32, y: f32, r: f32) -> Raw {
    let k = r / GA[2];
    [x, y, r, GA[3] * k, GA[4] * k, GA[5], GA[6], GA[7] * k, GA[8] * k, GA[9] * k, GA[10] * k]
}

fn small_button() -> Raw {
    button(-129.31, -156.56, 65.09)
}

/// A spot in polar form, its sizes `INNER` (spots stay where the watch has them).
const ANGLE: usize = 0;
const DIST: usize = 1;
const R: usize = 2;
fn polar(raw: Raw, seen: f32) -> Raw {
    let mut s = raw.map(|v| v * INNER);
    s[ANGLE] = raw[1].atan2(raw[0]).to_degrees();
    s[DIST] = raw[0].hypot(raw[1]);
    s[R] *= seen;
    (s[5], s[6]) = (raw[5], raw[6]);
    s
}

/// The spot `c` along the orbit, clockwise: 0 grow in (top left), 1 small button, 2 big
/// button, 3 picked (gauge A), 4 gauge B, 5 gauge C, 6 shrink out; between, in between.
fn at(c: f32) -> Raw {
    let (sb, bb) = (small_button(), button(38.07, -196.8, 81.91));
    let spots = [polar(sb, 0.0), polar(sb, 1.0), polar(bb, 1.0), polar(GA, 1.0), polar(GB, 1.0), polar(GC, 1.0), polar(GC, 0.0)];
    let c = c.clamp(0.0, 6.0);
    let k = (c.floor() as usize).min(5);
    let f = c - k as f32;
    std::array::from_fn(|j| spots[k][j] + (spots[k + 1][j] - spots[k][j]) * f)
}

/// The pill where the watch's clock is: its left end, right end, middle height, end radius,
/// padding and cap height.
struct Pill {
    left: f32,
    right: f32,
    y: f32,
    r: f32,
    pad: f32,
    cap: f32,
}

/// His ask 2026-12-08: the right end as near gauge A's circle as the top and bottom are to
/// theirs (the mean: 40 above, 53 below; 83 before), the left end kept.
fn pill() -> Pill {
    let (h, y, sb) = (144.1 * INNER, INNER, small_button());
    let r = h / 2.0;
    let left = -121.46 - 339.7 * INNER / 2.0;
    let above = (y - r) - (sb[1] + sb[2] * INNER);
    let below = (GC[1] - GC[2] * INNER) - (y + r);
    let gap = (above + below) / 2.0;
    let right = GA[0] - ((gap + r + GA[2] * INNER).powi(2) - (GA[1] - y).powi(2)).sqrt() + r;
    Pill { left, right, y, r, pad: 36.3 * INNER, cap: 77.0 * INNER }
}

/// Time since a change, never over 3 characters (past 99 days weeks, then years), so one
/// size fits every value (his ask 2026-12-08).
pub fn age(hours: f32) -> String {
    let (d, w) = ((hours / 24.0).round(), (hours / 168.0).round());
    if hours < 1.0 {
        format!("{}m", (hours * 60.0).round())
    } else if hours < 48.0 {
        format!("{}h", hours.round())
    } else if d < 100.0 {
        format!("{d}d")
    } else if w < 100.0 {
        format!("{w}w")
    } else {
        format!("{}y", (hours / 8766.0).round())
    }
}

/// What sits on a place's circle.
#[derive(Debug, Clone, Copy)]
pub enum Mark {
    Picture(&'static [u8]),
    Letter(char),
}

/// An edge arc's reading: its share (none: unread, greyed) and words.
pub struct Gauge {
    pub share: Option<f32>,
    pub words: String,
}

pub struct Face<'a, M> {
    places: Vec<Mark>,
    picked: Option<usize>,
    gauges: [Gauge; 4],
    pill: String,
    c: Colours,
    on_pick: Box<dyn Fn(usize) -> M + 'a>,
}

/// The face over `places` (in ring order), `picked` at 3 o'clock (none: the ring stays where
/// it was, no accent), the four edge `gauges`, the pill's words; `on_pick` on a place's
/// release.
pub fn face<'a, M>(places: Vec<Mark>, picked: Option<usize>, gauges: [Gauge; 4], pill: String, c: Colours, on_pick: impl Fn(usize) -> M + 'a) -> Face<'a, M> {
    Face { places, picked, gauges, pill, c, on_pick: Box::new(on_pick) }
}

#[derive(Default)]
struct State {
    /// The place at 3 o'clock (fractional while turning, plan step 2).
    ring: f32,
    /// The place pressed, opened if let go on it.
    held: Option<usize>,
}

/// A part's words measured once at size 100: the ink's left blank and width, each letter's
/// start and advance (kerning kept: read off the words so far).
struct Measure {
    ink_left: f32,
    ink_wide: f32,
    letters: Vec<(String, f32, f32)>,
}

fn measure(s: &str) -> Arc<Measure> {
    static KEPT: Mutex<Vec<(String, Arc<Measure>)>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().expect("kept measures");
    if let Some((_, m)) = kept.iter().find(|(k, _)| k == s) {
        return m.clone();
    }
    let wide = |t: &str| words::width_in(t, 100.0, FONT);
    let [l, _, r, _] = words::blank(s, 100.0, 100.0 * LINE_TIGHT, FONT);
    let mut letters = Vec::new();
    for (i, ch) in s.char_indices() {
        let start = wide(&s[..i]);
        letters.push((ch.to_string(), start, wide(&s[..i + ch.len_utf8()]) - start));
    }
    let m = Arc::new(Measure { ink_left: l, ink_wide: wide(s) - l - r, letters });
    if kept.len() >= 32 {
        kept.clear();
    }
    kept.push((s.to_string(), m.clone()));
    m
}

/// Rubik's cap height per dot of size, and from a line's top to the capitals' top.
fn cap() -> (f32, f32) {
    static CAP: OnceLock<(f32, f32)> = OnceLock::new();
    *CAP.get_or_init(|| {
        let [_, t, _, b] = words::blank("H", 100.0, 100.0 * LINE_TIGHT, FONT);
        ((100.0 * LINE_TIGHT - t - b) / 100.0, t / 100.0)
    })
}

fn kept_outline(data: &'static [u8]) -> Arc<Outline> {
    static KEPT: Mutex<Vec<(usize, Arc<Outline>)>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().expect("kept outlines");
    let key = data.as_ptr() as usize;
    if let Some((_, o)) = kept.iter().find(|(k, _)| *k == key) {
        return o.clone();
    }
    let o = Arc::new(outline(data));
    kept.push((key, o.clone()));
    o
}

fn edge_icons() -> [&'static [u8]; 4] {
    [pic!("bx-server"), pic!("bx-chip"), pic!("bx-folder"), pic!("bx-trash")]
}

/// A point `r` out from `o` at angle `a` (degrees).
fn out(o: Point, r: f32, a: f32) -> Point {
    let a = a.to_radians();
    Point::new(o.x + r * a.cos(), o.y + r * a.sin())
}

/// An icon's ink centred at `p`, its longer side `size`, turned `turn` degrees.
fn icon(f: &mut Frame, o: &Outline, p: Point, turn: f32, size: f32, colour: Color) {
    let k = size / o.ink.width.max(o.ink.height).max(0.001);
    f.with_save(|f| {
        f.translate(Vector::new(p.x, p.y));
        f.rotate(Radians(turn.to_radians()));
        f.scale(k);
        f.translate(Vector::new(-o.ink.center_x(), -o.ink.center_y()));
        f.fill(&o.path, Fill { rule: if o.even_odd { Rule::EvenOdd } else { Rule::NonZero }, ..Fill::from(colour) });
    });
}

/// One letter `size` tall (font size), its advance's middle and the capitals' middle at `p`,
/// turned `turn` degrees.
fn letter(f: &mut Frame, ch: &str, p: Point, turn: f32, size: f32, advance: f32, colour: Color) {
    let (cap, top) = cap();
    f.with_save(|f| {
        f.translate(Vector::new(p.x, p.y));
        f.rotate(Radians(turn.to_radians()));
        f.fill_text(words_at(ch, Point::new(-advance / 2.0, -(top + cap / 2.0) * size), size, colour));
    });
}

fn words_at(s: &str, p: Point, size: f32, colour: Color) -> Text {
    Text { content: s.into(), position: p, max_width: f32::INFINITY, color: colour, size: Pixels(size), line_height: LineHeight::Relative(LINE_TIGHT), font: FONT, align_x: Alignment::Left, align_y: Vertical::Top, shaping: Shaping::Basic }
}

fn arc(o: Point, r: f32, a0: f32, a1: f32) -> Path {
    Path::new(|b| b.arc(Curve { center: o, radius: r, start_angle: Radians(a0.min(a1).to_radians()), end_angle: Radians(a0.max(a1).to_radians()) }))
}

impl<M> Face<'_, M> {
    /// Each shown place: its index, middle, outer radius, ring spot `c` (face dots).
    fn shown(&self, ring: f32) -> Vec<(usize, Point, f32, f32)> {
        let n = self.places.len() as f32;
        (0..self.places.len())
            .filter_map(|i| {
                let mut u = (i as f32 - ring).rem_euclid(n);
                if u > n / 2.0 {
                    u -= n;
                }
                let c = 3.0 - u;
                (c > 0.0 && c < 6.0).then(|| {
                    let s = at(c);
                    (i, out(Point::ORIGIN, s[DIST], s[ANGLE]), s[R], c)
                })
            })
            .collect()
    }

    /// The place under `p` (relative to the face's middle, in pixels) at `scale`.
    fn under(&self, ring: f32, p: Vector, scale: f32) -> Option<usize> {
        let q = Point::new(p.x / scale, p.y / scale);
        self.shown(ring).into_iter().find(|(_, m, r, _)| m.distance(q) <= *r).map(|(i, ..)| i)
    }

    /// An edge arc (`EDGES[n]`) at size `k` (1 at rest), the whole edge turned `turn`.
    fn edge(&self, f: &mut Frame, o: Point, s: f32, n: usize, k: f32, turn: f32) {
        let (far, free, way) = EDGES[n];
        let (far, free) = (far + turn, free + turn);
        let g = &self.gauges[n];
        let (face, ink) = match g.share {
            Some(_) => (self.c.secondary_container, self.c.on_surface),
            None => self.c.greyed(),
        };
        let w = WIDE * k;
        let r = E - w / 2.0;
        let to_a = |px: f32| (px / r).to_degrees();
        let ic = kept_outline(edge_icons()[n]);
        let size = LAB_ICON * k;
        let iw = ic.ink.width * size / ic.ink.width.max(ic.ink.height);
        let ac = far + way * to_a(iw / 2.0);
        icon(f, &ic, out(o, r * s, ac), ac + way * 90.0, size * s, ink);
        // The words along the arc, their capitals centred on it, read the arc's way.
        let cap = LAB_CAP * k;
        let z = cap / cap_ratio();
        let m = measure(&g.words);
        let rb = r - way * cap / 2.0;
        let start = far + way * to_a(iw + LAB_GAP_ICON * k);
        let from = start - way * (m.ink_left * z / 100.0 / rb).to_degrees();
        for (ch, x, adv) in &m.letters {
            let a = from + way * ((x + adv / 2.0) * z / 100.0 / rb).to_degrees();
            letter(f, ch, out(o, r * s, a), a + way * 90.0, z * s, adv * z / 100.0 * s, ink);
        }
        let end = start + way * (m.ink_wide * z / 100.0 / rb).to_degrees();
        let p0 = end + way * to_a(LAB_GAP_ARC * k + w / 2.0);
        let p1 = free - way * to_a(w / 2.0);
        let line = Stroke::default().with_width(w * s).with_line_cap(LineCap::Round);
        f.stroke(&arc(o, r * s, p0, p1), line.with_color(face));
        if let Some(v) = g.share {
            f.stroke(&arc(o, r * s, p0, p0 + (p1 - p0) * v.clamp(0.01, 1.0)), line.with_color(self.c.primary));
        }
    }
}

fn cap_ratio() -> f32 {
    cap().0
}

impl<M: Clone> Widget<M, Theme, Renderer> for Face<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { ring: self.picked.unwrap_or(0) as f32, held: None })
    }

    fn diff(&self, tree: &mut Tree) {
        if let Some(p) = self.picked {
            tree.state.downcast_mut::<State>().ring = p as f32;
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    /// As tall as wide: the face fills its column's width (his pick).
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let w = limits.max().width;
        layout::Node::new(Size::new(w, w))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let b = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        let place = cursor.position_in(b).and_then(|p| self.under(state.ring, Vector::new(p.x - b.width / 2.0, p.y - b.height / 2.0), b.width / (2.0 * E)));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if place.is_some() => {
                state.held = place;
                shell.capture_event();
            }
            // A place opens on its release, so a hold can lift a pin first (plan step 3).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(i) = state.held.take().filter(|i| place == Some(*i)) {
                    shell.publish((self.on_pick)(i));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let b = layout.bounds();
        let ring = tree.state.downcast_ref::<State>().ring;
        let s = b.width / (2.0 * E);
        let o = Point::new(b.width / 2.0, b.height / 2.0);
        let px = |p: Point| Point::new(o.x + p.x * s, o.y + p.y * s);
        let c = &self.c;
        let mut f = Frame::new(renderer, b.size());
        for n in 0..EDGES.len() {
            self.edge(&mut f, o, s, n, 1.0, 0.0);
        }
        // The pill: the history icon then the words, one size for every value: the widest
        // the format can write fits inside the pads (his ask 2026-12-08).
        let p = pill();
        f.fill(&Path::rounded_rectangle(px(Point::new(p.left, p.y - p.r)), Size::new((p.right - p.left) * s, 2.0 * p.r * s), (p.r * s).into()), c.secondary_container);
        let hist = kept_outline(pic!("bx-history"));
        let icon_per_cap = 28.0 / 22.0 * hist.ink.width / hist.ink.width.max(hist.ink.height);
        let tall = ((p.right - p.left - 2.0 * p.pad) / (icon_per_cap + 0.5 + widest_age())).min(p.cap);
        let z = tall / cap_ratio();
        let m = measure(&self.pill);
        let (iw, tw) = (tall * icon_per_cap, m.ink_wide * z / 100.0);
        let x0 = (p.left + p.right) / 2.0 - (iw + tall / 2.0 + tw) / 2.0;
        icon(&mut f, &hist, px(Point::new(x0 + iw / 2.0, p.y)), 0.0, tall * 28.0 / 22.0 * s, c.on_secondary_container);
        let (capr, top) = cap();
        let ink_x = x0 + iw + tall / 2.0;
        f.fill_text(words_at(&self.pill, px(Point::new(ink_x - m.ink_left * z / 100.0, p.y - (top + capr / 2.0) * z)), z * s, c.on_secondary_container));
        // The places: every spot wears its circle; the picked one's accent glides with the ring.
        for (i, m, r, at_c) in self.shown(ring) {
            let accent = if self.picked.is_some() { (1.0 - (at_c - 3.0).abs()).max(0.0) } else { 0.0 };
            f.fill(&Path::circle(px(m), r * s), mix(c.secondary_container, c.primary, accent));
            let ink = mix(c.on_secondary_container, c.on_primary, accent);
            let size = ICON_REST * r;
            match self.places[i] {
                Mark::Picture(data) => icon(&mut f, &kept_outline(data), px(m), 0.0, size * s, ink),
                Mark::Letter(ch) => {
                    let z = size * LETTER / cap_ratio();
                    let lm = measure(&ch.to_string());
                    let adv = lm.letters.first().map_or(0.0, |l| l.2) * z / 100.0;
                    letter(&mut f, &ch.to_string(), px(m), 0.0, z * s, adv * s, ink);
                }
            }
        }
        renderer.with_translation(Vector::new(b.x, b.y), |r| r.draw_geometry(f.into_geometry()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let b = layout.bounds();
        let ring = tree.state.downcast_ref::<State>().ring;
        match cursor.position_in(b) {
            Some(p) if self.under(ring, Vector::new(p.x - b.width / 2.0, p.y - b.height / 2.0), b.width / (2.0 * E)).is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// The widest time-since the pill can show, per dot of cap height (ink, Rubik Medium).
fn widest_age() -> f32 {
    static WIDEST: OnceLock<f32> = OnceLock::new();
    *WIDEST.get_or_init(|| {
        let all = [(60, "m"), (48, "h"), (99, "d"), (99, "w"), (99, "y")].iter().flat_map(|(n, u)| (0..=*n).map(move |v| format!("{v}{u}"))).collect::<Vec<_>>();
        // The widest by advance (cheap), then its ink (a picture each).
        let widest = all.iter().max_by(|a, b| words::width_in(a, 100.0, FONT).total_cmp(&words::width_in(b, 100.0, FONT))).expect("ages");
        measure(widest).ink_wide / (100.0 * cap_ratio())
    })
}

impl<'a, M: Clone + 'a> From<Face<'a, M>> for Element<'a, M> {
    fn from(f: Face<'a, M>) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picked_spot_is_gauge_a() {
        let s = at(3.0);
        let p = out(Point::ORIGIN, s[DIST], s[ANGLE]);
        assert!((p.x - GA[0]).abs() < 0.01 && (p.y - GA[1]).abs() < 0.01);
        assert!((s[R] - GA[2] * INNER).abs() < 0.01);
        assert_eq!(at(0.0)[R], 0.0);
        assert_eq!(at(6.0)[R], 0.0);
    }

    #[test]
    fn the_pill_ends_as_on_the_page() {
        let p = pill();
        assert!((p.left + 265.83).abs() < 0.01 && (p.right - 60.0).abs() < 0.01, "{} {}", p.left, p.right);
    }

    #[test]
    fn ages_stay_three_letters() {
        for h in [0.0, 0.99, 1.0, 47.0, 48.0, 2375.0, 2400.0, 16700.0, 17000.0, 800000.0] {
            assert!(age(h).chars().count() <= 3, "{h}: {}", age(h));
        }
        assert_eq!(age(0.7), "42m");
        assert_eq!(age(153.8), "6d");
    }

    #[test]
    fn the_smallest_face_is_186() {
        assert_eq!(least_width(), 186.0);
    }
}
