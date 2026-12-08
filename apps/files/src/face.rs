//! The File Explorer's side list as a watch face (Side List Look plan, his pick 2026-12-08
//! over the music panel's joined-button stack): the places on a ring, the one at 3 o'clock
//! picked; round the edge four arcs with live numbers, a pill with the last change. Every
//! number is measured off his screenshot of Google's Pixel Watch face video (1920 x 1080,
//! his 1080p screen) in that picture's dots, the face's middle at 0,0, then his tweaks; the
//! test page holding them all is the Citadel's `.trash/side-list-ideas-2026-12-07/watch.html`.
//! Angles: 0 at 3 o'clock, clockwise (the screen's y runs down). Drawn as paths on a canvas,
//! icons too (`icon::outline`), so every part stays sharp at any size and turn. Colours are
//! Google's Wear OS roles (his ask 2026-12-08, androidx wear material3 tokens): tracks,
//! circles and the pill Wear's `SurfaceContainer` (tone 20 on black: our nearest is
//! `surface_container_highest`), filled parts `primary` (progress indicator), every icon
//! `primary` (tonal icon button), words `on_surface`; the picked place `primary` with an
//! `on_primary` icon, gliding with the ring (his call 2026-12-08, "after all": a plain
//! circle and Wear's selected `primary_container` were both tried and dropped).
//! Lives in Files until a second app wants it (his pick). Step 1: drawn still, a click
//! picks; motion, the wheel and drops are plan steps 2-3.

use std::sync::{Arc, Mutex, OnceLock};

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, LineHeight, Shaping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{Fill, Frame, Path, Stroke, Text, fill::Rule, path::Arc as Curve, stroke::LineCap};
use iced::{Color, Element, Event, Font, Length, Pixels, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, window};
use mp_ui::colours::Colours;
use mp_ui::icon::{Outline, outline};
use mp_ui::motion::{EFFECTS, SPATIAL, Tween};
use mp_ui::paint::mix;
use mp_ui::pic;
use mp_ui::scroll;
use mp_ui::style::{HOVER, LINE_TIGHT, PRESS};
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
/// The loading ring on the place being loaded (his picks 2026-12-08, the test page's): it
/// fills in `LOAD` seconds (ease-out), holds `HOLD`, goes in `BACK`; the icon drops into its
/// gap and the circle shrinks away over `DROP`. Files loads near at once: this is for looks.
const LOAD: f32 = 1.0;
const HOLD: f32 = 0.15;
const BACK: f32 = 0.3;
const DROP: f32 = 0.15;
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

/// A spot on the ring as the watch has it: [x, y, outer radius, ring middle, ring width, gap
/// middle (degrees), gap half, the icon in the gap, its drop, the number's cap, its lift].
type Raw = [f32; 11];
const GA: Raw = [187.43, -32.56, 98.8, 86.46, 24.68, 91.4, 43.2, 51.0, 69.6, 31.0, -5.9];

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
/// A spot's loading ring: its middle radius and width, its gap's middle and half (degrees),
/// the icon's size in the gap and its drop, the number's cap height and its lift.
const RING_MID: usize = 3;
const RING_WIDE: usize = 4;
const GAP: usize = 5;
const GAP_HALF: usize = 6;
const ICON_GAP: usize = 7;
const ICON_DROP: usize = 8;
const NUM_CAP: usize = 9;
const NUM_LIFT: usize = 10;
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
    let (sb, bb, ga, gb, gc) = (turned(sb), turned(bb), turned(GA), turned(GB), turned(GC));
    let spots = [polar(sb, 0.0), polar(sb, 1.0), polar(bb, 1.0), polar(ga, 1.0), polar(gb, 1.0), polar(gc, 1.0), polar(gc, 0.0)];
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
    let (sb, ga, gc) = (turned(small_button()), turned(GA), turned(GC));
    let (h, y) = (144.1 * INNER, ga[1]);
    let r = h / 2.0;
    let left = -121.46 - 339.7 * INNER / 2.0;
    let above = (y - r) - (sb[1] + sb[2] * INNER);
    let below = (gc[1] - gc[2] * INNER) - (y + r);
    let gap = (above + below) / 2.0;
    let right = ga[0] - ((gap + r + ga[2] * INNER).powi(2) - (ga[1] - y).powi(2)).sqrt() + r;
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
/// it was), the four edge `gauges`, the pill's words; `on_pick` on a place's
/// release.
pub fn face<'a, M>(places: Vec<Mark>, picked: Option<usize>, gauges: [Gauge; 4], pill: String, c: Colours, on_pick: impl Fn(usize) -> M + 'a) -> Face<'a, M> {
    Face { places, picked, gauges, pill, c, on_pick: Box::new(on_pick) }
}

