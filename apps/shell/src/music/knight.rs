//! The knight who pushes the playback bar's minecart (his ask 2026-11-21: "change the
//! soldier into a knight: https://www.flaticon.com/free-icon/knight_3943784 specifically.
//! pushing the cart while holding his sword over his shoulder"). His top half IS that icon,
//! "Knight" by Maxicons from Flaticon (its free licence asks for the credit: the repo's
//! README and `assets/knight.svg`), traced to clean outlines (`assets/knight.svg`, potrace)
//! after a hand-drawn copy "doesnt look the same as the source": his picks "Use the
//! Flaticon drawing itself", its dark lines in the bar's colour and its light insides
//! cleared, so what lies behind him (his legs, the cart) never shows through. The icon
//! stops at his waist, so his legs are drawn in its way (his pick "Armour legs to match"):
//! plates outlined as thick as its lines, a round knee plate, metal shoes. He stands as on
//! the icon, turned toward us, sword on his shoulder rising back over the cart, his
//! shoulder-plate side against the cart. Before him a WW2 GI with a bazooka pushed it
//! (`1eb4a43`).
//!
//! The cart is the bar's handle made into one (his ask 2026-11-21: "tall enough to be up
//! against the solider's back but short enough to have the bazooka be held above it"), and
//! he drives it backward with his legs, facing the wave. His picks (2026-11-21): the bar's
//! own colour (`accent`, as the wave), feet on the handle's foot, about the GI's height. He
//! steps on Caelestia's motion: each foot swings on FastSpatial and each landing settles on
//! its jelly spring (`blob::Jelly`'s stiffness and damping), all on his own clock, which
//! runs only while the song plays, so a pause freezes him mid-step as the wave slows to a
//! stop.
//!
//! The figure's own grid: he faces +x, y down, the ground at y 0; drawn mirrored, so on
//! screen he faces left with the cart behind him, his side measured onto its near side.
//! Playback Knight plan steps 1-2: designed and filmed here, not wired into the bar yet.
// Design stage: nothing outside his film draws him yet.
#![allow(dead_code)]

use std::cell::RefCell;
use std::f32::consts::PI;
use std::rc::Rc;

use mp_ui::blob::Jelly;
use mp_ui::motion::SPATIAL_FAST;
use resvg::usvg;
use tiny_skia::{BlendMode, Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Point, Stroke, Transform};

/// Pixels a grid step: about 30 tall beside the handle's 36 (his pick 2026-11-21:
/// "slightly shorter than frame 6 (the bar needs to look a bit larger than him to give
/// off that its heavy)"; frame 6 was 2).
pub const SCALE: f32 = 1.8;

/// The icon (`assets/knight.svg`, its 512 grid, y down), grid steps an icon dot, so his
/// helm's top stands about where the GI's helmet did; the spot on it laid on his hip: the
/// middle of the arch under his faulds, between his legs.
const BUST: f32 = 0.0243;
const BUST_HIP: (f32, f32) = (265.0, 470.0);
/// His legs in the icon's way: a plate's width (outlined as thick as the icon's lines come
/// out, `Bust::line`), and how far the round knee plate stands past the plate's outline.
const PLATE: f32 = 2.3;
const KNEE: f32 = 0.1;
/// Where each leg grows from, along x from his hip, the far one first: turned toward us,
/// his far hip sits a little toward his back.
const HIPS: [f32; 2] = [-1.0, 0.0];
/// The gap the cart's parts are set off by (Boxicons'), and the gap left between him and
/// the cart: half a gap, so the two read as pressed together yet stay two shapes.
const CUT: f32 = 0.6;
const PRESS: f32 = 0.3;
const THIGH: f32 = 5.0;
const SHIN: f32 = 5.0;
const BOOT: f32 = 1.7;

/// Where his parts are, in the figure's grid.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub hip: Point,
    /// The ankles, the far leg first.
    pub ankles: [Point; 2],
    /// Each boot's tilt from flat, toe down +.
    pub toes: [f32; 2],
}

fn p(x: f32, y: f32) -> Point {
    Point::from_xy(x, y)
}

