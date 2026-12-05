//! The camera (Right Panel Split step 2, his redesign 2026-11-27): the tools out of the
//! bottom-right corner drawn as the back of a Canon PowerShot G7 X Mark II (his photos;
//! Canon's 105.5 x 60.9 x 42.2 mm; the parts placed off his back photo), simplified like a
//! big filled Boxicon: the body `accent`, its details `on_accent` (his pick), each part one
//! flat colour, sides and all (his ask 2026-11-28: "remove [the shadows] ... this is a
//! cartoon/icon looking camera after all"; the sides were a shade darker before).
//!
//! His words: "instead of it being a grow out menu i want it to be a new camera we create
//! ... the view to be at the backside controls ... taking screenshots and recording (all
//! the different modes) to be selected in the way they would be on the real life camera".
//! So the mode dial on top picks Whole Screen / Area / Window (the wheel turns it, a click
//! steps it, the ring's arrows too); the shutter takes that shot; the red button starts and
//! stops a recording of it; RING FUNC.'s button saves a clip; SET pauses a recording. Play
//! and menu come next (looking back, settings on the screen). The screen shows the mode
//! and the recorder's state.
//!
//! Drawn Zdog's way (zzz.dog, his pick over Lottie and Rive): flat shapes placed in space,
//! turned, painted flat. The view is straight on (orthographic), so every flat face lands
//! on the picture by one 2D transform (`Pose::face`), and its outline, pictures and words
//! are painted through it with tiny-skia. Round things (the body, the dial, the buttons)
//! are prisms: an outline pushed out of a face, its sides the strips facing the viewer.
//!
//! Its turns (his asks): the pointer on the top strip (the dial and the shutter) tips it
//! back to show its top (`TIP`; a tip trailing the pointer's height and one on its bottom
//! edge were tried 2026-11-27 and put back, his word); a recording or a shot waiting turns its lens up
//! and left toward the middle of the screen (`AIM`), the way read off where it was laid
//! out each picture. Each such turn ends with its flash popping out of its top (his photo
//! with it up) and, for a shot, back in; for a recording it stays up till the recording
//! ends, then goes in before the camera turns back (his ask 2026-11-28). A wait is told
//! only then (`Out::Aimed`): the tools fold and niri takes the shot or the recording starts
//! (his picks: the camera in neither; with the pointer still on the camera a recording
//! starts with it there and a whole-screen shot is taken with it up, niri's layer rule
//! leaving it out, his asks 2026-11-28). The flash's slot is drawn on the top, a hole
//! while it is up. A held
//! button sinks into the body and acts on release over itself. It redraws only while
//! something moves.

use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use iced::advanced::image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use mp_ui::motion::{EFFECTS, Motion, SPATIAL, SPATIAL_FAST, Tween};
use mp_ui::style::{HEADER, ICON, ICON_XL, LINE_TIGHT, SMALL, SPACE_50, SPACE_100, TITLE};
use mp_ui::turned::{self, Flat};
use mp_ui::{MEDIUM, icon, pic, scroll};
use tiny_skia::{FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::music::wavy::skia;

/// The body in mm, wide, tall and deep, its corners round: Canon's width and height, and
/// its 42.2 deep less the lens (`LENS_PARTS`), as Canon's depth is the whole camera, back
/// to the lens's front (his catch 2026-11-27: the body alone 42.2 deep, the lens on it,
/// looked twice as thick from above).
const W: f32 = 105.5;
const H: f32 = 60.9;
const D: f32 = 42.2 - LENS_PARTS[0].1 - LENS_PARTS[1].1;
const CORNER: f32 = 6.0;
/// The screen on the back: left, top, right, bottom (mm from the back's top left).
const SCREEN: [f32; 4] = [3.0, 6.0, 80.0, 57.0];
const SCREEN_CORNER: f32 = 2.5;
/// The back's buttons: their middles, radius and height out of the back, larger than the
/// real ones (simplified) so each is near our 32 to click.
const BUTTON: f32 = 5.0;
const BUTTON_UP: f32 = 1.2;
const FUNC: P = (88.0, 22.5);
const RECORD: P = (99.0, 22.5);
const PLAY: P = (88.0, 54.5);
const MENU: P = (99.0, 54.5);
/// The ring round SET, SET, the lamp.
const RING: P = (93.5, 38.5);
const RING_R: f32 = 9.5;
const RING_UP: f32 = 0.8;
const SET_R: f32 = 3.6;
const SET_UP: f32 = 1.6;
const LAMP: P = (84.0, 47.5);
const LAMP_R: f32 = 0.9;
/// On top (mm from its left and front edges): the mode dial, its pictures' circle, and the
/// shutter.
const DIAL: P = (93.5, D - 12.0);
const DIAL_R: f32 = 10.5;
const DIAL_UP: f32 = 4.5;
const DIAL_PICTURES: f32 = 6.5;
const SHUTTER: P = (74.0, D - 12.0);
const SHUTTER_R: f32 = 4.5;
const SHUTTER_UP: f32 = 3.0;
/// The lens on the front (mm from the front's left, seen from the front): the control ring
/// and the barrel, radius and length.
const LENS: P = (W - 58.0, 33.5);
const LENS_PARTS: [(f32, f32); 2] = [(21.0, 7.0), (16.0, 11.0)];
/// How far a held button sinks, as a share of its height.
const SINK: f32 = 0.7;
/// The pointer's top strip on the back: under its top edge, and over it (the dial, the
/// shutter), in mm.
const TOP_STRIP: f32 = 6.0;
const TOP_REACH: f32 = 6.0;
/// The flash (mm, seen from the back; off his photos at about 6 dots a mm: 7 from the
/// front with it up, 3 from our turned camera's angle with it up, 4 folded down): its
/// lid's left and right, how deep from the front (about 0.8 of the top's depth on photo 4,
/// less the front edge's bevel ours lacks), its corners seen from above and how thick; the
/// box under the lid, in from the lid's sides and back; the head's height and how high its
/// bottom stands over the top when up (photo 3: 7 and 7); the hinge block under the head's
/// middle, its left and right (photo 3: 0.44 of the head wide), its front and back (a
/// guess: the photos hide it). Before (2026-11-28, his look: "doesnt look as good as i
/// want"): one head slab pushed out of the front, on a dark hinge or two pink posts.
const FLASH: [f32; 2] = [7.0, 40.0];
const FLASH_DEEP: f32 = 18.0;
const LID_CORNER: f32 = 2.0;
const LID: f32 = 1.5;
const HOUSING_IN: [f32; 2] = [1.0, 3.0];
const FLASH_TALL: f32 = 7.0;
const FLASH_UP: f32 = 7.0;
const HINGE: [f32; 2] = [16.0, 31.0];
const HINGE_DEEP: [f32; 2] = [6.0, 14.0];
/// Radians it tips back to show its top, and its lens turns toward the middle (tuned live).
const TIP: f32 = PI / 3.0;
const AIM: f32 = PI / 4.0;

/// Its pictures (Boxicons, `accent`), by these places in `ICONS`.
const ICONS: [&[u8]; 9] = [pic!("bx-repeat"), pic!("bx-play"), pic!("bx-cog"), pic!("bx-pause"), pic!("bx-chevron-left"), pic!("bx-chevron-right"), pic!("bx-fullscreen"), pic!("bx-square-dashed"), pic!("bx-window")];
const REPEAT: usize = 0;
const PLAY_PICTURE: usize = 1;
const COG: usize = 2;
const PAUSE: usize = 3;
const LEFT: usize = 4;
const RIGHT: usize = 5;
const MODE_PICTURES: usize = 6;

/// The modes, in the dial's order.
pub const MODES: [&str; 3] = ["Whole Screen", "Area", "Window"];

/// A part to press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Shutter,
    Dial,
    /// RING FUNC.'s button.
    Func,
    Record,
    Set,
    /// The ring's left and right halves.
    Left,
    Right,
    Play,
    Menu,
}