struct State {
    /// The last frame's time (a redraw's), what every spring is read at.
    now: Instant,
    /// The place at 3 o'clock, counted on round the ring (never wrapped), on its spring; `aim`
    /// where it goes, `origin` where it opened (the edge sits there as on the watch).
    ring: Tween,
    aim: f32,
    origin: f32,
    /// The edge's own turn in degrees (the wheel over it), on its spring, and where it goes.
    turn: Tween,
    turn_aim: f32,
    /// The wheel's part notches (a touchpad's small moves).
    carry: f32,
    /// The place pressed, opened if let go on it.
    held: Option<usize>,
    /// Each place's hover / press layer, eased.
    layers: Vec<Tween>,
    /// Each edge arc's grow, 0 at rest to 1.
    grow: [Tween; 4],
    /// The arc under the pointer, the one grown, the pointer's last spot and time, and
    /// whether it moved slowly there.
    cand: Option<usize>,
    hot: Option<usize>,
    last: Option<(Point, Instant)>,
    slow: bool,
    /// The place loading and when it started.
    load: Option<(usize, Instant)>,
}

/// Where the loading ring is on place `i` at `now`: the drop (icon down, circle gone), the
/// fill, and how much shows (fading at the end). None: not loading.
fn loading(load: Option<(usize, Instant)>, i: usize, now: Instant) -> Option<(f32, f32, f32)> {
    let (p, t0) = load?;
    let e = now.saturating_duration_since(t0).as_secs_f32();
    (p == i && e < LOAD + HOLD + BACK).then(|| {
        let back = ((e - LOAD - HOLD) / BACK).clamp(0.0, 1.0);
        let fill = 1.0 - (1.0 - (e / LOAD).clamp(0.0, 1.0)).powi(3);
        ((e / DROP).clamp(0.0, 1.0) * (1.0 - back), fill, 1.0 - back)
    })
}

