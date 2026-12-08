//! The watch face (Side List Look plan, his pick 2026-12-08 over the music panel's
//! joined-button stack): an app's less-common tools on a ring the wheel turns (his ask
//! 2026-12-08, chat 6); round the edge four arcs with live numbers, a pill with one number
//! and its icon. The File Explorer's side column first, then the browser's tab card (his
//! ask 2026-12-08, chat 7: it moved here for its second user). Every
//! number is measured off his screenshot of Google's Pixel Watch face video (1920 x 1080,
//! his 1080p screen) in that picture's dots, the face's middle at 0,0, then his tweaks; the
//! test page holding them all is the Citadel's `.trash/side-list-ideas-2026-12-07/watch.html`.
//! Angles: 0 at 3 o'clock, clockwise (the screen's y runs down). Drawn as paths on a canvas,
//! icons too (`icon::outline`), so every part stays sharp at any size and turn. Colours are
//! Google's Wear OS roles (his ask 2026-12-08, androidx wear material3 tokens): tracks,
//! circles and the pill Wear's `SurfaceContainer` (tone 20 on black: our nearest is
//! `surface_container_highest`), filled parts `primary` (progress indicator), every icon
//! `primary` (tonal icon button), words `on_surface`; a tool switched on (hidden files, a
//! pinned folder) `primary` with an `on_primary` icon, one out of reach `Colours::greyed`.

use std::sync::{Arc, Mutex, OnceLock};

use crate::colours::Colours;
use crate::icon::{Outline, outline};
use crate::motion::{EFFECTS, SPATIAL, Tween};
use crate::paint::mix;
use crate::scroll;
use crate::style::{HOVER, LINE_TIGHT, PRESS};
use crate::words;
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, LineHeight, Shaping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{Fill, Frame, Path, Stroke, Text, fill::Rule, path::Arc as Curve, stroke::LineCap};
use iced::{Color, Element, Event, Font, Length, Pixels, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, window};

/// Rubik Medium with no added letter room, as the test page draws it.
const FONT: Font = Font { weight: crate::style::WEIGHT, ..crate::FONT };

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
/// The edge arcs: [the icon's far edge, the arc's free end, reading way (1 clockwise)]: top,
/// right, bottom, left (Files: drive used, its memory share, the folder's size, the Bin).
const EDGES: [(f32, f32, f32); 4] = [(279.75, 350.03, 1.0), (81.16, 9.95, -1.0), (168.47, 101.54, -1.0), (190.05, 258.36, 1.0)];
/// A tool icon's ink against its circle's radius (the watch's big button).
const ICON_REST: f32 = 85.0 / 81.91;
/// The tool at 3 o'clock as a window opens: the first five show (my pick).
const START: f32 = 2.0;
/// An edge arc under the pointer grows by `GROW` (his ask), but only once the pointer moves
/// slower than `SLOW` pixels a millisecond over it or has rested `STILL` (a fast pass grows
/// nothing; a set wait felt too long twice); once grown it stays while the pointer is on it.
const GROW: f32 = 0.25;
const SLOW: f32 = 0.35;
const STILL: std::time::Duration = std::time::Duration::from_millis(60);
/// The edge's turn per wheel notch, and per place the ring moves (half a place's step).
const EDGE_STEP: f32 = 30.0;

/// The narrowest side column: the face at the page's small copy.
pub fn least_width() -> f32 {
    (2.0 * E * SMALLEST).ceil()
}

/// A spot on the ring as the watch has it: [x, y, outer radius].
type Raw = [f32; 3];
const GA: Raw = [187.43, -32.56, 98.8];

/// The video caught the watch's ring mid-turn, so the picked spot sat above the pill (his
/// find 2026-12-08). Every spot turns on by this many degrees round the face's middle, the
/// one turn that puts gauge A level with the pill while the pill sits evenly between the
/// small button and gauge C: `x sin t + y cos t = k` with A against the two's mean.
fn settle() -> f32 {
    let sb = small_button();
    let (x, y) = (GA[0] - (sb[0] + GC[0]) / 2.0, GA[1] - (sb[1] + GC[1]) / 2.0);
    let k = (sb[2] - GC[2]) * INNER / 2.0;
    ((k / x.hypot(y)).asin() - y.atan2(x)).to_degrees()
}

