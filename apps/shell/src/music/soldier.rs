//! The soldier who pushes the playback bar's minecart (his ask 2026-11-21: "an army
//! soldier (world war 2 inspired (their outfit)) ... pushing it as if its super heavy
//! (head down, legs doing a lot of work)", 2D, "boxicons style (make him look like an
//! icon)"). Drawn the way Boxicons draws its people (`bx-walking`, `bx-running`, v3
//! Filled): one colour on a 24 grid, a round head set off by a gap, limbs 2 wide with
//! round ends, a gap cut round a part wherever it lies over another. An American GI's
//! outline: the M1 helmet (a round dome, a short brim), a web belt and canteen, cuffs, canvas
//! leggings over the boots, and the first bazooka, the M1, drawn from his photo
//! (`Soldier_with_Bazooka_M1.jpg`, his ask 2026-11-21: "it has a different front and
//! different back ... extends past his back a bit more"; "we'll do more with the rocket
//! launcher after"). His back is against a minecart, the bar's handle made into one (his
//! ask 2026-11-21: "tall enough to be up against the solider's back but short enough to
//! have the bazooka be held above it"), and he drives it backward with his legs, facing
//! the wave.
//!
//! His picks on the design sheet (2026-11-21): the bar's own colour (`accent`, as the
//! wave), feet on the handle's foot, no rifle, a little shorter than the handle was
//! (`SCALE`). He steps on Caelestia's motion: each foot swings on FastSpatial and each
//! landing settles on its jelly spring (`blob::Jelly`'s stiffness and damping), all on
//! his own clock, which runs only while the song plays, so a pause freezes him mid-step
//! as the wave slows to a stop.
//!
//! The figure's own grid: he faces +x, y down, the ground at y 0; drawn mirrored, so on
//! screen he faces left with the cart behind him, his back measured onto its near side.
//! Playback Soldier plan steps 1-2: designed and filmed here, not wired into the bar yet.
// Design stage: nothing outside his film draws him yet.
#![allow(dead_code)]

use std::f32::consts::PI;

use mp_ui::blob::Jelly;
use mp_ui::motion::SPATIAL_FAST;
use tiny_skia::{BlendMode, Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Point, Stroke, Transform};

/// Pixels a grid step: about 30 tall beside the handle's 36 (his pick 2026-11-21:
/// "slightly shorter than frame 6 (the bar needs to look a bit larger than him to give
/// off that its heavy)"; frame 6 was 2).
pub const SCALE: f32 = 1.8;

/// Boxicons' limb width; the body a little wider.
const LIMB: f32 = 2.0;
const BODY: f32 = 2.6;
/// The leggings, a touch wider than the leg they wrap.
const WRAP: f32 = 2.3;
/// The gap cut round a part that lies over another.
const CUT: f32 = 0.6;
/// The gap left between his back and the cart: half a cut, so the two read as pressed
/// together yet stay two shapes (a whole cut read as "his backpack still isnt up against
/// it"; the pack went after, his ask).
const PRESS: f32 = 0.3;
const THIGH: f32 = 5.0;
const SHIN: f32 = 5.0;
const TORSO: f32 = 6.0;
const UPPER_ARM: f32 = 3.6;
const FOREARM: f32 = 3.4;
const NECK: f32 = 3.0;
const HEAD: f32 = 2.1;
const BOOT: f32 = 1.7;
/// His kit in his body's frame (the hip at 0, up the spine = -y, his front = +x): the web
/// belt's two edges, the canteen on his hip (its box: left, top, width, height), and how
/// far up his forearm the cuff sits.
const BELT: (f32, f32) = (-0.6, -1.9);
const CANTEEN: (f32, f32, f32, f32) = (-1.0, -0.5, 1.5, 2.4);
const CUFF: f32 = 0.9;

/// Where his parts are, in the figure's grid.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub hip: Point,
    /// The body's lean from upright, in degrees (forward +).
    pub lean: f32,
    /// The neck's lean from upright.
    pub head: f32,
    /// The ankles, the far leg first.
    pub ankles: [Point; 2],
    /// Each boot's tilt from flat, toe down +.
    pub toes: [f32; 2],
    /// The hands, the far one first: his right on the bazooka's trigger grip, his left
    /// reaching out to its front grip (the photo's; the near arm folded to the trigger
    /// grip hid his body).
    pub hands: [Point; 2],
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
/// How a heavy push is done with the back (his ask 2026-11-21 "research how this would be
/// done in real life", after his back came off the cart as he bobbed): back straight and
/// flat on the load, hips low and level ("rising hips waste force"), short steps, a
/// steady push, the bent legs doing the driving, the hips dropping only a little as each
/// foot takes the weight. So his back keeps the cart side's own slant all through, and
/// each landing only settles his hips this far and back on the spring (1.4 with a
/// tipping back was his "more bounce", which lifted his back off the cart).
const SINK: f32 = 0.4;
/// Hips low, a wall sit against the cart, the head tucked down toward his chest.
const HIP: (f32, f32) = (4.5, -6.2);
const TUCK: f32 = 40.0;