/// `i` round a ring of `n`.
fn wrap(i: f32, n: usize) -> usize {
    (i.round() as i64).rem_euclid(n.max(1) as i64) as usize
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
        let ic = kept_outline(edge_icons()[n]);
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

impl<M: Clone> Widget<M, Theme, Renderer> for Face<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let at = self.picked.unwrap_or(0) as f32;
        let (now, rest) = (Instant::now(), Tween::new(0.0, EFFECTS));
        tree::State::new(State {
            now,
            ring: Tween::new(at, SPATIAL),
            aim: at,
            origin: at,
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
            load: None,
        })
    }

    /// A new pick from outside the face (a click's own, Back, a pin, a folder in another
    /// place): the ring turns the shortest way round to it and its loading ring starts. The
    /// redraw that follows the view keeps it moving (`update`).
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        let n = self.places.len();
        if let Some(p) = self.picked.filter(|p| n > 0 && *p != wrap(s.aim, n)) {
            let mut d = (p as f32 - s.aim).rem_euclid(n as f32);
            if d > n as f32 / 2.0 {
                d -= n as f32;
            }
            let now = Instant::now();
            s.aim += d;
            s.ring.go(s.aim, now);
            s.load = Some((p, now));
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
        let rot = (ring - s.origin) * EDGE_STEP + s.turn.value(now);
        let place = from_middle.and_then(|v| self.under(ring, v, scale));
        let n = self.places.len();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if place.is_some() => {
                s.held = place;
                shell.capture_event();
            }
            // A place opens on its release, so a hold can lift a pin first (plan step 3).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(i) = s.held.take().filter(|i| place == Some(*i)) {
                    shell.publish((self.on_pick)(i));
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
            // Over the edge band only the edge turns; elsewhere a place a notch (the edge
            // turning along), the place at 3 o'clock opened at once.
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if dots.is_some() => {
                let steps = scroll::steps(&mut s.carry, *delta) as f32;
                if steps != 0.0 {
                    if dots.is_some_and(|q| q.x.hypot(q.y) >= IN_EDGE - WIDE / 2.0) {
                        s.turn_aim -= EDGE_STEP * steps;
                        s.turn.go(s.turn_aim, now);
                    } else if n > 0 {
                        s.aim -= steps;
                        s.ring.go(s.aim, now);
                        let p = wrap(s.aim, n);
                        s.load = Some((p, now));
                        shell.publish((self.on_pick)(p));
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
        if s.load.is_some_and(|(p, _)| loading(s.load, p, now).is_none()) {
            s.load = None;
        }
        // Nothing ticks at rest: a redraw only while a spring moves or the ring loads, or
        // when a resting pointer's wait for a grow runs out.
        if s.load.is_some() || s.ring.moving(now) || s.turn.moving(now) || s.grow.iter().chain(&s.layers).any(|t| t.moving(now)) {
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
        // The edge turns half a place's step with the ring, plus its own wheel turn.
        let rot = (ring - st.origin) * EDGE_STEP + st.turn.value(now);
        for (n, g) in st.grow.iter().enumerate() {
            self.edge(&mut f, o, s, n, 1.0 + GROW * g.value(now), rot);
        }
        // The pill: the history icon then the words, one size for every value: the widest
        // the format can write fits inside the pads (his ask 2026-12-08).
        let p = pill();
        f.fill(&Path::rounded_rectangle(px(Point::new(p.left, p.y - p.r)), Size::new((p.right - p.left) * s, 2.0 * p.r * s), (p.r * s).into()), c.surface_container_highest);
        let hist = kept_outline(pic!("bx-history"));
        let icon_per_cap = 28.0 / 22.0 * hist.ink.width / hist.ink.width.max(hist.ink.height);
        let tall = ((p.right - p.left - 2.0 * p.pad) / (icon_per_cap + 0.5 + widest_age())).min(p.cap);
        let z = tall / cap_ratio();
        let m = measure(&self.pill);
        let (iw, tw) = (tall * icon_per_cap, m.ink_wide * z / 100.0);
        let x0 = (p.left + p.right) / 2.0 - (iw + tall / 2.0 + tw) / 2.0;
        icon(&mut f, &hist, px(Point::new(x0 + iw / 2.0, p.y)), 0.0, tall * 28.0 / 22.0 * s, c.primary);
        let (capr, top) = cap();
        let ink_x = x0 + iw + tall / 2.0;
        f.fill_text(words_at(&self.pill, px(Point::new(ink_x - m.ink_left * z / 100.0, p.y - (top + capr / 2.0) * z)), z * s, c.on_surface));
        // The places: every spot wears its circle, the picked one's accent gliding with the
        // ring, with Material's hover / press layer of its icon's colour. The one loading: its ring
        // round it (the track, then `primary` filling from the gap's end), its circle
        // shrinking away, its icon dropping into the gap, the share in its middle.
        let (capr, top) = cap();
        for (i, m, r, at_c) in self.shown(ring) {
            let spot = at(at_c);
            let (drop, fill, show) = loading(st.load, i, now).unwrap_or_default();
            let line = Stroke::default().with_width(spot[RING_WIDE] * s).with_line_cap(LineCap::Round);
            let (g0, span) = (spot[GAP] + spot[GAP_HALF], 360.0 - 2.0 * spot[GAP_HALF]);
            if show > 0.0 {
                f.stroke(&arc(px(m), spot[RING_MID] * s, g0, g0 + span), line.with_color(c.surface_container_highest.scale_alpha(show)));
                if fill > 0.005 {
                    f.stroke(&arc(px(m), spot[RING_MID] * s, g0, g0 + span * fill), line.with_color(c.primary.scale_alpha(show)));
                }
            }
            let accent = if self.picked.is_some() { (1.0 - (at_c - 3.0).abs()).max(0.0) } else { 0.0 };
            let ink = mix(c.primary, c.on_primary, accent);
            let layer = st.layers.get(i).map_or(0.0, |l| l.value(now));
            f.fill(&Path::circle(px(m), r * (1.0 - drop) * s), mix(mix(c.surface_container_highest, c.primary, accent), ink, layer));
            let size = ICON_REST * r + (spot[ICON_GAP] - ICON_REST * r) * drop;
            let at_icon = px(Point::new(m.x, m.y + spot[ICON_DROP] * drop));
            match self.places[i] {
                Mark::Picture(data) => icon(&mut f, &kept_outline(data), at_icon, 0.0, size * s, ink),
                Mark::Letter(ch) => {
                    let z = size * LETTER / cap_ratio();
                    let lm = measure(&ch.to_string());
                    let adv = lm.letters.first().map_or(0.0, |l| l.2) * z / 100.0;
                    letter(&mut f, &ch.to_string(), at_icon, 0.0, z * s, adv * s, ink);
                }
            }
            if show > 0.0 {
                // Centred by advance, not ink: a hundred values a second, each ink a picture.
                let words = format!("{}%", (fill * 100.0).round());
                let z = spot[NUM_CAP] / cap_ratio();
                let wide = words::width_in(&words, z, FONT);
                let at = px(Point::new(m.x - wide / 2.0, m.y + spot[NUM_LIFT] - (top + capr / 2.0) * z));
                f.fill_text(words_at(&words, at, z * s, c.on_surface.scale_alpha(show.min(drop * 1.5))));
            }
        }
        renderer.with_translation(Vector::new(b.x, b.y), |r| r.draw_geometry(f.into_geometry()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<State>();
        let ring = st.ring.value(st.now);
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
    fn the_load_drops_fills_holds_and_goes() {
        let t0 = Instant::now();
        let at = |s: f32| loading(Some((2, t0)), 2, t0 + std::time::Duration::from_secs_f32(s));
        assert_eq!(at(0.0), Some((0.0, 0.0, 1.0)));
        let (drop, fill, show) = at(LOAD + HOLD / 2.0).expect("loading");
        assert!(drop == 1.0 && fill == 1.0 && show == 1.0);
        assert!(at(LOAD + HOLD + BACK).is_none());
        assert!(loading(Some((2, t0)), 3, t0).is_none());
    }

    #[test]
    fn the_ring_wraps_both_ways() {
        assert_eq!(wrap(-1.0, 5), 4);
        assert_eq!(wrap(7.0, 5), 2);
    }

    #[test]
    fn the_smallest_face_is_186() {
        assert_eq!(least_width(), 186.0);
    }
}