/// What the screen shows.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Screen {
    /// The dial's mode, and the recorder's state under it (Ready, Starting).
    Mode(&'static str),
    /// A recording: its time, and paused.
    Live { time: String, paused: bool },
}

/// What the camera says.
pub enum Out {
    /// A part pressed and let go over itself.
    Press(Part),
    /// The wheel on the dial or the ring: notches, +1 the next mode.
    Turn(i32),
    /// Turned to the middle, its flash out and back in, while a shot or a recording waits.
    Aimed,
}

/// What it shows.
pub struct Look {
    /// The dial's mode (`MODES`).
    pub mode: usize,
    pub screen: Screen,
    /// Turned toward the middle: a recording, a start awaited, a shot waiting.
    pub aim: bool,
    /// A shot or a recording waits for the turn and the flash (`Out::Aimed` once done).
    pub wait: bool,
    /// The flash stays up: a recording runs or waits to start.
    pub flash: bool,
    /// The dial and the ring's arrows rest (a recording runs).
    pub locked: bool,
    /// Parts out of reach: faded, no press.
    pub off: Vec<Part>,
    /// The lamp lit (a recording runs).
    pub lamp: bool,
    /// The middle of its screen, where it aims, in its surface's place.
    pub middle: Point,
    pub accent: Color,
    pub on_accent: Color,
}