/// The bazooka: 54 of a man's ~70 inches, his height being ~18 steps; its width.
const TUBE: f32 = 13.0;
const BORE: f32 = 1.5;
/// Where along it, as shares from its back end measured on his photo, it rests on his
/// shoulder (the wooden shoulder stock spans 0.38 to 0.49), the trigger grip and the
/// front grip.
const REST: f32 = 0.42;
const TRIGGER: f32 = 0.62;
const FORE: f32 = 0.83;
/// Pointed down ahead, in degrees (his ask "tube more level": 34 first, it ran into his
/// arm and legs).
const DIP: f32 = 18.0;

/// The minecart, drawn from his photo (`images.jpg`, 2026-11-21: an old ore car, "use
/// that as reference for the minecart"). Its rim's height off the floor, in grid steps:
/// his upper back, so his back lies on the box and the bazooka rides over it. Every other
/// size is the photo's share of that height: the box's width at its rim and its depth,
/// how far its sides lean out a step up (5 degrees), the band round its rim and the strap
/// down its middle, its corners; under it the frame's beam (its bottom and top, its share
/// of the box's width) on a middle pivot (its share of the width), and two spoked wheels
/// close together (`AXLE` either side of the middle).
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
    // Leaned as the cart's side leans out (its top toward him, so a touch forward), so his
    // back lies flat on it.
    let lean = FLARE.atan().to_degrees();
    let hip = p(HIP.0, HIP.1 + SINK * give);
    let (back, front) = tube(up(hip, lean, TORSO));
    let hands = [on(back, front, TRIGGER * TUBE - 0.15, 1.25), on(back, front, FORE * TUBE - 0.2, 1.3)];
    Pose { hip, lean, head: lean + TUCK, ankles: [far, near], toes: [far_toe, near_toe], hands }
}

/// The bazooka's back and front ends: resting on top of his shoulder at `REST`, pointed
/// `DIP` down ahead.
fn tube(shoulder: Point) -> (Point, Point) {
    let r = DIP.to_radians();
    let (dx, dy) = (r.cos() * TUBE, r.sin() * TUBE);
    let rest = p(shoulder.x, shoulder.y - 1.5);
    (p(rest.x - dx * REST, rest.y - dy * REST), p(rest.x + dx * (1.0 - REST), rest.y + dy * (1.0 - REST)))
}