/// One push cycle, two steps, in seconds of his own clock (his pick 2026-11-21 "slower,
/// heavier": 1.6 first).
pub const CYCLE: f32 = 2.2;
/// The share of a cycle a foot is in the air (short: he strains on planted feet and
/// shuffles each one on quickly): the far foot lifts at 0, the near at half.
const SWING: f32 = 0.3;
/// Where a foot lands (near his body) and where it lifts off (pushed out ahead of him as
/// he drives back).
const NEAR: f32 = 9.0;
const FAR: f32 = 12.4;
/// How high a swinging ankle rises: low, a shuffle (his ask: 2.4 shot the legs up too high).
const LIFT: f32 = 1.1;
/// How a heavy push is done (his ask 2026-11-21 "research how this would be done in real
/// life"): body set flat on the load, hips low and level ("rising hips waste force"),
/// short steps, a steady push, the bent legs doing the driving, the hips dropping only a
/// little as each foot takes the weight: each landing settles his hips this far and back
/// on the spring.
const SINK: f32 = 0.4;
/// Hips low, a wall sit against the cart.
const HIP: (f32, f32) = (4.5, -6.2);

/// The minecart, drawn from his photo (`images.jpg`, 2026-11-21: an old ore car, "use
/// that as reference for the minecart"). Its rim's height off the floor, in grid steps:
/// level with his upper body, so he leans on its box and his sword rides over it. Every
/// other size is the photo's share of that height: the box's width at its rim and its
/// depth, how far its sides lean out a step up (5 degrees), the band round its rim and the
/// strap down its middle, its corners; under it the frame's beam (its bottom and top, its
/// share of the box's width) on a middle pivot (its share of the width), and two spoked
/// wheels close together (`AXLE` either side of the middle).
const RIM: f32 = 11.3;
pub const CART: f32 = 1.04 * RIM;
const BOX: f32 = 0.55 * RIM;
const FLARE: f32 = 0.087;
const BAND: f32 = 0.1 * RIM;
const STRAP: f32 = 0.11 * RIM;
const ROUND: f32 = 0.6;
const BEAM: (f32, f32, f32) = (0.22 * RIM, 0.34 * RIM, 0.76);
const PIVOT: f32 = 0.2;
const WHEEL: f32 = 0.135 * RIM;
const AXLE: f32 = 0.19 * RIM;

/// The icon's line, measured on it (the commonest dark run straight across a line between
/// two light parts, in its dots), and the thinnest a line may come out, in pixels: drawn
/// at true size its 11 would be half a pixel and fade.
const ICON_LINE: f32 = 11.0;
const MIN_LINE: f32 = 1.0;

/// The icon drawn bold enough for a size, and its far right edge on each of its rows (in
/// its dots, measured on it drawn at its own size; none where a row holds nothing): what
/// meets the cart.
struct Bust {
    tree: usvg::Tree,
    edges: Vec<Option<f32>>,
    /// Its line as drawn, in grid steps: its legs are outlined this thick.
    line: f32,
}

/// The icon for `scale` pixels a grid step, read once per boldness: where its lines would
/// come out under `MIN_LINE`, every light inside shrinks and its outline grows by half the
/// shortfall (a stroke of it round every shape), as small icons are thickened.
fn bust_at(scale: f32) -> Rc<Bust> {
    thread_local! {
        static MADE: RefCell<Vec<(f32, Rc<Bust>)>> = const { RefCell::new(Vec::new()) };
    }
    let grow = (MIN_LINE / (scale * BUST) - ICON_LINE).max(0.0).round();
    MADE.with(|made| {
        if let Some((_, b)) = made.borrow().iter().find(|(g, _)| *g == grow) {
            return b.clone();
        }
        // Its shapes sit in a group scaled by 0.1: a width in its dots is ten in theirs.
        let svg = String::from_utf8_lossy(include_bytes!("../../assets/knight.svg"))
            .replace("stroke=\"none\"", &format!("stroke=\"#000000\" stroke-width=\"{}\"", grow * 10.0));
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("bundled knight");
        let size = tree.size();
        let (w, h) = (size.width().ceil() as u32, size.height().ceil() as u32);
        let mut px = resvg::tiny_skia::Pixmap::new(w, h).expect("icon size");
        resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut px.as_mut());
        let data = px.data();
        let edges = (0..h as usize)
            .map(|y| {
                (0..w as usize).rev().find_map(|x| {
                    let a = data[(y * w as usize + x) * 4 + 3];
                    (a > 0).then(|| x as f32 + a as f32 / 255.0)
                })
            })
            .collect();
        let b = Rc::new(Bust { tree, edges, line: (ICON_LINE + grow) * BUST });
        made.borrow_mut().push((grow, b.clone()));
        b
    })
}

