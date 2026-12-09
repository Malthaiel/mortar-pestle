//! The watch face (Side List Look plan, his pick 2026-12-08 over the music panel's
//! joined-button stack), since the Revolver Face plan (his ask 2026-12-08) a revolver's
//! bullet wheel: an app's less-common tools in six chambers on the six-bump shape of
//! Google's home-screen shortcut widget (his photo, `~/6vlzizcbwksf1.png`), three dots in
//! the middle, the wheel turning the cylinder a chamber a notch; round the edge four arcs
//! with live numbers, bending along the bumps and dips. The File Explorer's side column
//! and the browser's tab card. The edge's numbers are measured off his screenshot of
//! Google's Pixel Watch face video (1920 x 1080) in that picture's dots, the face's middle
//! at 0,0, then his tweaks (the test page: the Citadel's
//! `.trash/side-list-ideas-2026-12-07/watch.html`); the cylinder's off his widget photo.
//! Angles: 0 at 3 o'clock, clockwise (the screen's y runs down). The edge is drawn as paths
//! on a canvas, so it stays sharp at any size and turn; the cylinder as a dot picture by
//! `solid`, the corner camera's 3D kit, the one painter it keeps for the reload play.
//! Colours are Google's Wear OS roles (his ask 2026-12-08, androidx wear material3
//! tokens): tracks and chambers Wear's `SurfaceContainer` (our nearest
//! `surface_container_highest`), filled parts and every icon `primary`, words `on_surface`;
//! a tool switched on `primary` with an `on_primary` icon, one out of reach
//! `Colours::greyed`. The cylinder is the camera's body, `primary`, its dots `on_primary`
//! (his ask 2026-12-08: "make the cartrage pink accent color like the camera").
//!
//! The middle dots are a button: the reload play (Revolver Face step 2: the gun,
//! `revolver`, fades in round the wheel, holds, fades out, the edge arcs fading the other
//! way). The gun reaches past the face, so it is drawn on an overlay over the window,
//! the column's width, taking no pointer; while it shows, that overlay paints the cylinder
//! too, through the same `paint`, on the same whole dots.

use std::sync::{Arc, Mutex, OnceLock};