/// The spot `k` along the bazooka from its back end and `under` below its middle line.
fn on(back: Point, front: Point, k: f32, under: f32) -> Point {
    let (dx, dy) = ((front.x - back.x) / TUBE, (front.y - back.y) / TUBE);
    p(back.x + dx * k - dy * under, back.y + dy * k + dx * under)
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

/// `len` from `from`, leaned `deg` from upright.
fn up(from: Point, deg: f32, len: f32) -> Point {
    let r = deg.to_radians();
    p(from.x + len * r.sin(), from.y - len * r.cos())
}

/// Leg `i` (the far one first): its knee, ankle, toe and the top of its legging.
fn leg(pose: &Pose, i: usize) -> (Point, Point, Point, Point) {
    let (knee, ankle) = joint(pose.hip, pose.ankles[i], THIGH, SHIN, |a, b| a.x > b.x);
    let t = pose.toes[i].to_radians();
    let toe = p(ankle.x + BOOT * t.cos(), ankle.y + BOOT * t.sin());
    // The leggings: the shin's lower 45%, from the ankle up.
    let wrap = p(ankle.x + (knee.x - ankle.x) * 0.45, ankle.y + (knee.y - ankle.y) * 0.45);
    (knee, ankle, toe, wrap)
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

/// The M1 helmet in the head's own frame (its middle at 0, up = -y): the top half of a
/// circle a little wider than the head, sitting low, and a short brim at its foot.
fn helmet() -> Option<Path> {
    let (r, foot) = (2.6, -0.3);
    let k = 0.552_284_8 * r;
    let mut b = PathBuilder::new();
    b.move_to(-r, foot);
    b.cubic_to(-r, foot - k, -k, foot - r, 0.0, foot - r);
    b.cubic_to(k, foot - r, r, foot - k, r, foot);
    b.close();
    b.push_path(&rounded(-3.3, foot - 0.45, 6.6, 0.9, 0.45, 0.45)?);
    b.finish()
}

/// His shoulder, and his face and helmet in place.
fn upper(pose: &Pose) -> (Point, [Option<Path>; 2]) {
    let shoulder = up(pose.hip, pose.lean, TORSO);
    let head = up(shoulder, pose.head, NECK);
    // The head's frame (its middle at 0, up = -y).
    let skull = Transform::from_rotate(pose.head).post_translate(head.x, head.y);
    let face = PathBuilder::from_circle(0.0, 0.0, HEAD).and_then(|s| s.transform(skull));
    let hat = helmet().and_then(|s| s.transform(skull));
    (shoulder, [face, hat])
}

/// Where the cart's near rim corner sits on his grid's x: his back (the body, the head; never the bazooka, which rides over the cart) measured onto the slanted
/// side of the cart's box, `PRESS` off. Only what is level with the box counts: above its
/// rim he may lean over it, below it the frame and wheels sit further in.
fn place(pose: &Pose) -> f32 {
    let (shoulder, parts) = upper(pose);
    let torso = line(&[pose.hip, shoulder]).and_then(|t| t.stroke(&Stroke { width: BODY, line_cap: LineCap::Round, ..Stroke::default() }, 1.0));
    // How close a point is to the near side: x less the side's lean back at its height.
    let near = |q: Point| q.x + FLARE * q.y;
    let (top, bottom) = (-RIM, BOX - RIM);
    let mut least = f32::INFINITY;
    for path in parts.iter().chain([&torso]).flatten() {
        // The outline's control points joined up, each step cut to the box's height.
        for w in path.points().windows(2) {
            let (a, b) = (w[0], w[1]);
            let (mut from, mut to) = (0.0f32, 1.0f32);
            if (b.y - a.y).abs() > 1e-6 {
                let (s, t) = ((top - a.y) / (b.y - a.y), (bottom - a.y) / (b.y - a.y));
                from = from.max(s.min(t));
                to = to.min(s.max(t));
            } else if a.y < top || a.y > bottom {
                continue;
            }
            if from > to {
                continue;
            }
            let at = |t: f32| p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            least = least.min(near(at(from))).min(near(at(to)));
        }
    }
    least + FLARE * RIM - PRESS
}

/// How far ahead of the cart's near rim corner his front toe ever reaches (grid steps),
/// measured over one push: where the wave ends, the same spot all through his steps so
/// it never jumps with them.
pub fn reach() -> f32 {
    (0..240)
        .map(|i| {
            let pose = pose(i as f32 / 240.0 * CYCLE);
            let corner = place(&pose);
            (0..2).map(|k| leg(&pose, k).2.x + LIMB / 2.0 - corner).fold(f32::MIN, f32::max)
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

    /// A limb; `cut_from` (a share of its first part) starts the gap round it there, so
    /// it stays joined to the body where it grows out of it.
    fn limb(&mut self, points: &[Point], width: f32, cut_from: Option<f32>) {
        if let Some(t) = cut_from {
            let (a, b) = (points[0], points[1]);
            let mut rest = vec![p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)];
            rest.extend_from_slice(&points[1..]);
            if let Some(path) = line(&rest) {
                self.stroke(&path, width + 2.0 * CUT, true);
            }
        }
        if let Some(path) = line(points) {
            self.stroke(&path, width, false);
        }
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

/// Gaps cut across a limb of `width` from `a` toward `b`, at each share of the way along.
fn ring(pen: &mut Pen, a: Point, b: Point, at: &[f32], width: f32) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    for &t in at {
        let c = p(a.x + dx * t, a.y + dy * t);
        if let Some(gap) = line(&[p(c.x - nx, c.y - ny), p(c.x + nx, c.y + ny)]) {
            pen.stroke(&gap, CUT * 0.8, true);
        }
    }
}

/// The M1938 canvas legging from `ankle` up to `wrap` (toward `knee`): the wool trouser
/// bloused over its top, a gap at each end, its laces down its middle.
fn gaiter(pen: &mut Pen, ankle: Point, wrap: Point, knee: Point) {
    let (dx, dy) = (knee.x - wrap.x, knee.y - wrap.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    pen.limb(&[wrap, p(wrap.x + dx / len * 0.8, wrap.y + dy / len * 0.8)], WRAP + 0.3, None);
    ring(pen, ankle, wrap, &[0.0, 1.0], WRAP + 0.3);
    let along = |t: f32| p(ankle.x + (wrap.x - ankle.x) * t, ankle.y + (wrap.y - ankle.y) * t);
    if let Some(lace) = line(&[along(0.3), along(0.8)]) {
        pen.stroke(&lace, CUT * 0.6, true);
    }
}

/// Draws the cart and him into `px`: the cart's near rim corner at `at.0`, its wheels on
/// the floor at `at.1`; him facing left, his back on its near side; `scale` pixels a grid
/// step, in `colour`.
pub fn draw(px: &mut Pixmap, at: (f32, f32), scale: f32, pose: &Pose, colour: Color) {
    let corner = place(pose);
    let (shoulder, [face, hat]) = upper(pose);
    let mut ink = Paint { anti_alias: true, ..Paint::default() };
    ink.set_color(colour);
    let clear = Paint { anti_alias: true, blend_mode: BlendMode::Clear, ..Paint::default() };
    let ts = Transform::from_row(-scale, 0.0, 0.0, scale, at.0 + corner * scale, at.1);
    let mut pen = Pen { px, ts, ink, clear };
    cart(&mut pen, corner);

    let arm = |i: usize| joint(shoulder, pose.hands[i], UPPER_ARM, FOREARM, |a, b| a.y > b.y);
    let bazooka = |pen: &mut Pen| {
        let (back, front) = tube(shoulder);
        let at = |k: f32, under: f32| on(back, front, k, under);
        let (trigger, fore) = (TRIGGER * TUBE, FORE * TUBE);
        // From his photo, back to front: the tube (its round ends kept inside its length),
        // the FIRE / SAFE box on top, the trigger grip and the front grip under it, both
        // raked back; the wooden shoulder stock hanging under it at his shoulder.
        let parts = [
            (vec![at(BORE / 2.0, 0.0), at(TUBE - BORE / 2.0, 0.0)], BORE),
            (vec![at(3.1, -1.05), at(3.9, -1.05)], 0.9),
            (vec![at(trigger, 0.5), at(trigger - 0.3, 2.0)], 1.0),
            (vec![at(fore, 0.5), at(fore - 0.4, 2.1)], 1.0),
        ];
        let stock = shut(&[at(4.9, 0.4), at(6.4, 0.4), at(6.2, 2.4), at(5.3, 2.5)]);
        // The open wire hoop standing off the back end, and the front sight's square wire
        // frame round the muzzle.
        let hoop = {
            let mut b = PathBuilder::new();
            let (a, c1, c2, m) = (at(0.9, -0.75), at(0.3, -1.8), at(-1.0, -1.5), at(-1.0, 0.0));
            b.move_to(a.x, a.y);
            b.cubic_to(c1.x, c1.y, c2.x, c2.y, m.x, m.y);
            let (c2, c1, a) = (at(-1.0, 1.5), at(0.3, 1.8), at(0.9, 0.75));
            b.cubic_to(c2.x, c2.y, c1.x, c1.y, a.x, a.y);
            b.finish()
        };
        let sight = shut(&[at(TUBE - 0.5, -1.7), at(TUBE + 0.7, -1.7), at(TUBE + 0.7, 1.7), at(TUBE - 0.5, 1.7)]);
        // Every gap first, then every part, so the parts join each other.
        for (pts, w) in &parts {
            if let Some(path) = line(pts) {
                pen.stroke(&path, w + 2.0 * CUT, true);
            }
        }
        if let Some(stock) = &stock {
            pen.fill(stock, true);
            pen.stroke(stock, 0.6 + 2.0 * CUT, true);
        }
        for (pts, w) in &parts {
            if let Some(path) = line(pts) {
                pen.stroke(&path, *w, false);
            }
        }
        if let Some(stock) = &stock {
            pen.fill(stock, false);
            pen.stroke(stock, 0.6, false);
        }
        for wire in [&hoop, &sight].into_iter().flatten() {
            pen.stroke(wire, 0.6, false);
        }
    };

    // Back to front: the far leg and arm, the body, the bazooka on his
    // shoulder (behind the head), the head, the near leg, the near arm.
    let (knee, ankle, toe, wrap) = leg(pose, 0);
    pen.limb(&[pose.hip, knee, ankle, toe], LIMB, None);
    pen.limb(&[ankle, wrap], WRAP, None);
    gaiter(&mut pen, ankle, wrap, knee);
    let (elbow, hand) = arm(0);
    pen.limb(&[shoulder, elbow, hand], LIMB, None);
    ring(&mut pen, hand, elbow, &[CUFF / FOREARM], LIMB);
    // The body.
    if let Some(torso) = line(&[pose.hip, shoulder]) {
        pen.stroke(&torso, BODY + 0.9, true);
        pen.stroke(&torso, BODY, false);
    }
    // His kit (his ask 2026-11-21: the pack "just looks like a rectangle", "just remove the
    // backpack ... add more detail to the solider. right now he looks kind of nakid"), the
    // GI's in one colour, each marked off by gaps (his ask after: "do some research on what
    // actual soliders in ww2 wore": the M1923 cartridge belt with its pouches, the M1910
    // canteen in its cover on his hip (after the near leg, over it), M1941 trousers bloused
    // into laced M1938 leggings), cuffs at his wrists.
    let body = Transform::from_rotate(pose.lean).post_translate(pose.hip.x, pose.hip.y);
    let across = |pen: &mut Pen, ts: Transform, ys: &[f32], half: f32| {
        for &y in ys {
            if let Some(gap) = line(&[p(-half, y), p(half, y)]).and_then(|l| l.transform(ts)) {
                pen.stroke(&gap, CUT, true);
            }
        }
    };
    across(&mut pen, body, &[BELT.0, BELT.1], BODY / 2.0);
    // The M1923 cartridge belt's pouches.
    for x in [-0.3, 0.6] {
        if let Some(tick) = line(&[p(x, BELT.0), p(x, BELT.1)]).and_then(|l| l.transform(body)) {
            pen.stroke(&tick, CUT * 0.8, true);
        }
    }
    bazooka(&mut pen);
    // The head: a gap all round it and the helmet, the face cut from the helmet by a
    // gap under the brim.
    if let (Some(face), Some(hat)) = (face, hat) {
        pen.fill(&face, true);
        pen.stroke(&face, 2.0 * CUT, true);
        pen.fill(&hat, true);
        pen.stroke(&hat, 2.0 * CUT, true);
        pen.fill(&face, false);
        pen.shape(&hat);
    }
    let (knee, ankle, toe, wrap) = leg(pose, 1);
    pen.limb(&[pose.hip, knee, ankle, toe], LIMB, Some(0.4));
    pen.limb(&[ankle, wrap], WRAP, None);
    gaiter(&mut pen, ankle, wrap, knee);
    // The M1910 canteen in its canvas cover: round at the foot, its flap marked off.
    let (cx, cy, cw, ch) = CANTEEN;
    if let Some(canteen) = rounded(cx, cy, cw, ch, 0.4, cw / 2.0).and_then(|c| c.transform(body)) {
        pen.shape(&canteen);
    }
    if let Some(flap) = line(&[p(cx, cy + 0.7), p(cx + cw, cy + 0.7)]).and_then(|l| l.transform(body)) {
        pen.stroke(&flap, CUT * 0.8, true);
    }
    let (elbow, hand) = arm(1);
    pen.limb(&[shoulder, elbow, hand], LIMB, Some(0.4));
    ring(&mut pen, hand, elbow, &[CUFF / FOREARM], LIMB);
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
        shot(&c, &pose(0.6), 190.0, 0.0, 190 - 56, reach()).save_png(folder().join("still.png")).unwrap();
    }

    /// Him and the cart large, every shape plain (`big.png`).
    #[test]
    #[ignore]
    fn big() {
        let c = mp_ui::colours::load();
        let mut px = Pixmap::new(560, 300).unwrap();
        px.fill(colour(c.ground));
        let mut man = Pixmap::new(560, 300).unwrap();
        draw(&mut man, (300.0, 280.0), 12.0, &pose(0.6), colour(c.accent));
        px.draw_pixmap(0, 0, man.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        px.save_png(folder().join("big.png")).unwrap();
    }

    /// His push filmed (Playback Soldier plan step 2), 60 pictures a second: 4 s playing,
    /// a pause (he slows to a freeze with the wave), 2 s still, 3 s playing again; the
    /// cart creeps on as a 3-minute song's handle does. `MP_TEST_PICTURES=<folder> cargo
    /// test --release -p mp-shell film -- --ignored` writes `film-0000.png` on.
    #[test]
    #[ignore]
    fn film() {
        let c = mp_ui::colours::load();
        let dir = folder();
        let reach = reach();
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