/// Caelestia's jelly spring (`BlobRect`'s, `blob::Jelly`) answering a jump from 0 to 1,
/// `t` seconds on: past 1 by about 12%, then back.
fn spring(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let w = Jelly::STIFFNESS.sqrt();
    let z = Jelly::DAMPING / (2.0 * w);
    let wd = w * (1.0 - z * z).sqrt();
    1.0 - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

/// A foot `phase` (0 to 1) through its cycle, 0 = lift-off: its ankle and its toe's tilt.
fn foot(phase: f32) -> (Point, f32) {
    if phase < SWING {
        // In the air: drawn back under him on FastSpatial's curve (it reaches a touch
        // past and settles as it comes down), in a low arch, the toe dipping.
        let t = phase / SWING;
        let x = FAR + (NEAR - FAR) * SPATIAL_FAST.at(t);
        (p(x, -1.0 - LIFT * (t * PI).sin()), 20.0 * (t * PI).sin())
    } else {
        // On the ground: pushed out ahead of him evenly as he drives back.
        let t = (phase - SWING) / (1.0 - SWING);
        (p(NEAR + (FAR - NEAR) * t, -1.0), 0.0)
    }
}

/// His pose `clock` seconds into pushing.
pub fn pose(clock: f32) -> Pose {
    let phase = (clock / CYCLE).rem_euclid(1.0);
    let (far, far_toe) = foot(phase);
    let (near, near_toe) = foot((phase + 0.5).rem_euclid(1.0));
    // A foot lands every half cycle (at SWING and SWING + 0.5): the body takes the
    // weight, then from halfway to the next landing drives again, each on the spring.
    let since = (phase - SWING).rem_euclid(0.5) * CYCLE;
    let give = spring(since) - spring(since - CYCLE / 4.0);
    Pose { hip: p(HIP.0, HIP.1 + SINK * give), ankles: [far, near], toes: [far_toe, near_toe] }
}

/// The middle joint of a two-part limb from `root` toward `end` (parts `a`, `b`), on
/// the side `pick` prefers, and where its end lands (short of `end` past its reach).
fn joint(root: Point, end: Point, a: f32, b: f32, pick: impl Fn(Point, Point) -> bool) -> (Point, Point) {
    let (dx, dy) = (end.x - root.x, end.y - root.y);
    let far = (dx * dx + dy * dy).sqrt().max(1e-3);
    let d = far.clamp((a - b).abs() + 1e-3, a + b - 1e-3);
    let end = p(root.x + dx / far * d, root.y + dy / far * d);
    let base = dy.atan2(dx);
    let off = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0).acos();
    let at = |t: f32| p(root.x + a * t.cos(), root.y + a * t.sin());
    let (one, two) = (at(base + off), at(base - off));
    (if pick(one, two) { one } else { two }, end)
}

/// Leg `i` (the far one first): its hip, knee, ankle and toe.
fn leg(pose: &Pose, i: usize) -> (Point, Point, Point, Point) {
    let hip = p(pose.hip.x + HIPS[i], pose.hip.y);
    let (knee, ankle) = joint(hip, pose.ankles[i], THIGH, SHIN, |a, b| a.x > b.x);
    let t = pose.toes[i].to_radians();
    let toe = p(ankle.x + BOOT * t.cos(), ankle.y + BOOT * t.sin());
    (hip, knee, ankle, toe)
}

fn line(points: &[Point]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(points[0].x, points[0].y);
    for q in &points[1..] {
        b.line_to(q.x, q.y);
    }
    b.finish()
}

fn shut(points: &[Point]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(points[0].x, points[0].y);
    for q in &points[1..] {
        b.line_to(q.x, q.y);
    }
    b.close();
    b.finish()
}