use crate::colours::Colours;
use crate::icon::{Outline, outline};
use crate::motion::{EFFECTS, EFFECTS_SLOW, SPATIAL, Tween};
use crate::paint::mix;
use crate::revolver;
use crate::scroll;
use crate::solid::{self, P, Pose};
use crate::style::{HOVER, LINE_TIGHT, PRESS};
use crate::words;
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::text::{Alignment, LineHeight, Shaping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{Fill, Frame, Path, Stroke, Text, fill::Rule, stroke::LineCap};
use iced::{Color, Element, Event, Font, Length, Pixels, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, window};
use tiny_skia::{Pixmap, Transform};

/// Rubik Medium with no added letter room, as the test page draws it.
const FONT: Font = Font { weight: crate::style::WEIGHT, ..crate::FONT };

/// His asks 2026-12-08: the edge arcs, their words and icons 25% over the watch's (`OUTER`),
/// then 40% thicker again growing outward (`THICK`).
const OUTER: f32 = 1.25;
const THICK: f32 = 1.4;
/// The watch's edge ring: its middle and width.
const WATCH_RING: f32 = 328.9;
const WATCH_WIDE: f32 = 21.51;
/// The edge arcs' width; `E` the face's outer edge (where the arcs' outer edge reaches at
/// a bump).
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
/// A tool icon's ink (its longer side) against its chamber's radius: Google's widget (his
/// photo: 60 of 88; the watch's big button's 85 of 81.91 before the revolver).
const ICON_REST: f32 = 60.0 / 88.0;
/// An edge arc under the pointer grows by `GROW` (his ask), but only once the pointer moves
/// slower than `SLOW` pixels a millisecond over it or has rested `STILL` (a fast pass grows
/// nothing; a set wait felt too long twice); once grown it stays while the pointer is on it.
const GROW: f32 = 0.25;
const SLOW: f32 = 0.35;
const STILL: std::time::Duration = std::time::Duration::from_millis(60);
/// The edge's turn per wheel notch, and per chamber the cylinder turns (half a chamber's
/// step: the arcs slide along the waves, his pick "keep their turn").
const EDGE_STEP: f32 = 30.0;
/// The chambers and the turn from one to the next.
const CHAMBERS: usize = 6;
const STEP: f32 = 360.0 / CHAMBERS as f32;

/// Google's widget, in a chamber's radius (his photo at 1344 wide: circles 88, their
/// middles 198 from the widget's, the outline fitted to 1 dot: each circle grown by 34.75,
/// the dips between round at 142): `RING` from the middle, `GROWN` a bump's radius round
/// its chamber's middle, `DIP` the dips' radius; the middle dots' radius and spacing.
const RING: f32 = 198.0 / 88.0;
const GROWN: f32 = 122.75 / 88.0;
const DIP: f32 = 142.0 / 88.0;
const DOT: f32 = 7.0 / 88.0;
const DOT_STEP: f32 = 23.0 / 88.0;
/// The middle's button, and the gun's recoil plate over it, round to a chamber's radius.
const PLATE: f32 = 1.0;
/// The play (step 2): from the click till the gun fades out again.
const HOLD: std::time::Duration = std::time::Duration::from_secs(2);
/// The cylinder's outline to the edge arcs' inner edge, at a bump (face dots): the old
/// spots' gap to the arcs.
const GAP: f32 = 39.0;
/// A chamber's radius (face dots): a bump, the gap and the arcs fill the face.
const CR: f32 = (E - WIDE - GAP) / (RING + GROWN);

/// The narrowest side column: the face at the page's small copy.
pub fn least_width() -> f32 {
    (2.0 * E * SMALLEST).ceil()
}

/// How far the cylinder's outline pushed out `d` reaches at `a` degrees of the cylinder
/// (face dots): a bump's circle round each chamber (at -90 and every 60 on), the round dip
/// between two. Pushed out, the bumps grow by `d` and the dips tighten by it.
fn reach(a: f32, d: f32) -> f32 {
    // Folded onto 0 (a dip's middle) to 30 (a bump's).
    let t = a.rem_euclid(STEP);
    let t = if t > STEP / 2.0 { STEP - t } else { t };
    let (r, g, rho) = (RING * CR, GROWN * CR + d, DIP * CR - d);
    let half = (STEP / 2.0).to_radians();
    let c = (r * half.cos(), r * half.sin());
    // The dip's circle on the 0 line, touching both bumps' circles.
    let f = c.0 + ((g + rho).powi(2) - c.1 * c.1).sqrt();
    let l = (f - c.0).hypot(c.1);
    let touch = (c.1 - g * c.1 / l).atan2(c.0 + g * (f - c.0) / l);
    let (sin, cos) = t.to_radians().sin_cos();
    if t.to_radians() <= touch {
        let b = cos * f;
        b - (b * b - (f * f - rho * rho)).max(0.0).sqrt()
    } else {
        let b = cos * c.0 + sin * c.1;
        b + (b * b - (r * r - g * g)).max(0.0).sqrt()
    }
}

/// The point at `a` degrees on the outline pushed out `d`, the cylinder turned `cyl`.
fn on_wave(o: Point, s: f32, d: f32, cyl: f32, a: f32) -> Point {
    out(o, reach(a - cyl, d) * s, a)
}

/// The angle `len` face dots on from `a` along the outline pushed out `d`, `way` round
/// (1 clockwise; a negative `len` goes back).
fn along(a: f32, len: f32, d: f32, cyl: f32, way: f32) -> f32 {
    const DA: f32 = 0.25;
    let dir = way * len.signum();
    let (mut a, mut left) = (a, len.abs());
    let p = |a: f32| on_wave(Point::ORIGIN, 1.0, d, cyl, a);
    while left > 0.0 {
        let step = p(a).distance(p(a + dir * DA));
        if step >= left {
            return a + dir * DA * left / step;
        }
        (a, left) = (a + dir * DA, left - step);
    }
    a
}

/// The outline's direction at `a` (degrees, the way of growing angles).
fn heading(a: f32, d: f32, cyl: f32) -> f32 {
    let (p, q) = (on_wave(Point::ORIGIN, 1.0, d, cyl, a - 0.25), on_wave(Point::ORIGIN, 1.0, d, cyl, a + 0.25));
    (q.y - p.y).atan2(q.x - p.x).to_degrees()
}

/// The outline pushed out `d` from `a0` to `a1` degrees, as a line on the picture.
fn wave(o: Point, s: f32, d: f32, cyl: f32, a0: f32, a1: f32) -> Path {
    let n = (((a1 - a0).abs() * 2.0).ceil() as usize).max(1);
    Path::new(|b| {
        for k in 0..=n {
            let p = on_wave(o, s, d, cyl, a0 + (a1 - a0) * k as f32 / n as f32);
            if k == 0 { b.move_to(p) } else { b.line_to(p) }
        }
    })
}

/// The edge arcs' outer edge's distance from the middle at `a` degrees on the picture.
fn rim(a: f32, cyl: f32) -> f32 {
    reach(a - cyl, GAP + WIDE)
}

/// A tool in a chamber: its picture, whether it is switched on (accent), what a press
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

pub struct Face<M> {
    tools: Vec<Tool<M>>,
    gauges: [Gauge; 4],
    c: Colours,
}

/// The face with `tools` in its chambers (in order, counter-clockwise from the top), the
/// four edge `gauges` (top, right, bottom, left). A tool sends its message on a release
/// over it.
pub fn face<M>(tools: Vec<Tool<M>>, gauges: [Gauge; 4], c: Colours) -> Face<M> {
    Face { tools, gauges, c }
}

struct State {
    /// The last frame's time (a redraw's), what every spring is read at.
    now: Instant,
    /// The tool at the top chamber, counted on round (never wrapped), on its spring; `aim`
    /// where it goes. The cylinder turns a chamber a tool, the edge half that.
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
    /// The cylinder's dot picture, its key, and its icons made at their sizes and colours.
    picture: Option<Arc<[u32]>>,
    drawn: u64,
    icons: Vec<((usize, u32, [u8; 4]), Pixmap)>,
    /// The middle dots' hover / press layer, and the dots pressed.
    dots: Tween,
    held_dots: bool,
    /// The play from its start, and the gun's fade (0 gone, 1 shown).
    play: Option<Instant>,
    fade: Tween,
    /// The gun's dot picture where it goes on the window, and its key; the gun alone, kept
    /// painted while its place and size hold, and its key. Both let go when the play ends.
    gun: Option<(Rectangle, Arc<[u32]>)>,
    gun_drawn: u64,
    body: Option<(u64, Pixmap)>,
}

/// The edge arc at `q` (face dots from the middle), the edge turned `rot`, the cylinder
/// `cyl`: from a ring's width inside the arcs outward, and between an arc's two ends.
fn edge_at(q: Vector, rot: f32, cyl: f32) -> Option<usize> {
    if !in_band(q, cyl) || q.x.hypot(q.y) > E + WIDE {
        return None;
    }
    let a = (q.y.atan2(q.x).to_degrees() - rot).rem_euclid(360.0);
    EDGES.iter().position(|(far, free, _)| a >= far.min(*free) && a <= far.max(*free))
}

/// `q` (face dots) in the edge band: from a ring's width inside the arcs outward.
fn in_band(q: Vector, cyl: f32) -> bool {
    q.x.hypot(q.y) >= rim(q.y.atan2(q.x).to_degrees(), cyl) - WIDE - WIDE / 2.0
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

/// What fills each chamber (`CHAMBERS` of them, turned by `ring`): its angle and its tools
/// with their share (a chamber passing the bottom while there are more tools than chambers
/// holds the one going and the one coming, their shares adding to 1); none: an empty one.
fn chambers(n: usize, ring: f32) -> Vec<(f32, Vec<(usize, f32)>)> {
    let angle = |u: f32| -90.0 - STEP * u;
    if n <= CHAMBERS {
        return (0..CHAMBERS).map(|j| (angle(j as f32 - ring), if j < n { vec![(j, 1.0)] } else { Vec::new() })).collect();
    }
    let (b, fr) = (ring.floor(), ring - ring.floor());
    let at = |i: f32| (i.rem_euclid(n as f32)) as usize;
    let mut all: Vec<_> = (-1..=3).map(|k| b + k as f32).map(|i| (angle(i - ring), vec![(at(i), 1.0)])).collect();
    all.push((angle(b - 2.0 - ring), vec![(at(b - 2.0), 1.0 - fr), (at(b + 4.0), fr)]));
    all
}

/// The cylinder's turn in degrees for the tool `ring` at the top.
fn cyl(ring: f32) -> f32 {
    STEP * ring
}

impl<M> Face<M> {
    /// The tool under `p` (relative to the face's middle, in pixels) at `scale`: its
    /// chamber's main tool.
    fn under(&self, ring: f32, p: Vector, scale: f32) -> Option<usize> {
        let q = Point::new(p.x / scale, p.y / scale);
        chambers(self.tools.len(), ring).into_iter().find(|(a, _)| out(Point::ORIGIN, RING * CR, *a).distance(q) <= CR).and_then(|(_, ts)| ts.into_iter().find(|(_, w)| *w >= 0.5).map(|(i, _)| i))
    }

    /// A tool's chamber face and icon colours.
    fn colours(&self, i: usize) -> (Color, Color) {
        let (c, t) = (&self.c, &self.tools[i]);
        match (t.on.is_some(), t.lit) {
            (false, _) => c.greyed(),
            (true, true) => (c.primary, c.on_primary),
            (true, false) => (c.surface_container_highest, c.primary),
        }
    }

    /// The cylinder: its six-bump body, the chambers with their tools' icons and hover
    /// layers, the middle dots on their hover layer; drawn in the face's units (its middle
    /// at 0, `E` to its edge) through `at`, `s` dots a unit. The one painter of the
    /// cylinder, the face's own picture and the gun's alike.
    fn paint(&self, px: &mut Pixmap, st: &mut State, ring: f32, at: Transform, s: f32) {
        let (c, now) = (&self.c, st.now);
        let turn = cyl(ring);
        let body: Vec<P> = (0..720).map(|k| k as f32 * 0.5).map(|a| out(Point::ORIGIN, reach(a - turn, 0.0), a)).map(|p| (p.x, p.y)).collect();
        solid::fill(px, [body.as_slice()], c.primary, at);
        for (a, tools) in chambers(self.tools.len(), ring) {
            let m = out(Point::ORIGIN, RING * CR, a);
            let face = match tools.as_slice() {
                [] => c.surface_container_low,
                ts => ts.iter().fold(Color::TRANSPARENT, |acc, &(i, k)| {
                    let (face, ink) = self.colours(i);
                    let layer = st.layers.get(i).map_or(0.0, |l| l.value(now));
                    let f = mix(face, ink, layer);
                    Color { r: acc.r + f.r * k, g: acc.g + f.g * k, b: acc.b + f.b * k, a: acc.a + f.a * k }
                }),
            };
            solid::fill(px, [solid::circle((m.x, m.y), CR).as_slice()], face, at);
            for &(i, k) in &tools {
                let ink = ICON_REST * CR * s * k;
                if ink >= 1.0 {
                    let (_, colour) = self.colours(i);
                    if let Some((pm, shift)) = icon_picture(&mut st.icons, self.tools[i].mark, ink, colour) {
                        solid::picture(px, &pm, at, (m.x + shift.0 / s, m.y + shift.1 / s), s, 0.0, 1.0);
                    }
                }
            }
        }
        let layer = st.dots.value(now);
        if layer > 0.0 {
            solid::fill(px, [solid::circle((0.0, 0.0), PLATE * CR).as_slice()], mix(c.primary, c.on_primary, layer), at);
        }
        for k in [-1.0, 0.0, 1.0] {
            solid::fill(px, [solid::circle((k * DOT_STEP * CR, 0.0), DOT * CR).as_slice()], c.on_primary, at);
        }
    }

    /// The cylinder `w` square, as the window's dots.
    fn picture(&self, st: &mut State, ring: f32, w: u32) -> Arc<[u32]> {
        let Some(mut px) = Pixmap::new(w, w) else { return Arc::from(Vec::new()) };
        let (s, half) = (w as f32 / (2.0 * E), w as f32 / 2.0);
        self.paint(&mut px, st, ring, Transform::from_row(s, 0.0, 0.0, s, half, half), s);
        solid::pixels(&px)
    }

    /// The gun round the cylinder, the face at `b`, as far as `area` (the window) lets it
    /// go, the column's width: where it goes on the window (whole dots) and its dots;
    /// painted again only when it changed.
    fn gun(&self, st: &mut State, b: Rectangle, area: Rectangle) -> Option<(Rectangle, Arc<[u32]>)> {
        let w = b.width.round().max(1.0);
        let (fx, fy) = (b.x.round(), b.y.round());
        let s = w / (2.0 * E);
        // A mm of the gun: the wheel's bumps reach the model's cylinder's round.
        let k = s * (RING + GROWN) * CR / revolver::radius();
        let middle = (fx + w / 2.0, fy + w / 2.0);
        let [_, t, _, bottom] = revolver::room(&Pose::new(revolver::sights(), k, middle));
        let (l, r) = (fx, fx + w);
        let t = t.min(fy).max(area.y).floor();
        let bottom = bottom.max(fy + w).min(area.y + area.height).ceil();
        let at = Rectangle::new(Point::new(l, t), Size::new(r - l, (bottom - t).max(1.0)));
        let fade = st.fade.value(st.now);
        let c = &self.c;
        let o = (middle.0 - l, middle.1 - t);
        let pose = Pose::new(revolver::sights(), k, o);
        // The gun alone, painted only when its place, size or colours change (a paint takes
        // ~17 ms at the browser's column, too long for every picture of the fade).
        let tones = [c.on_primary_container, c.primary, c.inverse_primary, c.primary_container, c.on_primary, c.on_primary_fixed].map(|c| c.into_rgba8());
        let body = solid::hash((tones, [at.width, at.height, k, o.0, o.1].map(f32::to_bits)));
        if st.body.as_ref().is_none_or(|(key, _)| *key != body) {
            st.body = revolver::paint(&pose, (at.width as u32, at.height as u32), c).map(|px| (body, px));
        }
        let key = solid::hash((st.drawn, body, fade.to_bits(), [at.x, at.y].map(f32::to_bits)));
        if key != st.gun_drawn || st.gun.is_none() {
            let mut px = Pixmap::new(at.width as u32, at.height as u32)?;
            let ring = st.ring.value(st.now);
            let plate = PLATE * revolver::radius() / (RING + GROWN);
            let (_, gun) = st.body.take()?;
            revolver::draw(&mut px, &gun, &pose, fade, c, plate, |px| self.paint(px, st, ring, Transform::from_row(s, 0.0, 0.0, s, o.0, o.1), s));
            st.body = Some((body, gun));
            st.gun_drawn = key;
            st.gun = Some((at, solid::pixels(&px)));
        }
        st.gun.clone()
    }

    /// An edge arc (`EDGES[n]`) at size `k` (1 at rest), the whole edge turned `turn`, the
    /// cylinder `cyl`, `seen` of it shown: its icon, then its words, then its track and share, laid along the
    /// cylinder's outline pushed out (the outer edge where it stands at rest).
    fn edge(&self, f: &mut Frame, o: Point, s: f32, n: usize, k: f32, (turn, cyl, seen): (f32, f32, f32)) {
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
        // Faded out while the gun shows.
        let (face, ink, pic, fill) = (face.scale_alpha(seen), ink.scale_alpha(seen), pic.scale_alpha(seen), self.c.primary.scale_alpha(seen));
        let w = WIDE * k;
        let d = GAP + WIDE - w / 2.0;
        // A part read along the outline turns with it, upright for the reading way.
        let upright = |a: f32| heading(a, d, cyl) + if way < 0.0 { 180.0 } else { 0.0 };
        let ic = kept_outline(g.mark);
        let size = LAB_ICON * k;
        let iw = ic.ink.width * size / ic.ink.width.max(ic.ink.height);
        let ac = along(far, iw / 2.0, d, cyl, way);
        icon(f, &ic, on_wave(o, s, d, cyl, ac), upright(ac), size * s, pic);
        // The words along the outline, their capitals centred on it, read the arc's way.
        let cap = LAB_CAP * k;
        let z = cap / cap_ratio();
        let m = measure(&g.words);
        let db = d - way * cap / 2.0;
        let start = along(far, iw + LAB_GAP_ICON * k, db, cyl, way);
        let from = along(start, -m.ink_left * z / 100.0, db, cyl, way);
        for (ch, x, adv) in &m.letters {
            let a = along(from, (x + adv / 2.0) * z / 100.0, db, cyl, way);
            letter(f, ch, on_wave(o, s, d, cyl, a), upright(a), z * s, adv * z / 100.0 * s, ink);
        }
        let end = along(start, m.ink_wide * z / 100.0, db, cyl, way);
        let p0 = along(end, LAB_GAP_ARC * k + w / 2.0, d, cyl, way);
        let p1 = along(free, w / 2.0, d, cyl, -way);
        let line = Stroke::default().with_width(w * s).with_line_cap(LineCap::Round);
        f.stroke(&wave(o, s, d, cyl, p0, p1), line.with_color(face));
        if let Some(v) = g.share {
            f.stroke(&wave(o, s, d, cyl, p0, p0 + (p1 - p0) * v.clamp(0.01, 1.0)), line.with_color(fill));
        }
    }
}

/// `data` as a dot picture whose ink's longer side is `ink` dots, in `colour`, kept made;
/// and the shift from the chamber's middle to the picture's, so the ink is centred.
fn icon_picture(kept: &mut Vec<((usize, u32, [u8; 4]), Pixmap)>, data: &'static [u8], ink: f32, colour: Color) -> Option<(Pixmap, P)> {
    let o = kept_outline(data);
    let long = o.ink.width.max(o.ink.height).max(0.001);
    // Boxicons are drawn on a 24 square.
    let size = (ink * 24.0 / long).round().max(1.0) as u32;
    let k = size as f32 / 24.0;
    let shift = ((12.0 - o.ink.center_x()) * k, (12.0 - o.ink.center_y()) * k);
    let key = (data.as_ptr() as usize, size, colour.into_rgba8());
    if let Some((_, pm)) = kept.iter().find(|(k, _)| *k == key) {
        return Some((pm.clone(), shift));
    }
    let pm = solid::raster(data, size, colour)?;
    if kept.len() >= 64 {
        kept.clear();
    }
    kept.push((key, pm.clone()));
    Some((pm, shift))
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
            ring: Tween::new(0.0, SPATIAL),
            aim: 0.0,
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
            picture: None,
            drawn: 0,
            icons: Vec::new(),
            dots: rest,
            held_dots: false,
            play: None,
            fade: Tween::new(0.0, EFFECTS_SLOW),
            gun: None,
            gun_drawn: 0,
            body: None,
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
        let at = from_middle.map(|v| v * (1.0 / scale));
        let ring = s.ring.value(now);
        let rot = ring * EDGE_STEP + s.turn.value(now);
        // Only a tool in reach takes the pointer, and none while the gun shows.
        let place = from_middle.filter(|_| s.play.is_none()).and_then(|v| self.under(ring, v, scale)).filter(|i| self.tools[*i].on.is_some());
        let dots = at.is_some_and(on_dots);
        let n = self.tools.len();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if place.is_some() || dots => {
                (s.held, s.held_dots) = (place, place.is_none());
                shell.capture_event();
            }
            // A tool runs on its release over it (Material's buttons); the dots (re)start
            // the play.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if std::mem::take(&mut s.held_dots) && dots {
                    s.play = Some(now);
                    s.fade.go(1.0, now);
                    shell.capture_event();
                }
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
            // Over the edge band only the edge turns; elsewhere the cylinder a chamber a
            // notch (the edge turning along), running none.
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if at.is_some() => {
                let steps = scroll::steps(&mut s.carry, *delta) as f32;
                if steps != 0.0 {
                    if at.is_some_and(|q| in_band(q, cyl(ring))) {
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
        s.cand = at.and_then(|q| edge_at(q, rot, cyl(ring)));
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
        s.dots.go(
            if dots && s.held_dots {
                PRESS
            } else if dots {
                HOVER
            } else {
                0.0
            },
            now,
        );
        // The play: the gun fades in, holds, fades out, and the play ends.
        if let Some(start) = s.play
            && now.saturating_duration_since(start) >= HOLD
        {
            s.fade.go(0.0, now);
            if !s.fade.moving(now) {
                (s.play, s.gun, s.body) = (None, None, None);
            }
        }
        // The cylinder's picture, painted again only when something on it changed.
        let w = b.width.round().max(1.0) as u32;
        let ring = s.ring.value(now);
        let layers: Vec<u32> = s.layers.iter().map(|l| l.value(now).to_bits()).collect();
        let tools: Vec<(usize, bool, bool)> = self.tools.iter().map(|t| (t.mark.as_ptr() as usize, t.lit, t.on.is_some())).collect();
        let c = &self.c;
        let key = solid::hash((ring.to_bits(), s.dots.value(now).to_bits(), layers, tools, w, [c.primary, c.on_primary, c.surface_container_low, c.surface_container_highest, c.on_surface].map(|c| c.into_rgba8())));
        if key != s.drawn || s.picture.is_none() {
            s.drawn = key;
            s.picture = Some(self.picture(s, ring, w));
        }
        // Nothing ticks at rest: a redraw only while a spring moves, or when a resting
        // pointer's wait for a grow runs out, or the gun's hold.
        if s.ring.moving(now) || s.turn.moving(now) || s.grow.iter().chain(&s.layers).chain([&s.dots, &s.fade]).any(|t| t.moving(now)) {
            shell.request_redraw();
        } else {
            if let (Some(c), Some((_, t))) = (s.cand, s.last)
                && s.hot != Some(c)
            {
                shell.request_redraw_at(t + STILL);
            }
            if let Some(start) = s.play {
                shell.request_redraw_at(start + HOLD);
            }
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<State>();
        let now = st.now;
        let ring = st.ring.value(now);
        let s = b.width / (2.0 * E);
        let o = Point::new(b.width / 2.0, b.height / 2.0);
        // While the gun shows its overlay paints the cylinder (`gun`).
        let fade = st.fade.value(now);
        if let Some(picture) = st.picture.as_ref().filter(|_| st.play.is_none() || fade == 0.0) {
            let w = b.width.round().max(1.0);
            let at = Rectangle::new(Point::new(b.x.round(), b.y.round()), Size::new(w, w));
            // Its own layer: a dot picture draws under its layer's boxes.
            renderer.with_layer(at, |r| r.draw_pixels(at, w as u32, picture.clone()));
        }
        let mut f = Frame::new(renderer, b.size());
        // The edge turns half a chamber's step with the cylinder, plus its own wheel turn.
        let rot = ring * EDGE_STEP + st.turn.value(now);
        if fade < 1.0 {
            for (n, g) in st.grow.iter().enumerate() {
                self.edge(&mut f, o, s, n, 1.0 + GROW * g.value(now), (rot, cyl(ring), 1.0 - fade));
            }
        }
        renderer.with_translation(Vector::new(b.x, b.y), |r| r.draw_geometry(f.into_geometry()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<State>();
        let ring = st.ring.value(st.now);
        let scale = b.width / (2.0 * E);
        match cursor.position_in(b).map(|p| Vector::new(p.x - b.width / 2.0, p.y - b.height / 2.0)) {
            Some(v) if on_dots(v * (1.0 / scale)) => mouse::Interaction::Pointer,
            Some(v) if st.play.is_none() && self.under(ring, v, scale).is_some_and(|i| self.tools[i].on.is_some()) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }

    /// The gun over the window while the play runs.
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, _: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let st = tree.state.downcast_mut::<State>();
        st.play?;
        let (at, picture) = self.gun(st, layout.bounds() + translation, *viewport)?;
        Some(overlay::Element::new(Box::new(Gun { at, picture })))
    }
}

/// `q` (face dots from the middle) on the middle dots' button.
fn on_dots(q: Vector) -> bool {
    q.x.hypot(q.y) <= PLATE * CR
}

/// The gun's dot picture on the window: drawn over all, taking no pointer (iced hands the
/// pointer on to what is under an overlay that shows none).
struct Gun {
    at: Rectangle,
    picture: Arc<[u32]>,
}

impl<M> overlay::Overlay<M, Theme, Renderer> for Gun {
    fn layout(&mut self, _: &Renderer, bounds: Size) -> layout::Node {
        layout::Node::new(bounds)
    }

    fn draw(&self, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, _: Layout<'_>, _: mouse::Cursor) {
        let at = self.at;
        renderer.with_layer(at, |r| r.draw_pixels(at, at.width as u32, self.picture.clone()));
    }
}

/// The widest of `all` by advance (Rubik Medium): one size for every value a slot shows.
pub fn widest(all: impl Iterator<Item = String>) -> String {
    all.max_by(|a, b| words::width_in(a, 100.0, FONT).total_cmp(&words::width_in(b, 100.0, FONT))).unwrap_or_default()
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
    fn the_outline_is_googles() {
        // A bump's top: the chamber's middle plus its grown circle; a dip's middle as fitted
        // on his photo (275 of 88 a chamber's radius).
        assert!((reach(-90.0, 0.0) - (RING + GROWN) * CR).abs() < 0.01);
        assert!((reach(0.0, 0.0) / CR - 275.0 / 88.0).abs() < 0.02, "{}", reach(0.0, 0.0) / CR);
        // The arcs' outer edge at a bump is the face's edge.
        assert!((rim(-90.0, 0.0) - E).abs() < 0.01);
        // Pushed out as far as the arcs go, the dips stay round.
        assert!(DIP * CR - GAP - WIDE > 0.0);
    }

    #[test]
    fn six_tools_fill_six_chambers() {
        let c = chambers(6, 0.0);
        assert_eq!(c.len(), 6);
        assert!((c[0].0 + 90.0).abs() < 1e-4 && c[0].1 == vec![(0, 1.0)]);
        let few = chambers(4, 0.0);
        assert!(few[4].1.is_empty() && few[5].1.is_empty());
    }

    #[test]
    fn more_tools_swap_at_the_bottom() {
        // Nine tools: six show; half a notch on, the chamber leaving the bottom holds the
        // one going and the one coming, half each.
        let c = chambers(9, 0.0);
        let shown: Vec<_> = c.iter().filter(|(_, t)| t.iter().any(|(_, w)| *w > 0.0)).collect();
        assert_eq!(shown.len(), 6);
        let half = chambers(9, 0.5);
        let pair = half.iter().find(|(_, t)| t.len() == 2).expect("a pair");
        assert_eq!(pair.1, vec![(7, 0.5), (4, 0.5)]);
        assert!((pair.0 - 60.0).abs() < 1e-3, "{}", pair.0);
    }

    #[test]
    fn an_edge_is_found_through_its_turn() {
        let q = |a: f32| {
            let r = rim(a, 0.0) - WIDE / 2.0;
            Vector::new(r * a.to_radians().cos(), r * a.to_radians().sin())
        };
        assert_eq!(edge_at(q(315.0), 0.0, 0.0), Some(0));
        assert_eq!(edge_at(q(345.0), 30.0, 0.0), Some(0));
        assert_eq!(edge_at(q(315.0), 90.0, 0.0), Some(3));
        assert_eq!(edge_at(Vector::new(0.0, 0.0), 0.0, 0.0), None);
    }

    #[test]
    fn walking_the_outline_goes_its_length() {
        let a = along(10.0, 100.0, GAP, 0.0, 1.0);
        let back = along(a, -100.0, GAP, 0.0, 1.0);
        assert!((back - 10.0).abs() < 0.05, "{back}");
        assert!(a > 10.0);
    }

    /// The cylinder drawn by its own paint into a PNG at his widget photo's size (a
    /// chamber's radius 88 dots), to lay over the photo (the camera's `photos` way).
    #[test]
    #[ignore = "MP_FACE_PHOTOS=<folder> cargo test --release -p mp-ui -p mp-shell face::tests::photos -- --ignored"]
    fn photos() {
        let dir = std::env::var("MP_FACE_PHOTOS").expect("MP_FACE_PHOTOS: a folder");
        let marks = [crate::pic!("bx-search"), crate::pic!("bx-x"), crate::pic!("bx-dino"), crate::pic!("bx-alert-circle"), crate::pic!("bx-search"), crate::pic!("bx-x")];
        let tools = marks.iter().enumerate().map(|(i, &mark)| Tool { mark, lit: i == 1, on: Some(()) }).collect();
        let gauge = || Gauge { mark: crate::pic!("bx-search"), share: Some(0.5), words: "50%".into() };
        let face = face(tools, [gauge(), gauge(), gauge(), gauge()], crate::colours::load());
        let mut tree = Widget::<(), Theme, Renderer>::state(&face);
        let st = tree.downcast_mut::<State>();
        let w = (2.0 * E * 88.0 / CR).round() as u32;
        let dots = face.picture(st, 0.0, w);
        let rgba: Vec<u8> = dots.iter().flat_map(|p| p.to_be_bytes()).collect::<Vec<_>>().chunks(4).flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
        image::save_buffer(format!("{dir}/cylinder.png"), &rgba, w, w, image::ExtendedColorType::Rgba8).expect("a PNG");
        // The gun round it, as the browser's 236 column shows it 8 under the window's top,
        // on the window's ground (the premultiplied dots laid over it).
        let ground = face.c.surface;
        let save = |name: &str, dots: &[u32], w: u32, h: u32| {
            let g = [ground.r, ground.g, ground.b].map(|v| v * 255.0);
            let rgb: Vec<u8> = dots
                .iter()
                .flat_map(|p| {
                    let [a, r, gr, b] = p.to_be_bytes();
                    let keep = 1.0 - a as f32 / 255.0;
                    [r as f32 + g[0] * keep, gr as f32 + g[1] * keep, b as f32 + g[2] * keep].map(|v| v.round().min(255.0) as u8)
                })
                .collect();
            image::save_buffer(format!("{dir}/{name}.png"), &rgb, w, h, image::ExtendedColorType::Rgb8).expect("a PNG");
        };
        st.play = Some(st.now);
        st.fade.set(1.0);
        let b = Rectangle::new(Point::new(0.0, 8.0), Size::new(236.0, 236.0));
        let (at, dots) = face.gun(st, b, Rectangle::new(Point::ORIGIN, Size::new(236.0, 900.0))).expect("the gun");
        save("gun", &dots, at.width as u32, at.height as u32);
        // The model alone, turned: its left side, and three-quarters from behind.
        for (name, m) in [("side", solid::about([0.0, 1.0, 0.0], -std::f32::consts::FRAC_PI_2)), ("turned", solid::mul(solid::about([1.0, 0.0, 0.0], 0.35), solid::about([0.0, 1.0, 0.0], -0.9)))] {
            let (w, h) = (900, 700);
            let pose = Pose::new(m, 1.8, (w as f32 / 2.0 - 120.0, h as f32 / 2.0 - 60.0));
            let px = revolver::paint(&pose, (w, h), &face.c).expect("a picture");
            save(name, &solid::pixels(&px), w, h);
        }
        // The time a paint of the gun takes at the column's size, and a picture of its fade.
        let area = Rectangle::new(Point::ORIGIN, Size::new(236.0, 900.0));
        let timed = |f: &mut dyn FnMut(usize)| {
            let started = std::time::Instant::now();
            (0..20).for_each(&mut *f);
            started.elapsed().as_secs_f64() * 1000.0 / 20.0
        };
        let pose = Pose::new(revolver::sights(), 3.6, (118.0, 126.0));
        let paint = timed(&mut |_| drop(revolver::paint(&pose, (at.width as u32, at.height as u32), &face.c)));
        let fade = timed(&mut |n| {
            st.fade.set(1.0 - n as f32 / 100.0);
            face.gun(st, b, area);
        });
        eprintln!("the gun at {} x {}: {paint:.2} ms a paint, {fade:.2} ms a picture of the fade", at.width, at.height);
    }

    #[test]
    fn the_smallest_face_is_186() {
        assert_eq!(least_width(), 186.0);
    }
}