/// The camera `width` wide (as tall as its turns need); `on` turns what it says into a
/// message (none: nothing).
pub fn camera<'a, M: 'a>(look: Look, width: f32, on: impl Fn(Out) -> Option<M> + 'a) -> Element<'a, M> {
    Element::new(Camera { look, fit: fit(width), width, on: Box::new(on) })
}

type V = [f32; 3];
type P = (f32, f32);

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn times(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Tipped back `a` radians: its top comes toward the viewer.
fn tip(a: f32) -> [V; 3] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}

/// Its lens (straight into the screen) turned `a` radians toward `way` on the screen
/// (Rodrigues' turn about the line across both).
fn aim(way: P, a: f32) -> [V; 3] {
    let len = way.0.hypot(way.1).max(1e-6);
    let (x, y) = (way.1 / len, -way.0 / len);
    let (s, c) = a.sin_cos();
    let t = 1.0 - c;
    [[c + t * x * x, t * x * y, s * y], [t * x * y, c + t * y * y, -s * x], [-s * y, s * x, c]]
}

fn mul(a: [V; 3], b: [V; 3]) -> [V; 3] {
    let column = |j: usize| [b[0][j], b[1][j], b[2][j]];
    a.map(|row| [dot(row, column(0)), dot(row, column(1)), dot(row, column(2))])
}

/// How it is turned, and where: a mm of it is `s` dots, its middle at `o` on the picture.
#[derive(Clone, Copy)]
struct Pose {
    m: [V; 3],
    s: f32,
    o: P,
}

impl Pose {
    fn new(tipped: f32, aimed: f32, way: P, s: f32, o: P) -> Self {
        Self { m: mul(aim(way, aimed), tip(tipped)), s, o }
    }

    fn turn(&self, v: V) -> V {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    fn at(&self, v: V) -> P {
        let q = self.turn(v);
        (self.o.0 + q[0] * self.s, self.o.1 + q[1] * self.s)
    }

    /// A face whose outside is `n` shows.
    fn faces(&self, n: V) -> bool {
        self.turn(n)[2] > 1e-3
    }

    /// Face `plane`'s mm onto the picture.
    fn face(&self, plane: Plane) -> Transform {
        let (u, v) = (self.turn(plane.u), self.turn(plane.v));
        let (e, f) = self.at(plane.o);
        Transform::from_row(u[0] * self.s, u[1] * self.s, v[0] * self.s, v[1] * self.s, e, f)
    }
}

/// A flat face: its top left, and its right and down, in mm from the body's middle (x right,
/// y down, z toward the viewer at rest); its outside is right x down.
#[derive(Clone, Copy)]
struct Plane {
    o: V,
    u: V,
    v: V,
}

impl Plane {
    fn n(&self) -> V {
        cross(self.u, self.v)
    }

    fn at(&self, (x, y): P) -> V {
        add(self.o, add(times(self.u, x), times(self.v, y)))
    }

    fn up(&self, h: f32) -> Self {
        Self { o: add(self.o, times(self.n(), h)), ..*self }
    }
}

/// The back, from its top left.
fn back() -> Plane {
    Plane { o: [-W / 2.0, -H / 2.0, D / 2.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
}

/// The top, from its front left: down runs to the back edge.
fn top() -> Plane {
    Plane { o: [-W / 2.0, -H / 2.0, -D / 2.0], u: [1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0] }
}

/// The front seen from the front, from its top left.
fn front() -> Plane {
    Plane { o: [W / 2.0, -H / 2.0, -D / 2.0], u: [-1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
}

/// The front seen from inside: the body pushed out of it to the back.
fn inside_front() -> Plane {
    Plane { o: [-W / 2.0, -H / 2.0, -D / 2.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
}

fn circle((x, y): P, r: f32) -> Vec<P> {
    (0..48).map(|k| k as f32 * PI / 24.0).map(|a| (x + r * a.cos(), y + r * a.sin())).collect()
}

/// A box round at its corners, clockwise from its top right.
fn rounded([l, t, r, b]: [f32; 4], c: f32) -> Vec<P> {
    let corners = [(r - c, t + c, -PI / 2.0), (r - c, b - c, 0.0), (l + c, b - c, PI / 2.0), (l + c, t + c, PI)];
    corners.into_iter().flat_map(|(x, y, from)| (0..=8).map(move |k| from + k as f32 * PI / 16.0).map(move |a| (x + c * a.cos(), y + c * a.sin()))).collect()
}

/// `p` inside the closed outline `poly` (ray casting).
fn inside(poly: &[P], p: P) -> bool {
    let mut hit = false;
    for (i, &(ax, ay)) in poly.iter().enumerate() {
        let (bx, by) = poly[(i + 1) % poly.len()];
        if (ay > p.1) != (by > p.1) && p.0 < ax + (p.1 - ay) * (bx - ax) / (by - ay) {
            hit = !hit;
        }
    }
    hit
}

/// An outline on a face, pushed `h` mm out of it.
struct Prism {
    plane: Plane,
    outline: Vec<P>,
    h: f32,
}

impl Prism {
    fn disc(plane: Plane, at: P, r: f32, h: f32) -> Self {
        Self { plane, outline: circle(at, r), h }
    }

    fn cap(&self) -> Plane {
        self.plane.up(self.h)
    }

    fn ends(&self) -> impl Iterator<Item = V> + '_ {
        let cap = self.cap();
        self.outline.iter().flat_map(move |&p| [self.plane.at(p), cap.at(p)])
    }

    /// Its sides that face the viewer, each a four-cornered piece of the picture.
    fn sides(&self, pose: &Pose) -> Vec<[P; 4]> {
        let (cap, n) = (self.cap(), self.outline.len());
        let mid = self.outline.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n as f32, m.1 + p.1 / n as f32));
        (0..n)
            .filter_map(|i| {
                let (a, b) = (self.outline[i], self.outline[(i + 1) % n]);
                // The edge's outside on the face: the side away from the middle.
                let (mut nx, mut ny) = (b.1 - a.1, a.0 - b.0);
                if nx * (a.0 + b.0 - 2.0 * mid.0) + ny * (a.1 + b.1 - 2.0 * mid.1) < 0.0 {
                    (nx, ny) = (-nx, -ny);
                }
                let out = add(times(self.plane.u, nx), times(self.plane.v, ny));
                pose.faces(out).then(|| [pose.at(self.plane.at(a)), pose.at(self.plane.at(b)), pose.at(cap.at(b)), pose.at(cap.at(a))])
            })
            .collect()
    }

    /// Its faces toward the viewer on the picture: its sides, then its cap (its base when
    /// that shows instead); whether the cap shows.
    fn faces(&self, pose: &Pose) -> (Vec<Vec<P>>, bool) {
        let n = self.plane.n();
        let cap = pose.faces(n);
        let mut faces: Vec<Vec<P>> = self.sides(pose).into_iter().map(Vec::from).collect();
        if cap || pose.faces(times(n, -1.0)) {
            let face = if cap { self.cap() } else { self.plane };
            faces.push(self.outline.iter().map(|&q| pose.at(face.at(q))).collect());
        }
        (faces, cap)
    }

    /// Drawn whole in `colour` (`solid`); whether its cap shows.
    fn draw(&self, px: &mut Pixmap, pose: &Pose, colour: Color) -> bool {
        let (faces, cap) = self.faces(pose);
        solid(px, faces, colour);
        cap
    }

    /// The point `p` of the picture on it.
    fn covers(&self, pose: &Pose, p: P) -> bool {
        let ring = |plane: Plane| self.outline.iter().map(|&q| pose.at(plane.at(q))).collect::<Vec<_>>();
        inside(&ring(self.plane), p) || inside(&ring(self.cap()), p) || self.sides(pose).iter().any(|q| inside(q, p))
    }
}

fn path<'p>(polys: impl IntoIterator<Item = &'p [P]>) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for poly in polys {
        for (k, &(x, y)) in poly.iter().enumerate() {
            if k == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        b.close();
    }
    b.finish()
}

/// Outlines filled in one go (no seams where they meet), through `at`.
fn fill<'p>(px: &mut Pixmap, polys: impl IntoIterator<Item = &'p [P]>, colour: Color, at: Transform) {
    if let Some(path) = path(polys) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(skia(colour));
        px.fill_path(&path, &paint, FillRule::Winding, at, None);
    }
}

/// `pm` (`s` dots a mm) on a face (`at`), its middle at `(x, y)` mm, turned `turn`
/// radians. Square on the picture at its own size (at rest): on whole dots, sharp.
fn picture(px: &mut Pixmap, pm: &Pixmap, at: Transform, (x, y): P, s: f32, turn: f32, opacity: f32) {
    let mut t = at.pre_translate(x, y).pre_concat(Transform::from_rotate(turn.to_degrees())).pre_scale(1.0 / s, 1.0 / s).pre_translate(-(pm.width() as f32) / 2.0, -(pm.height() as f32) / 2.0);
    let square = (t.sx - 1.0).abs() < 1e-3 && (t.sy - 1.0).abs() < 1e-3 && t.kx.abs() < 1e-3 && t.ky.abs() < 1e-3;
    if square {
        (t.tx, t.ty) = (t.tx.round(), t.ty.round());
    }
    let quality = if square { FilterQuality::Nearest } else { FilterQuality::Bilinear };
    px.draw_pixmap(0, 0, pm.as_ref(), &PixmapPaint { opacity, quality, ..PixmapPaint::default() }, t, None);
}

/// A picture (`icon::svg`, its straight colour) as tiny-skia's premultiplied one.
fn raster(data: &[u8], size: u32, colour: Color) -> Option<Pixmap> {
    let image::Handle::Rgba { width, height, pixels, .. } = icon::svg(data, size, colour) else { return None };
    let mut bytes = pixels.to_vec();
    for p in bytes.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = (*c as u32 * a / 255) as u8;
        }
    }
    Pixmap::from_vec(bytes, IntSize::from_wh(width, height)?)
}