/// A box with round corners: its top two `top` round, its bottom two `bottom`.
fn rounded(x: f32, y: f32, w: f32, h: f32, top: f32, bottom: f32) -> Option<Path> {
    let (t, d) = (top.min(w / 2.0).min(h / 2.0), bottom.min(w / 2.0).min(h / 2.0));
    let (kt, kd) = (0.552_284_8 * t, 0.552_284_8 * d);
    let mut b = PathBuilder::new();
    b.move_to(x + t, y);
    b.line_to(x + w - t, y);
    b.cubic_to(x + w - t + kt, y, x + w, y + t - kt, x + w, y + t);
    b.line_to(x + w, y + h - d);
    b.cubic_to(x + w, y + h - d + kd, x + w - d + kd, y + h, x + w - d, y + h);
    b.line_to(x + d, y + h);
    b.cubic_to(x + d - kd, y + h, x, y + h - d + kd, x, y + h - d);
    b.line_to(x, y + t);
    b.cubic_to(x, y + t - kt, x + t - kt, y, x + t, y);
    b.close();
    b.finish()
}

/// The icon's frame in his figure's grid: its dots to grid steps, its hip spot on `hip`,
/// mirrored, so the figure's own mirroring shows it the way it was drawn.
fn bust(hip: Point) -> Transform {
    Transform::from_row(-BUST, 0.0, 0.0, BUST, hip.x + BUST_HIP.0 * BUST, hip.y - BUST_HIP.1 * BUST)
}

/// Where the cart's near rim corner sits on his grid's x: his far right edge on screen
/// (the icon's, measured row by row; never his legs) laid onto the slanted side of the
/// cart's box, `PRESS` off. Only rows level with the box count: above its rim he may lean
/// over it, below it the frame and wheels sit further in.
fn place(pose: &Pose, bust: &Bust) -> f32 {
    let (top, bottom) = (-RIM, BOX - RIM);
    let mut least = f32::INFINITY;
    for (v, edge) in bust.edges.iter().enumerate() {
        let Some(u) = edge else { continue };
        let y = pose.hip.y + (v as f32 + 0.5 - BUST_HIP.1) * BUST;
        if (top..=bottom).contains(&y) {
            // How close the edge is to the near side: x less the side's lean back at its height.
            least = least.min(pose.hip.x - (u - BUST_HIP.0) * BUST + FLARE * y);
        }
    }
    least + FLARE * RIM - PRESS
}

/// How far ahead of the cart's near rim corner his front toe ever reaches (grid steps),
/// measured over one push: where the wave ends, the same spot all through his steps so
/// it never jumps with them; `scale` pixels a grid step, as drawn.
pub fn reach(scale: f32) -> f32 {
    let bust = bust_at(scale);
    (0..240)
        .map(|i| {
            let pose = pose(i as f32 / 240.0 * CYCLE);
            let corner = place(&pose, &bust);
            (0..2).map(|k| leg(&pose, k).3.x + PLATE / 2.0 + bust.line - corner).fold(f32::MIN, f32::max)
        })
        .fold(f32::MIN, f32::max)
}

struct Pen<'a> {
    px: &'a mut Pixmap,
    ts: Transform,
    ink: Paint<'static>,
    clear: Paint<'static>,
}

impl Pen<'_> {
    fn stroke(&mut self, path: &Path, width: f32, erase: bool) {
        let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        let paint = if erase { &self.clear } else { &self.ink };
        self.px.stroke_path(path, paint, &s, self.ts, None);
    }

    fn fill(&mut self, path: &Path, erase: bool) {
        let paint = if erase { &self.clear } else { &self.ink };
        self.px.fill_path(path, paint, FillRule::Winding, self.ts, None);
    }

    /// A filled shape with the gap cut round it first.
    fn shape(&mut self, path: &Path) {
        self.fill(path, true);
        self.stroke(path, 2.0 * CUT, true);
        self.fill(path, false);
    }
}