/// A watch spot turned on by `settle`.
fn turned(raw: Raw) -> Raw {
    let mut s = raw;
    let p = out(Point::ORIGIN, raw[0].hypot(raw[1]), raw[1].atan2(raw[0]).to_degrees() + settle());
    (s[0], s[1]) = (p.x, p.y);
    s
}
const GB: Raw = [91.87, 168.69, 87.5];
const GC: Raw = [-102.78, 174.66, 71.33];
/// The watch's two round buttons.
const SB: Raw = [-129.31, -156.56, 65.09];
const BB: Raw = [38.07, -196.8, 81.91];

fn small_button() -> Raw {
    SB
}

/// A spot in polar form, its size `INNER` (spots stay where the watch has them).
const ANGLE: usize = 0;
const DIST: usize = 1;
const R: usize = 2;
fn polar(raw: Raw, seen: f32) -> Raw {
    [raw[1].atan2(raw[0]).to_degrees(), raw[0].hypot(raw[1]), raw[2] * INNER * seen]
}

/// The spot `c` along the orbit, clockwise: 0 grow in (top left), 1 small button, 2 big
/// button, 3 picked (gauge A), 4 gauge B, 5 gauge C, 6 shrink out; between, in between.
fn at(c: f32) -> Raw {
    let (sb, bb, ga, gb, gc) = (turned(SB), turned(BB), turned(GA), turned(GB), turned(GC));
    let spots = [polar(sb, 0.0), polar(sb, 1.0), polar(bb, 1.0), polar(ga, 1.0), polar(gb, 1.0), polar(gc, 1.0), polar(gc, 0.0)];
    let c = c.clamp(0.0, 6.0);
    let k = (c.floor() as usize).min(5);
    let f = c - k as f32;
    std::array::from_fn(|j| spots[k][j] + (spots[k + 1][j] - spots[k][j]) * f)
}

/// The pill where the watch's clock is: its left end, right end, middle height, end radius,
/// padding and cap height.
struct PillShape {
    left: f32,
    right: f32,
    y: f32,
    r: f32,
    pad: f32,
    cap: f32,
}