/// Faces of one colour (a solid's, or several touching solids') in ONE fill: two fills
/// meeting at an edge leave a light seam there (his photo 2026-11-28, each button's side
/// and top). Each face turned the same way round on the picture first, so where faces
/// overlap their windings add and never cancel into a hole.
fn solid(px: &mut Pixmap, mut faces: Vec<Vec<P>>, colour: Color) {
    for face in &mut faces {
        let twice_area: f32 = face.iter().zip(face.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        if twice_area < 0.0 {
            face.reverse();
        }
    }
    fill(px, faces.iter().map(Vec::as_slice), colour, Transform::identity());
}

/// Lines 1 wide (the rulebook's hairline) in `colour`, already on the picture.
fn stroke(px: &mut Pixmap, lines: PathBuilder, colour: Color) {
    if let Some(path) = lines.finish() {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(skia(colour));
        px.stroke_path(&path, &paint, &Stroke { width: 1.0, ..Stroke::default() }, Transform::identity(), None);
    }
}

fn hash(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// The parts, topmost first (how a press finds its part).
const PARTS: [Part; 8] = [Part::Dial, Part::Shutter, Part::Set, Part::Left, Part::Func, Part::Record, Part::Play, Part::Menu];

/// A part's shape, held `sink` of the way in.
fn prism(part: Part, sink: f32) -> Prism {
    let down = |h: f32| h * (1.0 - SINK * sink);
    match part {
        Part::Shutter => Prism::disc(top(), SHUTTER, SHUTTER_R, down(SHUTTER_UP)),
        Part::Dial => Prism::disc(top(), DIAL, DIAL_R, DIAL_UP),
        Part::Func => Prism::disc(back(), FUNC, BUTTON, down(BUTTON_UP)),
        Part::Record => Prism::disc(back(), RECORD, BUTTON, down(BUTTON_UP)),
        Part::Play => Prism::disc(back(), PLAY, BUTTON, down(BUTTON_UP)),
        Part::Menu => Prism::disc(back(), MENU, BUTTON, down(BUTTON_UP)),
        Part::Set => Prism::disc(back(), RING, SET_R, down(SET_UP)),
        Part::Left | Part::Right => Prism::disc(back(), RING, RING_R, RING_UP),
    }
}

fn body() -> Prism {
    Prism { plane: inside_front(), outline: rounded([0.0, 0.0, W, H], CORNER), h: D }
}

fn lens() -> [Prism; 2] {
    LENS_PARTS.map(|(r, h)| Prism::disc(front(), LENS, r, h))
}

/// The flash's lid seen from above, in the top's mm (from its front left): also its slot.
fn lid() -> Vec<P> {
    rounded([FLASH[0], 0.0, FLASH[1], FLASH_DEEP], LID_CORNER)
}

/// What shows of the flash `lift` of the way up (0: in, its lid flush with the top, none
/// of it): the hinge block, the box under the lid, the lid, each only where it is over the
/// top (the rest is still in the body).
fn flash(lift: f32) -> Vec<Prism> {
    let rise = lift * (FLASH_UP + FLASH_TALL);
    let ([l, r], [side, back], [hl, hr]) = (FLASH, HOUSING_IN, HINGE);
    let hinge = rounded([hl, HINGE_DEEP[0], hr, HINGE_DEEP[1]], 0.5);
    let housing = rounded([l + side, 0.0, r - side, FLASH_DEEP - back], LID_CORNER);
    [(hinge, 0.0, rise - FLASH_TALL), (housing, rise - FLASH_TALL, rise - LID), (lid(), rise - LID, rise)]
        .into_iter()
        .filter_map(|(outline, low, high)| {
            let low = low.max(0.0);
            (high > low).then(|| Prism { plane: top().up(low), outline, h: high - low })
        })
        .collect()
}

/// The part under `p` (the ring split at its middle).
fn hit(pose: &Pose, p: P) -> Option<Part> {
    let part = PARTS.into_iter().find(|&part| prism(part, 0.0).covers(pose, p))?;
    Some(if part == Part::Left && p.0 > pose.at(back().at(RING)).0 { Part::Right } else { part })
}

/// `p` on the top strip: the back's band under its top edge or over it (the dial, the
/// shutter), or its top while that shows.
fn on_top(pose: &Pose, p: P) -> bool {
    let strip = pose.face(back()).invert().is_some_and(|back| {
        let mut q = [tiny_skia::Point::from_xy(p.0, p.1)];
        back.map_points(&mut q);
        (0.0..=W).contains(&q[0].x) && (-TOP_REACH..=TOP_STRIP).contains(&q[0].y)
    });
    let face: Vec<P> = [(0.0, 0.0), (W, 0.0), (W, D), (0.0, D)].into_iter().map(|q| pose.at(top().at(q))).collect();
    strip || (pose.faces(top().n()) && inside(&face, p))
}

/// How far past its end a move on `motion` goes, as a share of the move.
fn overshoot(motion: Motion) -> f32 {
    let start = Instant::now();
    let mut t = Tween::new(0.0, motion);
    t.go(1.0, start);
    (0..=50).map(|k| t.value(start + Duration::from_millis(k * 10))).fold(1.0, f32::max)
}

/// Every shape at its furthest out: the flash up, past it by its curve's overshoot.
fn whole() -> Vec<Prism> {
    let mut shapes = vec![body()];
    shapes.extend(lens());
    shapes.extend(PARTS.map(|part| prism(part, 0.0)));
    shapes.extend(flash(overshoot(SPATIAL_FAST)));
    shapes
}

/// The room its turns take, in mm from its middle: every point of it through every pose
/// it can take (each turn at its end and past it by the curve's overshoot, the aim at
/// every way into the top-left quarter: from a bottom-right corner the middle is always
/// there): left, top, right, bottom.
static ROOM: LazyLock<[f32; 4]> = LazyLock::new(|| {
    let points: Vec<V> = whole().iter().flat_map(Prism::ends).collect();
    let mut poses = Vec::new();
    for k in [1.0, overshoot(SPATIAL)] {
        poses.extend([(0.0, 0.0, (-1.0, -1.0)), (k * TIP, 0.0, (-1.0, -1.0))]);
        for step in 0..=6 {
            let a = PI + step as f32 * PI / 12.0;
            poses.extend([(0.0, k * AIM, (a.cos(), a.sin())), (k * TIP, k * AIM, (a.cos(), a.sin()))]);
        }
    }
    let mut room = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (t, a, way) in poses {
        let pose = Pose::new(t, a, way, 1.0, (0.0, 0.0));
        for &p in &points {
            let (x, y) = pose.at(p);
            room = [room[0].min(x), room[1].min(y), room[2].max(x), room[3].max(y)];
        }
    }
    room
});

/// Its size `width` wide: dots a mm, where its middle rests, its height.
#[derive(Clone, Copy)]
struct Fit {
    s: f32,
    o: P,
    h: f32,
}

fn fit(width: f32) -> Fit {
    let [l, t, r, b] = *ROOM;
    let s = width / (r - l);
    Fit { s, o: (-l * s, -t * s), h: ((b - t) * s).ceil() }
}

struct Camera<'a, M> {
    look: Look,
    fit: Fit,
    width: f32,
    on: Box<dyn Fn(Out) -> Option<M> + 'a>,
}

/// Its pictures for one set of colours and size, and the screen's words.
struct Art {
    key: u64,
    icons: Vec<Pixmap>,
    /// The modes' pictures at the screen's size.
    modes: Vec<Pixmap>,
    screen: Option<(u64, Pixmap)>,
}

/// The flash's order (his ask 2026-11-27: "1. camera tilts 2. flash comes out after 3.
/// goes away", a shot and a recording alike; 2026-11-28: "the flash should stay open
/// during recording"): owed by each start of a turn or a wait, out once the turn has
/// ended; then in, or held out while a recording runs or waits (`stay`) and in once it
/// ends.
struct Flash {
    /// Its way up (0 in, 1 out).
    up: Tween,
    /// Owed (it pops out once the turn ends), out on its way up, and the turn and wait
    /// last seen (their starts owe one).
    due: bool,
    out: bool,
    was: (bool, bool),
}

impl Flash {
    /// Out already when opened on a recording.
    fn new(aim: bool, wait: bool, stay: bool) -> Self {
        Self { up: Tween::new(if aim && stay { 1.0 } else { 0.0 }, SPATIAL_FAST), due: false, out: false, was: (aim, wait) }
    }

    /// A picture's step, turned to the middle (`aim`, still `turning`), a shot or a
    /// recording waiting, the flash held out: true once nothing is owed and it rests
    /// where it is held (out for a recording, in for a shot).
    fn step(&mut self, aim: bool, wait: bool, stay: bool, turning: bool, now: Instant) -> bool {
        self.due = (self.due || (aim && !self.was.0) || (wait && !self.was.1)) && aim;
        self.was = (aim, wait);
        if self.due && !turning {
            (self.due, self.out) = (false, true);
            self.up.go(1.0, now);
        }
        if self.out && !self.up.moving(now) {
            self.out = false;
        }
        if !self.due && !self.out {
            self.up.go(if stay && aim { 1.0 } else { 0.0 }, now);
        }
        !self.due && !self.out && !self.up.moving(now)
    }

    /// Out or on its way: the camera turns back only once it is in.
    fn showing(&self, now: Instant) -> bool {
        self.up.moving(now) || self.up.value(now) > 0.0
    }
}

struct State {
    /// Tipped back (0 to 1 of `TIP`), turned to the middle (of `AIM`), the dial's place in
    /// modes (not wrapped round), a held button's way in.
    tip: Tween,
    aim: Tween,
    dial: Tween,
    sink: Tween,
    flash: Flash,
    /// The mode last seen, and the dial's goal.
    mode: usize,
    goal: f32,
    /// The pointer on the top strip.
    top: bool,
    /// The part held, and the one sinking or rising.
    held: Option<Part>,
    sunk: Option<Part>,
    /// The wheel's part notches (`scroll::steps`).
    carry: f32,
    /// `Out::Aimed` said for this wait.
    told: bool,
    /// The way to the middle, on the picture.
    way: P,
    /// Its pose last painted: where presses land.
    pose: Option<Pose>,
    art: Option<Art>,
    picture: Option<Arc<[u32]>>,
    drawn: u64,
}

impl<M> Widget<M, Theme, Renderer> for Camera<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        // Back open while a recording runs: turned already.
        let (mode, aimed) = (self.look.mode, if self.look.aim { 1.0 } else { 0.0 });
        tree::State::new(State {
            tip: Tween::new(0.0, SPATIAL),
            aim: Tween::new(aimed, SPATIAL),
            dial: Tween::new(mode as f32, SPATIAL),
            sink: Tween::new(0.0, EFFECTS),
            flash: Flash::new(self.look.aim, self.look.wait, self.look.flash),
            mode,
            goal: mode as f32,
            top: false,
            held: None,
            sunk: None,
            carry: 0.0,
            told: false,
            way: (-1.0, -1.0),
            pose: None,
            art: None,
            picture: None,
            drawn: 0,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(self.fit.h))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(self.width), Length::Fixed(self.fit.h), Size::new(self.width, self.fit.h)))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let st = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let at = cursor.position_over(b).map(|p| (p.x - b.x, p.y - b.y));
        let under = at.zip(st.pose).and_then(|(p, pose)| hit(&pose, p));
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                let top = at.zip(st.pose).is_some_and(|(p, pose)| on_top(&pose, p));
                if top != st.top {
                    st.top = top;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(part) = under.filter(|part| !self.look.off.contains(part)) {
                    (st.held, st.sunk) = (Some(part), Some(part));
                    st.sink.go(1.0, Instant::now());
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(part) = st.held.take() {
                    st.sink.go(0.0, Instant::now());
                    shell.request_redraw();
                    if under == Some(part)
                        && let Some(m) = (self.on)(Out::Press(part))
                    {
                        shell.publish(m);
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if !self.look.locked && matches!(under, Some(Part::Dial | Part::Set | Part::Left | Part::Right)) {
                    // Up is positive; down brings the next mode.
                    let n = scroll::steps(&mut st.carry, *delta);
                    if n != 0
                        && let Some(m) = (self.on)(Out::Turn(-n))
                    {
                        shell.publish(m);
                    }
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => self.frame(st, *now, b, shell),
            _ => {}
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let st = tree.state.downcast_ref::<State>();
        let Some(picture) = &st.picture else { return };
        let b = layout.bounds();
        let at = Rectangle::new(Point::new(b.x.round(), b.y.round()), Size::new(b.width.round().max(1.0), b.height.round().max(1.0)));
        // Its own layer: a dot picture draws under its layer's boxes.
        renderer.with_layer(at, |r| r.draw_pixels(at, at.width as u32, picture.clone()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let st = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let part = cursor.position_over(b).zip(st.pose).and_then(|(p, pose)| hit(&pose, (p.x - b.x, p.y - b.y)));
        if part.is_some_and(|part| !self.look.off.contains(&part)) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<M> Camera<'_, M> {
    /// A picture's turn: the moves' goals, the way to the middle, `Out::Aimed`, the
    /// pictures for new colours or words, a repaint when anything changed.
    fn frame(&self, st: &mut State, now: Instant, b: Rectangle, shell: &mut Shell<'_, M>) {
        let l = &self.look;
        // From where its middle rests to the middle, kept in the top-left quarter it was
        // fitted for (`ROOM`).
        let way = ((l.middle.x - b.x - self.fit.o.0).min(0.0), (l.middle.y - b.y - self.fit.o.1).min(0.0));
        st.way = if way.0.hypot(way.1) < 1.0 { (-1.0, -1.0) } else { way };
        st.tip.go(if st.top && !l.aim { 1.0 } else { 0.0 }, now);
        // Back from the middle only once the flash is in: the way out, backwards.
        st.aim.go(if l.aim || st.flash.showing(now) { 1.0 } else { 0.0 }, now);
        let flashed = st.flash.step(l.aim, l.wait, l.flash, st.aim.moving(now), now);
        if l.mode != st.mode {
            // The short way round the dial.
            let n = MODES.len() as i32;
            let d = (l.mode as i32 - st.mode as i32 + n + 1).rem_euclid(n) - 1;
            (st.mode, st.goal) = (l.mode, st.goal + d as f32);
            st.dial.go(st.goal, now);
        }
        if !l.wait {
            st.told = false;
        } else if !st.told && flashed && !st.aim.moving(now) {
            st.told = true;
            if let Some(m) = (self.on)(Out::Aimed) {
                shell.publish(m);
            }
        }
        let s = self.fit.s;
        let colours = art(&mut st.art, l, s);
        let pose = Pose::new(st.tip.value(now) * TIP, st.aim.value(now) * AIM, st.way, s, self.fit.o);
        st.pose = Some(pose);
        let sink = st.sink.value(now);
        let (w, h) = (b.width.round().max(1.0) as u32, b.height.round().max(1.0) as u32);
        let key = hash(([pose.m.as_flattened(), &[st.dial.value(now), sink, st.flash.up.value(now)]].concat().iter().map(|v| v.to_bits()).collect::<Vec<_>>(), st.sunk, l.mode, &l.screen, &l.off, l.lamp, l.locked, colours, (w, h)));
        if key != st.drawn {
            st.drawn = key;
            let picture = self.paint(st, &pose, sink, now, w, h);
            st.picture = Some(picture);
        }
        if st.tip.moving(now) || st.aim.moving(now) || st.dial.moving(now) || st.sink.moving(now) || st.flash.up.moving(now) {
            shell.request_redraw();
        }
    }

    /// The camera in `pose`, `w` x `h`, as the window's premultiplied `0xAARRGGBB`.
    fn paint(&self, st: &State, pose: &Pose, sink: f32, now: Instant, w: u32, h: u32) -> Arc<[u32]> {
        let Some(mut px) = Pixmap::new(w, h) else { return Arc::from(Vec::new()) };
        let Some(art) = &st.art else { return Arc::from(Vec::new()) };
        let l = &self.look;
        let (body_colour, detail) = (l.accent, l.on_accent);
        // His pick 2026-12-05: the one part not greyed by `Colours::greyed` (its grey vanishes
        // on the accent body): a part out of reach fades its own colours.
        let faded = |part: Part| if l.off.contains(&part) { mp_ui::style::DISABLED } else { 1.0 }; // raw-ok: his pick, the camera's own fade
        let (s, lift) = (pose.s, st.flash.up.value(now));

        // The lens first: behind the body unless a turn shows it.
        for (i, lens) in lens().iter().enumerate() {
            if lens.draw(&mut px, pose, body_colour) && i == 1 {
                fill(&mut px, [circle(LENS, 10.0).as_slice()], detail, pose.face(lens.cap()));
            }
        }
        body().draw(&mut px, pose, body_colour);

        // The back: the screen and its words, the lamp.
        if pose.faces(back().n()) {
            let at = pose.face(back());
            fill(&mut px, [rounded(SCREEN, SCREEN_CORNER).as_slice()], detail, at);
            if let Some((_, pm)) = &art.screen {
                let middle = ((SCREEN[0] + SCREEN[2]) / 2.0, (SCREEN[1] + SCREEN[3]) / 2.0);
                picture(&mut px, pm, at, middle, s, 0.0, 1.0);
            }
            if l.lamp {
                fill(&mut px, [circle(LAMP, LAMP_R).as_slice()], detail, at);
            }
        }

        // The ring (its arrows while the mode can change), SET, the four buttons.
        let sunk = |part: Part| if st.sunk == Some(part) { sink } else { 0.0 };
        let ring = prism(Part::Left, 0.0);
        if ring.draw(&mut px, pose, detail) {
            let at = pose.face(ring.cap());
            fill(&mut px, [circle(RING, SET_R + 0.9).as_slice()], body_colour, at);
            if !l.locked {
                for (dx, i) in [(-6.6, LEFT), (6.6, RIGHT)] {
                    picture(&mut px, &art.icons[i], at, (RING.0 + dx, RING.1), s, 0.0, faded(Part::Left));
                }
            }
        }
        let set = prism(Part::Set, sunk(Part::Set));
        if set.draw(&mut px, pose, detail)
            && let Screen::Live { paused, .. } = l.screen
        {
            picture(&mut px, &art.icons[if paused { PLAY_PICTURE } else { PAUSE }], pose.face(set.cap()), RING, s, 0.0, 1.0);
        }
        for (part, at, icon) in [(Part::Func, FUNC, Some(REPEAT)), (Part::Record, RECORD, None), (Part::Play, PLAY, Some(PLAY_PICTURE)), (Part::Menu, MENU, Some(COG))] {
            let button = prism(part, sunk(part));
            if !button.draw(&mut px, pose, detail) {
                continue;
            }
            let face = pose.face(button.cap());
            match icon {
                Some(i) => picture(&mut px, &art.icons[i], face, at, s, 0.0, faded(part)),
                None => fill(&mut px, [circle(at, 2.2).as_slice()], Color { a: faded(part), ..body_colour }, face),
            }
        }

        // On top: the shutter, the dial (its ridges turning with it, the modes' pictures
        // round its top, the picked one at the mark by its back edge).
        prism(Part::Shutter, sunk(Part::Shutter)).draw(&mut px, pose, detail);
        let dial = prism(Part::Dial, 0.0);
        let shows = dial.draw(&mut px, pose, detail);
        let place = st.dial.value(now);
        let turned = -place * 2.0 * PI / MODES.len() as f32;
        let (base, cap) = (dial.plane, dial.cap());
        let mut ridges = PathBuilder::new();
        for k in 0..24 {
            let a = turned + k as f32 * PI / 12.0;
            let (sin, cos) = a.sin_cos();
            if pose.turn(add(times(base.u, cos), times(base.v, sin)))[2] > 0.2 {
                let q = (DIAL.0 + DIAL_R * cos, DIAL.1 + DIAL_R * sin);
                let ((x0, y0), (x1, y1)) = (pose.at(base.at(q)), pose.at(cap.at(q)));
                ridges.move_to(x0, y0);
                ridges.line_to(x1, y1);
            }
        }
        // Cut in the body's colour, as its pictures (a darker shade read as a shadow).
        stroke(&mut px, ridges, body_colour);
        if shows {
            let at = pose.face(cap);
            for (i, pm) in art.icons[MODE_PICTURES..].iter().enumerate() {
                let a = PI / 2.0 + (i as f32 - place) * 2.0 * PI / MODES.len() as f32;
                let spot = (DIAL.0 + DIAL_PICTURES * a.cos(), DIAL.1 + DIAL_PICTURES * a.sin());
                picture(&mut px, pm, at, spot, s, a - PI / 2.0, faded(Part::Dial));
            }
        }
        if pose.faces(top().n()) {
            fill(&mut px, [circle((DIAL.0, D - 0.8), 0.5).as_slice()], detail, pose.face(top()));
            // The flash's slot in the top, from its front edge (his ask 2026-11-28): its
            // outline while the flash is in (open along the front edge, the body's own
            // edge there), a hole once it rises out of it.
            let slot = lid();
            if lift > 0.0 {
                fill(&mut px, [slot.as_slice()], detail, pose.face(top()));
            } else {
                let mut lines = PathBuilder::new();
                for (k, (x, y)) in slot.iter().map(|&q| pose.at(top().at(q))).enumerate() {
                    if k == 0 { lines.move_to(x, y) } else { lines.line_to(x, y) }
                }
                stroke(&mut px, lines, detail);
            }
        }
        // The flash on top, over its slot, the body's colour (its hinge too: light against
        // the dark slot, as on his photo 3), back to front, each with a dark rim where it
        // lies over the one before (a cut between parts, as the dial's ridges): the lid's
        // lip, the hinge's joint.
        for part in flash(lift) {
            let (faces, _) = part.faces(pose);
            if let Some(path) = path(faces.iter().map(Vec::as_slice)) {
                let mut paint = Paint { anti_alias: true, ..Paint::default() };
                paint.set_color(skia(detail));
                // 2 wide on the edges: the fill over it leaves the outer 1.
                px.stroke_path(&path, &paint, &Stroke { width: 2.0, ..Stroke::default() }, Transform::identity(), None);
            }
            solid(&mut px, faces, body_colour);
        }
        px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
    }
}

/// Its pictures for `l`'s colours at `s` dots a mm, and the screen's words, made again
/// only when they change; the colours' key.
fn art(art: &mut Option<Art>, l: &Look, s: f32) -> u64 {
    let colours = hash((l.accent.into_rgba8(), l.on_accent.into_rgba8(), s.to_bits()));
    if art.as_ref().is_none_or(|a| a.key != colours) {
        let icons = ICONS.iter().filter_map(|data| raster(data, ICON, l.accent)).collect();
        let modes = ICONS[MODE_PICTURES..].iter().filter_map(|data| raster(data, ICON_XL, l.accent)).collect();
        *art = Some(Art { key: colours, icons, modes, screen: None });
    }
    if let Some(art) = art {
        let words = hash((&l.screen, l.mode));
        if art.screen.as_ref().is_none_or(|(k, _)| *k != words) {
            art.screen = screen(&l.screen, l.mode, s, art, l.accent).map(|pm| (words, pm));
        }
    }
    colours
}

/// The screen's insides at `s` dots a mm, `accent` on its face: the mode's picture, name
/// and the recorder's state; a recording's time over Recording or Paused.
fn screen(screen: &Screen, mode: usize, s: f32, art: &Art, accent: Color) -> Option<Pixmap> {
    let (w, h) = (((SCREEN[2] - SCREEN[0]) * s).ceil(), ((SCREEN[3] - SCREEN[1]) * s).ceil());
    let mut flat = Flat::new(Size::new(w, h));
    let line = |size: f32| (size * LINE_TIGHT).round();
    let mut write = |words: &str, size: f32, x: Option<f32>, y: f32| {
        let x = x.unwrap_or_else(|| ((w - turned::width(words, size, MEDIUM)) / 2.0).round());
        flat.write(words, size, line(size), MEDIUM, accent, Point::new(x, y));
    };
    let mut pictures = Vec::new();
    let mut dot = None;
    match screen {
        Screen::Mode(state) => {
            let big = ICON_XL as f32;
            let top = ((h - (big + SPACE_100 + line(TITLE) + SPACE_50 + line(SMALL))) / 2.0).round();
            pictures.push((art.modes.get(mode)?, ((w - big) / 2.0).round(), top));
            write(MODES[mode], TITLE, None, top + big + SPACE_100);
            write(state, SMALL, None, top + big + SPACE_100 + line(TITLE) + SPACE_50);
        }
        Screen::Live { time, paused } => {
            let mark = ICON as f32;
            let top = ((h - (line(HEADER) + SPACE_50 + line(SMALL))) / 2.0).round();
            let left = ((w - (mark + SPACE_100 + turned::width(time, HEADER, MEDIUM))) / 2.0).round();
            let y = top + ((line(HEADER) - mark) / 2.0).round();
            if *paused {
                pictures.push((&art.icons[PAUSE], left, y));
            } else {
                dot = Some((left + mark / 2.0, y + mark / 2.0, mark * 0.4));
            }
            write(time, HEADER, Some(left + mark + SPACE_100), top);
            write(if *paused { "Paused" } else { "Recording" }, SMALL, None, top + line(HEADER) + SPACE_50);
        }
    }
    let mut pm = Pixmap::from_vec(flat.premultiplied(), IntSize::from_wh(w as u32, h as u32)?)?;
    for (p, x, y) in pictures {
        pm.draw_pixmap(x as i32, y as i32, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    if let Some((x, y, r)) = dot {
        fill(&mut pm, [circle((x, y), r).as_slice()], accent, Transform::identity());
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_rest_the_back_is_flat_on_the_picture() {
        let f = fit(398.0);
        let pose = Pose::new(0.0, 0.0, (-1.0, -1.0), f.s, f.o);
        let t = pose.face(back());
        assert!((t.sx - f.s).abs() < 1e-4 && (t.sy - f.s).abs() < 1e-4 && t.kx.abs() < 1e-5 && t.ky.abs() < 1e-5, "{t:?}");
        // Its top left lands half the body from its middle.
        assert!((t.tx - (f.o.0 - W / 2.0 * f.s)).abs() < 1e-3 && (t.ty - (f.o.1 - H / 2.0 * f.s)).abs() < 1e-3);
        // Only the back shows: no side, no top.
        assert!(body().sides(&pose).is_empty());
        assert!(!pose.faces(top().n()));
    }

    #[test]
    fn a_face_maps_there_and_back() {
        let f = fit(398.0);
        for (t, a) in [(TIP, 0.0), (0.0, AIM), (TIP * 0.5, AIM * 0.7)] {
            let pose = Pose::new(t, a, (-0.8, -0.6), f.s, f.o);
            for plane in [back(), top()] {
                let face = pose.face(plane);
                let p = (31.0, 17.0);
                let mut q = [tiny_skia::Point::from_xy(p.0, p.1)];
                face.map_points(&mut q);
                let at = pose.at(plane.at(p));
                assert!((q[0].x - at.0).abs() < 1e-3 && (q[0].y - at.1).abs() < 1e-3, "{q:?} {at:?}");
                face.invert().expect("a face seen at a slant").map_points(&mut q);
                assert!((q[0].x - p.0).abs() < 1e-3 && (q[0].y - p.1).abs() < 1e-3, "{q:?}");
            }
        }
    }

    #[test]
    fn the_turns_go_the_asked_ways() {
        // Tipped back, the top comes toward the viewer and shows above the back.
        let pose = Pose::new(TIP, 0.0, (-1.0, -1.0), 1.0, (0.0, 0.0));
        assert!(pose.faces(top().n()));
        assert!(pose.at(top().at((W / 2.0, D / 2.0))).1 < pose.at(back().at((W / 2.0, H / 2.0))).1);
        // Aimed up and left: the lens (into the screen) leans up and left.
        let pose = Pose::new(0.0, AIM, (-1.0, -1.0), 1.0, (0.0, 0.0));
        let lens = pose.turn([0.0, 0.0, -1.0]);
        assert!(lens[0] < 0.0 && lens[1] < 0.0 && (lens[0] - lens[1]).abs() < 1e-5, "{lens:?}");
        assert!((lens[2] + AIM.cos()).abs() < 1e-5);
    }

    #[test]
    fn every_turn_fits_its_room() {
        let f = fit(398.0);
        let shapes = whole();
        for (t, a) in [(0.0, 0.0), (TIP, 0.0), (0.0, AIM), (TIP, AIM)] {
            for way in [(-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (-3440.0, -1300.0)] {
                let pose = Pose::new(t, a, way, f.s, f.o);
                for (x, y) in shapes.iter().flat_map(Prism::ends).map(|p| pose.at(p)) {
                    assert!(x >= -1e-3 && x <= 398.0 + 1e-3 && y >= -1e-3 && y <= f.h + 1e-3, "{t} {a} {way:?}: {x} {y} in 398 x {}", f.h);
                }
            }
        }
        // The body at rest sits in the bottom-right of its room (the room's spare is up
        // and left, where it turns).
        let pose = Pose::new(0.0, 0.0, (-1.0, -1.0), f.s, f.o);
        let corner = pose.at(back().at((W, H)));
        assert!(corner.0 > 398.0 * 0.7 && corner.1 > f.h * 0.7, "{corner:?}");
        // At rest as far from its room's right as from its bottom, so from the frame's two
        // edges in the corner (his ask 2026-11-27: "make the gap even"). A tuned turn that
        // breaks this needs the room shared out again.
        let (right, bottom) = shapes.iter().flat_map(Prism::ends).map(|p| pose.at(p)).fold((0.0f32, 0.0f32), |(r, b), (x, y)| (r.max(x), b.max(y)));
        assert!(((398.0 - right) - (f.h - bottom)).abs() < 1.0, "right spare {} bottom spare {}", 398.0 - right, f.h - bottom);
    }

    #[test]
    fn presses_find_their_parts() {
        let f = fit(398.0);
        let pose = Pose::new(0.0, 0.0, (-1.0, -1.0), f.s, f.o);
        let on = |p: P| pose.at(back().at(p));
        assert_eq!(hit(&pose, on(RECORD)), Some(Part::Record));
        assert_eq!(hit(&pose, on(FUNC)), Some(Part::Func));
        assert_eq!(hit(&pose, on(RING)), Some(Part::Set));
        assert_eq!(hit(&pose, on((RING.0 - 7.0, RING.1))), Some(Part::Left));
        assert_eq!(hit(&pose, on((RING.0 + 7.0, RING.1))), Some(Part::Right));
        assert_eq!(hit(&pose, on((40.0, 30.0))), None);
        // The dial sticks up over the top edge, the shutter too.
        assert_eq!(hit(&pose, on((DIAL.0, -2.0))), Some(Part::Dial));
        assert_eq!(hit(&pose, on((SHUTTER.0, -1.5))), Some(Part::Shutter));
        assert!(on_top(&pose, on((DIAL.0, -2.0))) && on_top(&pose, on((40.0, 3.0))) && !on_top(&pose, on((40.0, 30.0))));
    }

    /// The camera drawn by its own paint, its flash up, into PNGs (premultiplied) to set
    /// beside his Canon photos: a flash up on screen needs his click on the shutter.
    #[test]
    #[ignore = "MP_CAMERA_PHOTOS=<folder> cargo test --release -p mp-shell photos -- --ignored"]
    fn photos() {
        let dir = std::env::var("MP_CAMERA_PHOTOS").expect("MP_CAMERA_PHOTOS: a folder");
        let look = Look {
            mode: 0,
            screen: Screen::Mode("Ready"),
            aim: true,
            wait: false,
            flash: true,
            locked: false,
            off: Vec::new(),
            lamp: true,
            middle: Point::ORIGIN,
            accent: Color::from_rgb8(0xf8, 0xb6, 0xb5),
            on_accent: Color::from_rgb8(0x61, 0x33, 0x33),
        };
        let camera = Camera { look, fit: fit(398.0), width: 398.0, on: Box::new(|_| None::<()>) };
        let mut tree = Widget::<(), Theme, Renderer>::state(&camera);
        let st = tree.downcast_mut::<State>();
        art(&mut st.art, &camera.look, camera.fit.s);
        let (now, w, h) = (Instant::now() + Duration::from_secs(1), 398, camera.fit.h as u32);
        // The way to the middle of the smaller screen from its corner.
        for (name, tipped, aimed) in [("rest", 0.0, 0.0), ("aimed", 0.0, AIM), ("tipped", TIP, 0.0), ("both", TIP, AIM)] {
            let pose = Pose::new(tipped, aimed, (-760.0, -410.0), camera.fit.s, camera.fit.o);
            let rgba: Vec<u8> = camera.paint(st, &pose, 0.0, now, w, h).iter().flat_map(|p| p.to_be_bytes()).collect::<Vec<_>>().chunks(4).flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
            ::image::save_buffer(format!("{dir}/{name}.png"), &rgba, w, h, ::image::ExtendedColorType::Rgba8).expect("a PNG");
        }
    }

    #[test]
    fn the_flash_waits_for_the_turn_then_goes_out_and_back() {
        // A second on: a new `Tween` counts as moving for its length from when it is made.
        let t0 = Instant::now() + Duration::from_secs(1);
        let ms = |k: u64| t0 + Duration::from_millis(k);
        // The flash's own move, read off its spring (10 ms after it rests: a picture later).
        let d = SPATIAL_FAST.duration().as_millis() as u64 + 10;
        let mut f = Flash::new(false, false, false);
        assert!(f.step(false, false, false, false, t0), "nothing owed at rest");
        // A shot: the turn starts; the flash waits for it.
        assert!(!f.step(true, true, false, true, ms(10)));
        assert!(!f.step(true, true, false, true, ms(400)) && f.up.value(ms(400)) == 0.0, "not out while turning");
        // The turn ends: out, then back in, then done.
        assert!(!f.step(true, true, false, false, ms(500)));
        assert!(f.up.value(ms(700)) > 0.5);
        assert!(!f.step(true, true, false, false, ms(500 + d)), "going back in");
        assert!(f.step(true, true, false, false, ms(500 + 2 * d)), "done once in");
        // A recording: out once turned, done once out, held out while it runs (his ask
        // 2026-11-28), in on the stop, and only then may the camera turn back.
        let mut f = Flash::new(false, false, false);
        f.step(true, true, true, true, ms(10));
        assert!(!f.step(true, true, true, false, ms(500)));
        assert!(f.step(true, true, true, false, ms(500 + d)), "done once out");
        assert!(f.step(true, false, true, false, ms(2000)) && f.up.value(ms(2000)) == 1.0, "held out");
        assert!(!f.step(false, false, false, false, ms(3000)) && f.showing(ms(3000)), "going in");
        assert!(f.step(false, false, false, false, ms(3000 + d)) && !f.showing(ms(3000 + d)), "in");
        // Opened on a running recording: out already; a shot then waits for nothing.
        let mut f = Flash::new(true, false, true);
        assert!(f.up.value(t0) == 1.0 && f.step(true, true, true, false, t0));
        // Turned back (stopped) before it came out: nothing owed.
        let mut f = Flash::new(false, false, false);
        f.step(true, false, false, true, t0);
        assert!(f.step(false, false, false, true, ms(100)));
    }
}