/// The minecart, its near rim corner at x `corner` on his grid, as on his photo: a box
/// whose sides lean out a little, the band round its rim and the strap down its middle
/// each marked off by a gap; under it, set off by a gap, a frame on a middle pivot; two
/// spoked wheels (a ring round a hub) on the floor, set off from the frame by a gap.
fn cart(pen: &mut Pen, corner: f32) {
    // Into the cart from its near side (`u`) and up from the floor (`v`).
    let q = |u: f32, v: f32| p(corner - u, -v);
    // A box `u0` to `u1` across, `v0` to `v1` up, its corners `r` round.
    let block = |u0: f32, u1: f32, v0: f32, v1: f32, r: f32| rounded(corner - u1, -v1, u1 - u0, v1 - v0, r, r);
    let (foot, r) = (RIM - BOX, ROUND);
    // The box, its corners rounded by a round-joined stroke round one `ROUND` inside it.
    let (top, low) = (FLARE * r + r, FLARE * (BOX - r) + r);
    if let Some(body) = shut(&[q(top, RIM - r), q(CART - top, RIM - r), q(CART - low, foot + r), q(low, foot + r)]) {
        pen.fill(&body, false);
        pen.stroke(&body, 2.0 * r, false);
    }
    let band = RIM - BAND;
    let inset = FLARE * BAND + CUT / 2.0;
    let mid = CART / 2.0;
    let gaps = [
        [q(inset, band), q(CART - inset, band)],
        [q(mid - STRAP / 2.0, band), q(mid - STRAP / 2.0, foot + CUT)],
        [q(mid + STRAP / 2.0, band), q(mid + STRAP / 2.0, foot + CUT)],
    ];
    for gap in &gaps {
        if let Some(gap) = line(gap) {
            pen.stroke(&gap, CUT, true);
        }
    }
    // The frame: a beam under the box, joined to it by the pivot in its middle.
    let (low, high, wide) = BEAM;
    let (beam, pivot) = (CART * wide / 2.0, CART * PIVOT / 2.0);
    for part in [block(mid - beam, mid + beam, low, high, (high - low) / 2.0), block(mid - pivot, mid + pivot, high - 0.1, foot + 0.1, 0.2)] {
        if let Some(part) = part {
            pen.fill(&part, false);
        }
    }
    for u in [mid - AXLE, mid + AXLE] {
        let circle = |r: f32| PathBuilder::from_circle(corner - u, -WHEEL, r);
        if let (Some(wheel), Some(hole), Some(hub)) = (circle(WHEEL), circle(WHEEL * 0.55), circle(WHEEL * 0.28)) {
            pen.shape(&wheel);
            pen.fill(&hole, true);
            pen.fill(&hub, false);
        }
    }
}

/// A line `width` thick across a plate from `a` toward `b`, `t` of the way along.
fn across(pen: &mut Pen, a: Point, b: Point, t: f32, width: f32) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (nx, ny) = (-dy / len * PLATE / 2.0, dx / len * PLATE / 2.0);
    let c = p(a.x + dx * t, a.y + dy * t);
    if let Some(l) = line(&[p(c.x - nx, c.y - ny), p(c.x + nx, c.y + ny)]) {
        pen.stroke(&l, width, false);
    }
}

/// Leg `i` in the icon's way: one plate from hip to toe outlined `width` thick, its inside
/// cleared (hiding what lies behind it), a line across at the ankle (the greave's foot)
/// and across the foot (the sabaton's lame), the round knee plate over the joint.
fn armour_leg(pen: &mut Pen, pose: &Pose, i: usize, width: f32) {
    let (hip, knee, ankle, toe) = leg(pose, i);
    if let Some(path) = line(&[hip, knee, ankle, toe]) {
        pen.stroke(&path, PLATE + 2.0 * width, false);
        pen.stroke(&path, PLATE, true);
    }
    across(pen, ankle, knee, 0.0, width);
    across(pen, ankle, toe, 0.55, width);
    if let Some(cap) = PathBuilder::from_circle(knee.x, knee.y, PLATE / 2.0 + width / 2.0 + KNEE) {
        pen.fill(&cap, true);
        pen.stroke(&cap, width, false);
    }
}