/// His ask 2026-12-08: the right end as near gauge A's circle as the top and bottom are to
/// theirs (the mean: 40 above, 53 below; 83 before), the left end kept.
fn pill() -> PillShape {
    let (sb, ga, gc) = (turned(small_button()), turned(GA), turned(GC));
    let (h, y) = (144.1 * INNER, ga[1]);
    let r = h / 2.0;
    let left = -121.46 - 339.7 * INNER / 2.0;
    let above = (y - r) - (sb[1] + sb[2] * INNER);
    let below = (gc[1] - gc[2] * INNER) - (y + r);
    let gap = (above + below) / 2.0;
    let right = ga[0] - ((gap + r + ga[2] * INNER).powi(2) - (ga[1] - y).powi(2)).sqrt() + r;
    PillShape { left, right, y, r, pad: 36.3 * INNER, cap: 77.0 * INNER }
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

/// A tool on the ring: its picture, whether it is switched on (accent), what a press
/// sends (none: out of reach, greyed).
pub struct Tool<M> {
    pub mark: &'static [u8],
    pub lit: bool,
    pub on: Option<M>,
}

/// An edge arc's reading: its icon, its share (none: unread, greyed) and words.
pub struct Gauge {
    pub mark: &'static [u8],
    pub share: Option<f32>,
    pub words: String,
}

/// The pill's icon and words, sized once for `widest`: the widest words its format can
/// write (`widest`), so one size fits every value (his ask 2026-12-08).
pub struct Pill {
    pub mark: &'static [u8],
    pub words: String,
    pub widest: &'static str,
}

pub struct Face<M> {
    tools: Vec<Tool<M>>,
    gauges: [Gauge; 4],
    pill: Pill,
    c: Colours,
}

/// The face with `tools` on its ring (in ring order), the four edge `gauges` (top, right,
/// bottom, left), the `pill`. A tool sends its message on a release over it.
pub fn face<M>(tools: Vec<Tool<M>>, gauges: [Gauge; 4], pill: Pill, c: Colours) -> Face<M> {
    Face { tools, gauges, pill, c }
}

/// The widest of `all` by advance (Rubik Medium): a pill's `widest`.
pub fn widest(all: impl Iterator<Item = String>) -> String {
    all.max_by(|a, b| words::width_in(a, 100.0, FONT).total_cmp(&words::width_in(b, 100.0, FONT))).unwrap_or_default()
}

struct State {
    /// The last frame's time (a redraw's), what every spring is read at.
    now: Instant,
    /// The tool at 3 o'clock, counted on round the ring (never wrapped), on its spring; `aim`
    /// where it goes. The edge turns half a tool's step with it from `START`.
    ring: Tween,
    aim: f32,
    /// The edge's own turn in degrees (the wheel over it), on its spring, and where it goes.
    turn: Tween,
    turn_aim: f32,
    /// The wheel's part notches (a touchpad's small moves).
    carry: f32,
    /// The tool pressed, run if let go on it.
    held: Option<usize>,
    /// Each tool's hover / press layer, eased.
    layers: Vec<Tween>,
    /// Each edge arc's grow, 0 at rest to 1.
    grow: [Tween; 4],
    /// The arc under the pointer, the one grown, the pointer's last spot and time, and
    /// whether it moved slowly there.
    cand: Option<usize>,
    hot: Option<usize>,
    last: Option<(Point, Instant)>,
    slow: bool,
}

/// The edge arc at `q` (face dots from the middle), the edge turned `rot`: from a ring's
/// width inside the arcs outward, and between an arc's two ends.
fn edge_at(q: Vector, rot: f32) -> Option<usize> {
    let r = q.x.hypot(q.y);
    if r < IN_EDGE - WIDE / 2.0 || r > E + WIDE {
        return None;
    }
    let a = (q.y.atan2(q.x).to_degrees() - rot).rem_euclid(360.0);
    EDGES.iter().position(|(far, free, _)| a >= far.min(*free) && a <= far.max(*free))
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

impl<M> Face<M> {
    /// Each shown tool: its index, middle, outer radius, ring spot `c` (face dots).
    fn shown(&self, ring: f32) -> Vec<(usize, Point, f32, f32)> {
        let n = self.tools.len() as f32;
        (0..self.tools.len())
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

    /// The tool under `p` (relative to the face's middle, in pixels) at `scale`.
    fn under(&self, ring: f32, p: Vector, scale: f32) -> Option<usize> {
        let q = Point::new(p.x / scale, p.y / scale);
        self.shown(ring).into_iter().find(|(_, m, r, _)| m.distance(q) <= *r).map(|(i, ..)| i)
    }

    /// An edge arc (`EDGES[n]`) at size `k` (1 at rest), the whole edge turned `turn`.
    fn edge(&self, f: &mut Frame, o: Point, s: f32, n: usize, k: f32, turn: f32) {
        let (far, free, way) = EDGES[n];
        let (far, free) = (far + turn, free + turn);
        let g = &self.gauges[n];
        let (face, ink, pic) = match g.share {
            Some(_) => (self.c.surface_container_highest, self.c.on_surface, self.c.primary),
            None => {
                let (face, ink) = self.c.greyed();
                (face, ink, ink)
            }
        };
        let w = WIDE * k;
        let r = E - w / 2.0;
        let to_a = |px: f32| (px / r).to_degrees();
        let ic = kept_outline(g.mark);
        let size = LAB_ICON * k;
        let iw = ic.ink.width * size / ic.ink.width.max(ic.ink.height);
        let ac = far + way * to_a(iw / 2.0);
        icon(f, &ic, out(o, r * s, ac), ac + way * 90.0, size * s, pic);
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

impl<M: Clone> Widget<M, Theme, Renderer> for Face<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let (now, rest) = (Instant::now(), Tween::new(0.0, EFFECTS));
        tree::State::new(State {
            now,
            ring: Tween::new(START, SPATIAL),
            aim: START,
            turn: Tween::new(0.0, SPATIAL),
            turn_aim: 0.0,
            carry: 0.0,
            held: None,
            layers: Vec::new(),
            grow: [rest; 4],
            cand: None,
            hot: None,
            last: None,
            slow: false,
        })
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
        let s = tree.state.downcast_mut::<State>();
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let now = s.now;
        let scale = b.width / (2.0 * E);
        let from_middle = cursor.position_in(b).map(|p| Vector::new(p.x - b.width / 2.0, p.y - b.height / 2.0));
        let dots = from_middle.map(|v| v * (1.0 / scale));
        let ring = s.ring.value(now);
        let rot = (ring - START) * EDGE_STEP + s.turn.value(now);
        // Only a tool in reach takes the pointer.
        let place = from_middle.and_then(|v| self.under(ring, v, scale)).filter(|i| self.tools[*i].on.is_some());
        let n = self.tools.len();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if place.is_some() => {
                s.held = place;
                shell.capture_event();
            }
            // A tool runs on its release over it (Material's buttons).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(on) = s.held.take().filter(|i| place == Some(*i)).and_then(|i| self.tools[i].on.clone()) {
                    shell.publish(on);
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                s.slow = s.last.is_some_and(|(p, t)| p.distance(*position) / (now.saturating_duration_since(t).as_secs_f32() * 1000.0).max(1.0) < SLOW);
                s.last = Some((*position, now));
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                (s.cand, s.last) = (None, None);
            }
            // Over the edge band only the edge turns; elsewhere a tool a notch (the edge
            // turning along), running none.
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if dots.is_some() => {
                let steps = scroll::steps(&mut s.carry, *delta) as f32;
                if steps != 0.0 {
                    if dots.is_some_and(|q| q.x.hypot(q.y) >= IN_EDGE - WIDE / 2.0) {
                        s.turn_aim -= EDGE_STEP * steps;
                        s.turn.go(s.turn_aim, now);
                    } else if n > 0 {
                        s.aim -= steps;
                        s.ring.go(s.aim, now);
                    }
                }
                shell.capture_event();
            }
            _ => {}
        }
        // The arc under the pointer, read every frame: the wheel turns the edge under a still
        // pointer, and the arc it brings there grows too (his ask 2026-12-08).
        s.cand = dots.and_then(|q| edge_at(q, rot));
        // Speed only starts a grow; a grown arc stays while the pointer is on it (his ask).
        let still = s.last.is_none_or(|(_, t)| now.saturating_duration_since(t) >= STILL);
        let hot = s.cand.filter(|c| s.hot == Some(*c) || s.slow || still);
        s.hot = hot;
        for (i, g) in s.grow.iter_mut().enumerate() {
            g.go(if hot == Some(i) { 1.0 } else { 0.0 }, now);
        }
        s.layers.resize(n, Tween::new(0.0, EFFECTS));
        for (i, l) in s.layers.iter_mut().enumerate() {
            let on = place == Some(i);
            l.go(
                if on && s.held == Some(i) {
                    PRESS
                } else if on {
                    HOVER
                } else {
                    0.0
                },
                now,
            );
        }
        // Nothing ticks at rest: a redraw only while a spring moves, or when a resting
        // pointer's wait for a grow runs out.
        if s.ring.moving(now) || s.turn.moving(now) || s.grow.iter().chain(&s.layers).any(|t| t.moving(now)) {
            shell.request_redraw();
        } else if let (Some(c), Some((_, t))) = (s.cand, s.last)
            && s.hot != Some(c)
        {
            shell.request_redraw_at(t + STILL);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<State>();
        let now = st.now;
        let ring = st.ring.value(now);
        let s = b.width / (2.0 * E);
        let o = Point::new(b.width / 2.0, b.height / 2.0);
        let px = |p: Point| Point::new(o.x + p.x * s, o.y + p.y * s);
        let c = &self.c;
        let mut f = Frame::new(renderer, b.size());
        // The edge turns half a tool's step with the ring, plus its own wheel turn.
        let rot = (ring - START) * EDGE_STEP + st.turn.value(now);
        for (n, g) in st.grow.iter().enumerate() {
            self.edge(&mut f, o, s, n, 1.0 + GROW * g.value(now), rot);
        }
        // The pill: its icon then the words, one size for every value: the widest the
        // format can write fits inside the pads (his ask 2026-12-08).
        let p = pill();
        f.fill(&Path::rounded_rectangle(px(Point::new(p.left, p.y - p.r)), Size::new((p.right - p.left) * s, 2.0 * p.r * s), (p.r * s).into()), c.surface_container_highest);
        let hist = kept_outline(self.pill.mark);
        let icon_per_cap = 28.0 / 22.0 * hist.ink.width / hist.ink.width.max(hist.ink.height);
        let widest = measure(self.pill.widest).ink_wide / (100.0 * cap_ratio());
        let tall = ((p.right - p.left - 2.0 * p.pad) / (icon_per_cap + 0.5 + widest)).min(p.cap);
        let z = tall / cap_ratio();
        let m = measure(&self.pill.words);
        let (iw, tw) = (tall * icon_per_cap, m.ink_wide * z / 100.0);
        let x0 = (p.left + p.right) / 2.0 - (iw + tall / 2.0 + tw) / 2.0;
        icon(&mut f, &hist, px(Point::new(x0 + iw / 2.0, p.y)), 0.0, tall * 28.0 / 22.0 * s, c.primary);
        let (capr, top) = cap();
        let ink_x = x0 + iw + tall / 2.0;
        f.fill_text(words_at(&self.pill.words, px(Point::new(ink_x - m.ink_left * z / 100.0, p.y - (top + capr / 2.0) * z)), z * s, c.on_surface));
        // The tools: every spot wears its circle, a tool switched on the accent, one out of
        // reach greyed, with Material's hover / press layer of its icon's colour.
        for (i, m, r, _) in self.shown(ring) {
            let t = &self.tools[i];
            let (face, ink) = match (t.on.is_some(), t.lit) {
                (false, _) => c.greyed(),
                (true, true) => (c.primary, c.on_primary),
                (true, false) => (c.surface_container_highest, c.primary),
            };
            let layer = st.layers.get(i).map_or(0.0, |l| l.value(now));
            f.fill(&Path::circle(px(m), r * s), mix(face, ink, layer));
            icon(&mut f, &kept_outline(t.mark), px(m), 0.0, ICON_REST * r * s, ink);
        }
        renderer.with_translation(Vector::new(b.x, b.y), |r| r.draw_geometry(f.into_geometry()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<State>();
        let ring = st.ring.value(st.now);
        match cursor.position_in(b) {
            Some(p) if self.under(ring, Vector::new(p.x - b.width / 2.0, p.y - b.height / 2.0), b.width / (2.0 * E)).is_some_and(|i| self.tools[i].on.is_some()) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// The widest `age` can write (by advance; its ink is measured as the pill draws): a
/// time-since pill's `widest`.
pub fn widest_age() -> &'static str {
    static WIDEST: OnceLock<String> = OnceLock::new();
    WIDEST.get_or_init(|| widest([(60, "m"), (48, "h"), (99, "d"), (99, "w"), (99, "y")].iter().flat_map(|(n, u)| (0..=*n).map(move |v| format!("{v}{u}")))))
}

impl<'a, M: Clone + 'a> From<Face<M>> for Element<'a, M> {
    fn from(f: Face<M>) -> Self {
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
        let ga = turned(GA);
        assert!((p.x - ga[0]).abs() < 0.01 && (p.y - ga[1]).abs() < 0.01);
        assert!((p.y - pill().y).abs() < 0.01, "level with the pill");
        assert!((s[R] - GA[2] * INNER).abs() < 0.01);
        assert_eq!(at(0.0)[R], 0.0);
        assert_eq!(at(6.0)[R], 0.0);
    }

    #[test]
    fn the_pill_keeps_even_gaps() {
        let (p, ga, sb, gc) = (pill(), turned(GA), turned(small_button()), turned(GC));
        assert!((p.left + 265.83).abs() < 0.01, "{}", p.left);
        let above = (p.y - p.r) - (sb[1] + sb[2] * INNER);
        let below = (gc[1] - gc[2] * INNER) - (p.y + p.r);
        assert!((above - below).abs() < 0.01, "{above} {below}");
        let right = Point::new(p.right - p.r, p.y).distance(Point::new(ga[0], ga[1])) - p.r - ga[2] * INNER;
        assert!((right - (above + below) / 2.0).abs() < 0.01, "{right}");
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
    fn an_edge_is_found_through_its_turn() {
        let r = E - WIDE / 2.0;
        let q = |a: f32| Vector::new(r * a.to_radians().cos(), r * a.to_radians().sin());
        assert_eq!(edge_at(q(315.0), 0.0), Some(0));
        assert_eq!(edge_at(q(345.0), 30.0), Some(0));
        assert_eq!(edge_at(q(315.0), 90.0), Some(3));
        assert_eq!(edge_at(Vector::new(0.0, 0.0), 0.0), None);
    }

    #[test]
    fn the_smallest_face_is_186() {
        assert_eq!(least_width(), 186.0);
    }
}