/// Draws the cart and him into `px`: the cart's near rim corner at `at.0`, its wheels on
/// the floor at `at.1`; him facing left, his side on its near side; `scale` pixels a grid
/// step, in `colour`.
pub fn draw(px: &mut Pixmap, at: (f32, f32), scale: f32, pose: &Pose, colour: Color) {
    let bust_icon = bust_at(scale);
    let corner = place(pose, &bust_icon);
    let mut ink = Paint { anti_alias: true, ..Paint::default() };
    ink.set_color(colour);
    let clear = Paint { anti_alias: true, blend_mode: BlendMode::Clear, ..Paint::default() };
    let ts = Transform::from_row(-scale, 0.0, 0.0, scale, at.0 + corner * scale, at.1);
    let mut pen = Pen { px, ts, ink, clear };
    // Back to front: the cart, his far leg, his near leg, his top half.
    cart(&mut pen, corner);
    armour_leg(&mut pen, pose, 0, bust_icon.line);
    armour_leg(&mut pen, pose, 1, bust_icon.line);

    // The icon drawn through his frame, then laid on: its dark lines in `colour`, its
    // light insides (and its edge) clearing what lies under them.
    let t = bust(pose.hip).post_concat(ts);
    let mut icon_px = resvg::tiny_skia::Pixmap::new(pen.px.width(), pen.px.height()).expect("picture size");
    resvg::render(&bust_icon.tree, resvg::tiny_skia::Transform::from_row(t.sx, t.ky, t.kx, t.sy, t.tx, t.ty), &mut icon_px.as_mut());
    let c = colour.premultiply().to_color_u8();
    let c = [c.red(), c.green(), c.blue(), c.alpha()];
    for (d, s) in pen.px.data_mut().chunks_exact_mut(4).zip(icon_px.data().chunks_exact(4)) {
        if s[3] == 0 {
            continue;
        }
        // Its own cover, and how much of it is dark line (a premultiplied grey: the cover
        // less the white in it).
        let (cover, dark) = (s[3] as f32 / 255.0, (s[3] as f32 - s[0] as f32) / 255.0);
        for k in 0..4 {
            d[k] = (dark * c[k] as f32 + d[k] as f32 * (1.0 - cover)).round().min(255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use iced::time::Instant;
    use mp_ui::motion::{SPATIAL, Tween};
    use tiny_skia::{FilterQuality, IntRect, PixmapPaint};

    use super::*;
    use crate::music::wavy;

    fn colour(c: iced::Color) -> Color {
        Color::from_rgba(c.r, c.g, c.b, c.a).unwrap_or(Color::BLACK)
    }

    /// `pic` (the bar's premultiplied `0xAARRGGBB`, `w` a row) over `px` at `dy`, only
    /// its columns in `cols`.
    fn over(px: &mut Pixmap, pic: &[u32], w: usize, dy: usize, cols: std::ops::Range<usize>) {
        let width = px.width() as usize;
        let data = px.data_mut();
        for (i, &s) in pic.iter().enumerate() {
            let (x, y) = (i % w, i / w + dy);
            if !cols.contains(&x) {
                continue;
            }
            let a = (s >> 24) as f32 / 255.0;
            let o = (y * width + x) * 4;
            for (k, shift) in [16, 8, 0].into_iter().enumerate() {
                data[o + k] = (((s >> shift) & 0xff) as f32 + data[o + k] as f32 * (1.0 - a)).round().min(255.0) as u8;
            }
            data[o + 3] = 255;
        }
    }

    /// One picture as the music box would show it: the real bar at real size (today's
    /// wave up to `reach` ahead of the cart, and the rest of the bar from a gap past the
    /// cart, `wavy::paint`; the handle it stands in for left out), the cart's near rim
    /// corner at `contact`, and a 4x look at him and the cart beside it.
    fn shot(c: &mp_ui::colours::Colours, pose: &Pose, contact: f32, wave: f32, zx: i32, reach: f32) -> Pixmap {
        let (sw, sh, top) = (260usize, 48usize, 3usize);
        let (zoom, zw) = (4.0f32, 96u32);
        let length = sw as f32 - wavy::HANDLE - wavy::GAP;
        let mut strip = Pixmap::new(sw as u32, sh as u32).unwrap();
        strip.fill(colour(c.ground));
        let end = (contact - reach * SCALE - 2.0).max(0.0);
        over(&mut strip, &wavy::paint(sw as f32, end / length, wavy::TALL, wave, c, true), sw, top, 0..end.ceil() as usize);
        let rest = contact + CART * SCALE + wavy::GAP;
        let filled = rest - wavy::GAP - wavy::HANDLE - wavy::GAP;
        over(&mut strip, &wavy::paint(sw as f32, filled / length, wavy::TALL, wave, c, true), sw, top, rest.ceil() as usize..sw);
        let mut man = Pixmap::new(sw as u32, sh as u32).unwrap();
        let floor = top as f32 + wavy::HELD / 2.0 + wavy::TALL / 2.0;
        draw(&mut man, (contact, floor), SCALE, pose, colour(c.accent));
        strip.draw_pixmap(0, 0, man.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let mut shot = Pixmap::new(16 + sw as u32 + 24 + zw * zoom as u32 + 16, 16 + sh as u32 * zoom as u32 + 16).unwrap();
        shot.fill(colour(c.frame));
        shot.draw_pixmap(16, (shot.height() as i32 - sh as i32) / 2, strip.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let near = strip.clone_rect(IntRect::from_xywh(zx, 0, zw, sh as u32).unwrap()).unwrap();
        let nearest = PixmapPaint { quality: FilterQuality::Nearest, ..PixmapPaint::default() };
        shot.draw_pixmap(0, 0, near.as_ref(), &nearest, Transform::from_row(zoom, 0.0, 0.0, zoom, 16.0 + sw as f32 + 24.0, 16.0), None);
        shot
    }

    fn folder() -> PathBuf {
        PathBuf::from(std::env::var_os("MP_TEST_PICTURES").expect("MP_TEST_PICTURES: the folder for the pictures"))
    }

    /// Him and the cart mid-stride (`still.png`).
    #[test]
    #[ignore]
    fn still() {
        let c = mp_ui::colours::load();
        shot(&c, &pose(0.6), 190.0, 0.0, 190 - 56, reach(SCALE)).save_png(folder().join("still.png")).unwrap();
    }

    /// Him and the cart large, every shape plain (`big.png`).
    #[test]
    #[ignore]
    fn big() {
        let c = mp_ui::colours::load();
        let mut px = Pixmap::new(560, 300).unwrap();
        px.fill(colour(c.ground));
        let mut man = Pixmap::new(560, 300).unwrap();
        draw(&mut man, (330.0, 280.0), 12.0, &pose(0.6), colour(c.accent));
        px.draw_pixmap(0, 0, man.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        px.save_png(folder().join("big.png")).unwrap();
    }

    /// His push filmed (Playback Knight plan step 2), 60 pictures a second: 4 s playing,
    /// a pause (he slows to a freeze with the wave), 2 s still, 3 s playing again; the
    /// cart creeps on as a 3-minute song's handle does. `MP_TEST_PICTURES=<folder> cargo
    /// test --release -p mp-shell film -- --ignored` writes `film-0000.png` on.
    #[test]
    #[ignore]
    fn film() {
        let c = mp_ui::colours::load();
        let dir = folder();
        let reach = reach(SCALE);
        let fps = 60usize;
        let dt = 1.0 / fps as f32;
        // A 3-minute song over a ~330-wide bar.
        let creep = 330.0 / 180.0;
        let start = 190.0f32;
        let t0 = Instant::now();
        let mut speed = Tween::new(1.0, SPATIAL);
        let (mut clock, mut wave, mut contact) = (0.0f32, 0.0f32, start);
        for i in 0..9 * fps {
            let (t, now) = (i as f32 * dt, t0 + Duration::from_secs_f32(i as f32 * dt));
            let playing = !(4.0..6.0).contains(&t);
            speed.go(if playing { 1.0 } else { 0.0 }, now);
            let s = speed.value(now).clamp(0.0, 1.0);
            if i > 0 {
                clock += s * dt;
                wave = (wave + s * dt / wavy::WAVE).fract();
                if playing {
                    contact += creep * dt;
                }
            }
            shot(&c, &pose(clock), contact, wave, start as i32 - 56, reach).save_png(dir.join(format!("film-{i:04}.png"))).unwrap();
        }
    }
}
