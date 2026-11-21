//! The soldier who pushes the playback bar's handle (his ask 2026-11-21: "an army soldier
//! (world war 2 inspired (their outfit)) ... pushing it as if its super heavy (head down,
//! legs doing a lot of work)", 2D, "boxicons style (make him look like an icon)"). Drawn
//! the way Boxicons draws its people (`bx-walking`, `bx-running`, v3 Filled): one colour
//! on a 24 grid, a round head set off by a gap, limbs 2 wide with round ends, a gap cut
//! round a part wherever it lies over another. An American GI's outline: the M1 helmet (a
//! round dome, a short brim), a pack on his back, canvas leggings over the boots, and an
//! M1A1 bazooka (his ask 2026-11-21, "we'll do more with the rocket launcher after").
//! His back is against the handle and he drives it backward with his legs (his change
//! 2026-11-21, after a first take pushing it in front of him), facing the wave.
//!
//! His picks on the design sheet (2026-11-21): the bar's own colour (`accent`, as the
//! wave and handle), feet on the handle's foot, no rifle, a little shorter than the
//! handle (`SCALE`). He steps on Caelestia's motion: each foot swings on FastSpatial
//! and each landing settles on its jelly spring (`blob::Jelly`'s stiffness and damping),
//! all on his own clock, which runs only while the song plays, so a pause freezes him
//! mid-step as the wave slows to a stop.
//!
//! The figure's own grid: he faces +x, y down, the ground at y 0; drawn mirrored, so on
//! screen he faces left with the handle behind him, his back measured onto its near edge. Playback Soldier plan steps 1-2:
//! designed and filmed here, not wired into the bar yet.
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
const THIGH: f32 = 5.0;
const SHIN: f32 = 5.0;
const TORSO: f32 = 6.0;
const UPPER_ARM: f32 = 3.6;
const FOREARM: f32 = 3.4;
const NECK: f32 = 3.0;
const HEAD: f32 = 2.1;
const BOOT: f32 = 1.7;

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
    /// The hands, the far one first (where the carry puts them).
    pub hands: [Point; 2],
}

/// How he holds the bazooka (TM 9-294, 1943: a 54-inch open tube, one trigger grip just
/// ahead of the wooden shoulder stock, fired from the right shoulder; the standard M1A1
/// has no front grip, so the left hand holds the bare tube).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Carry {
    /// Not firing, pointed down: the trigger grip at the hip, the other hand forward on
    /// the tube, its front end at the ground ahead.
    Low,
    /// Hung by its web strap at his side, pointed down; both hands back on the handle.
    Slung,
    /// On his shoulder, pointed up; the trigger hand on the grip, the other on the handle.
    Shoulder,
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
/// What each landing costs: the hips sink and slide out from the handle, the lean
/// steepens, then drives back in from halfway through the step (his pick "more bounce").
const SINK: f32 = 1.4;
const GIVE_LEAN: f32 = 6.0;
const GIVE_OUT: f32 = 0.7;
/// At full drive: leaned back onto the handle, the head tucked down toward his chest.
const HIP: (f32, f32) = (4.5, -7.0);
const LEAN: f32 = -38.0;
const TUCK: f32 = 60.0;
/// The bazooka: 54 of a man's ~70 inches, his height being ~18 steps.
const TUBE: f32 = 13.0;
/// The trigger grip's share of the tube from its back end.
const GRIP: f32 = 0.43;
/// How far of the tube shows past the shoulder it rests on (his ask: "show more on his
/// shoulder", not stop at it).
const PAST: f32 = 2.6;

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

/// His pose `clock` seconds into pushing, holding the bazooka `carry`'s way.
pub fn pose(clock: f32, carry: Carry) -> Pose {
    let phase = (clock / CYCLE).rem_euclid(1.0);
    let (far, far_toe) = foot(phase);
    let (near, near_toe) = foot((phase + 0.5).rem_euclid(1.0));
    // A foot lands every half cycle (at SWING and SWING + 0.5): the body takes the
    // weight, then from halfway to the next landing drives again, each on the spring.
    let since = (phase - SWING).rem_euclid(0.5) * CYCLE;
    let give = spring(since) - spring(since - CYCLE / 4.0);
    let lean = LEAN - GIVE_LEAN * give;
    let hip = p(HIP.0 + GIVE_OUT * give, HIP.1 + SINK * give);
    let shoulder = up(hip, lean, TORSO);
    // Hands on the handle sit at x 0: `draw` lays his back on its edge at 0.
    let bar = p(LIMB / 2.0, hip.y - 1.2);
    let (rear, front) = tube(shoulder, carry);
    let along = |k: f32, under: f32| {
        let (dx, dy) = ((front.x - rear.x) / TUBE, (front.y - rear.y) / TUBE);
        p(rear.x + dx * k - dy * under, rear.y + dy * k + dx * under)
    };
    let hands = match carry {
        Carry::Low => [along(TUBE * 0.7, 0.9), along(TUBE * GRIP, 1.3)],
        Carry::Slung => [bar, p(bar.x, bar.y + 0.8)],
        Carry::Shoulder => [bar, along(TUBE * GRIP, 0.9)],
    };
    Pose { hip, lean, head: lean + TUCK, ankles: [far, near], toes: [far_toe, near_toe], hands }
}

/// The bazooka's back and front ends for `carry`.
fn tube(shoulder: Point, carry: Carry) -> (Point, Point) {
    let (deg, at) = match carry {
        // Resting on top of his shoulder, pointed 18 degrees down ahead (his ask "tube more
        // level": 34 first, it ran into his arm and legs), `PAST` of it out behind.
        Carry::Low => {
            let r = 18.0f32.to_radians();
            (18.0f32, p(shoulder.x + (GRIP * TUBE - PAST) * r.cos(), shoulder.y - 1.5 + (GRIP * TUBE - PAST) * r.sin()))
        }
        // Hung near upright down his side from the strap over his shoulder.
        Carry::Slung => (72.0, p(shoulder.x + 0.6, shoulder.y + 3.4)),
        // Resting on the shoulder, 35 degrees up.
        Carry::Shoulder => (-35.0, p(shoulder.x + 1.2, shoulder.y - 2.0)),
    };
    let (dx, dy) = (deg.to_radians().cos(), deg.to_radians().sin());
    let back = GRIP * TUBE;
    (p(at.x - dx * back, at.y - dy * back), p(at.x + dx * (TUBE - back), at.y + dy * (TUBE - back)))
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

fn line(points: &[Point]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(points[0].x, points[0].y);
    for q in &points[1..] {
        b.line_to(q.x, q.y);
    }
    b.finish()
}

/// A box with round corners.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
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
    b.push_path(&rounded(-3.3, foot - 0.45, 6.6, 0.9, 0.45)?);
    b.finish()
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

/// Draws him into `px` facing left, his back on the handle's near edge at `at` (on the
/// ground), `scale` pixels a grid step, in `colour`, the bazooka held `carry`'s way.
pub fn draw(px: &mut Pixmap, at: (f32, f32), scale: f32, pose: &Pose, carry: Carry, colour: Color) {
    let shoulder = up(pose.hip, pose.lean, TORSO);
    let head = up(shoulder, pose.head, NECK);
    // The body's own frame (the hip at 0, up the spine = -y, his back = -x) and the head's.
    let body = Transform::from_rotate(pose.lean).post_translate(pose.hip.x, pose.hip.y);
    let skull = Transform::from_rotate(pose.head).post_translate(head.x, head.y);
    let back = -(BODY / 2.0 + CUT);
    let pack = rounded(back - 1.8, -5.6, 2.8, 4.0, 0.9).and_then(|s| s.transform(body));
    let face = PathBuilder::from_circle(0.0, 0.0, HEAD).and_then(|s| s.transform(skull));
    let hat = helmet().and_then(|s| s.transform(skull));
    // His back, measured: the furthest back of the pack, the body, the head and the
    // bazooka's back end lies on the handle (mirrored, so the furthest back is the
    // smallest x).
    let butt = tube(shoulder, carry).0.x - 1.3;
    let rear = [&pack, &face, &hat].iter().filter_map(|s| s.as_ref().map(|s| s.bounds().left())).fold(pose.hip.x.min(shoulder.x).min(butt + BODY / 2.0) - BODY / 2.0, f32::min);
    let mut ink = Paint { anti_alias: true, ..Paint::default() };
    ink.set_color(colour);
    let clear = Paint { anti_alias: true, blend_mode: BlendMode::Clear, ..Paint::default() };
    let ts = Transform::from_row(-scale, 0.0, 0.0, scale, at.0 + rear * scale, at.1);
    let mut pen = Pen { px, ts, ink, clear };
    // Hands placed against the handle (x 0 in `pose`) follow the back onto it.
    let hands = pose.hands.map(|h| if h.x <= LIMB { p(h.x + rear, h.y) } else { h });

    let leg = |i: usize| {
        let (knee, ankle) = joint(pose.hip, pose.ankles[i], THIGH, SHIN, |a, b| a.x > b.x);
        let t = pose.toes[i].to_radians();
        let toe = p(ankle.x + BOOT * t.cos(), ankle.y + BOOT * t.sin());
        // The leggings: the shin's lower 45%, from the ankle up.
        let wrap = p(ankle.x + (knee.x - ankle.x) * 0.45, ankle.y + (knee.y - ankle.y) * 0.45);
        (knee, ankle, toe, wrap)
    };
    let arm = |i: usize| joint(shoulder, hands[i], UPPER_ARM, FOREARM, |a, b| a.y > b.y);
    let bazooka = |pen: &mut Pen| {
        let (rear, front) = tube(shoulder, carry);
        let (dx, dy) = ((front.x - rear.x) / TUBE, (front.y - rear.y) / TUBE);
        let at = |k: f32, under: f32| p(rear.x + dx * k - dy * under, rear.y + dy * k + dx * under);
        // The tube from just ahead of its back end, the breech guard (a flared ring about
        // twice the tube's width) set off by a gap, the wooden shoulder stock under it
        // behind the grip, and the trigger grip hanging under it.
        let parts = [
            (vec![at(0.9, 0.0), front], 1.5),
            (vec![rear, at(0.2, 0.0)], 2.6),
            (vec![at(TUBE * GRIP - 2.6, 0.9), at(TUBE * GRIP - 0.6, 0.9)], 1.2),
            (vec![at(TUBE * GRIP, 0.0), at(TUBE * GRIP - 0.3, 1.5)], 1.1),
        ];
        for (pts, w) in &parts {
            if let Some(path) = line(pts) {
                pen.stroke(&path, w + 2.0 * CUT, true);
            }
        }
        for (pts, w) in &parts {
            if let Some(path) = line(pts) {
                pen.stroke(&path, *w, false);
            }
        }
    };

    // Back to front: the far leg and arm, the pack, the body, the bazooka on his shoulder
    // (behind the head; hung at his side it goes in front of him), the head, the near
    // leg, the near arm.
    let (knee, ankle, toe, wrap) = leg(0);
    pen.limb(&[pose.hip, knee, ankle, toe], LIMB, None);
    pen.limb(&[ankle, wrap], WRAP, None);
    let (elbow, hand) = arm(0);
    pen.limb(&[shoulder, elbow, hand], LIMB, None);
    if let Some(pack) = &pack {
        pen.fill(pack, false);
    }
    // The body, a thin seam cut between it and the pack.
    if let Some(torso) = line(&[pose.hip, shoulder]) {
        pen.stroke(&torso, BODY + 0.9, true);
        pen.stroke(&torso, BODY, false);
    }
    if carry != Carry::Slung {
        bazooka(&mut pen);
    }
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
    let (knee, ankle, toe, wrap) = leg(1);
    pen.limb(&[pose.hip, knee, ankle, toe], LIMB, Some(0.4));
    pen.limb(&[ankle, wrap], WRAP, None);
    if carry == Carry::Slung {
        bazooka(&mut pen);
    }
    let (elbow, hand) = arm(1);
    pen.limb(&[shoulder, elbow, hand], LIMB, Some(0.4));
}

/// How far ahead of the handle his front toe ever reaches (grid steps): where the wave
/// ends, the same spot all through his steps so it never jumps with them.
pub const REACH: f32 = FAR + BOOT + LIMB;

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
    /// wave and handle, `wavy::paint`, the handle's near edge at `contact`) and a 4x look
    /// at him beside it.
    fn shot(c: &mp_ui::colours::Colours, pose: &Pose, carry: Carry, contact: f32, wave: f32, zx: i32) -> Pixmap {
        let (sw, sh, top) = (260usize, 48usize, 3usize);
        let (zoom, zw) = (4.0f32, 80u32);
        let length = sw as f32 - wavy::HANDLE - wavy::GAP;
        let mut strip = Pixmap::new(sw as u32, sh as u32).unwrap();
        strip.fill(colour(c.ground));
        let end = (contact - REACH * SCALE - 2.0).max(0.0);
        over(&mut strip, &wavy::paint(sw as f32, end / length, wavy::TALL, wave, c, true), sw, top, 0..end.ceil() as usize);
        let filled = contact - wavy::GAP;
        over(&mut strip, &wavy::paint(sw as f32, filled / length, wavy::TALL, wave, c, true), sw, top, filled.ceil() as usize..sw);
        let mut man = Pixmap::new(sw as u32, sh as u32).unwrap();
        let floor = top as f32 + wavy::HELD / 2.0 + wavy::TALL / 2.0;
        draw(&mut man, (contact, floor), SCALE, pose, carry, colour(c.accent));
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

    /// The three ways to hold the bazooka, one above the other, mid-stride
    /// (`carries.png`).
    #[test]
    #[ignore]
    fn carries() {
        let c = mp_ui::colours::load();
        let shots: Vec<Pixmap> = [Carry::Low, Carry::Slung, Carry::Shoulder].into_iter().map(|carry| shot(&c, &pose(0.6, carry), carry, 200.0, 0.0, 200 - 70)).collect();
        let mut sheet = Pixmap::new(shots[0].width(), shots[0].height() * 3).unwrap();
        for (i, s) in shots.iter().enumerate() {
            sheet.draw_pixmap(0, (i as u32 * s.height()) as i32, s.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        sheet.save_png(folder().join("carries.png")).unwrap();
    }

    /// His push filmed (Playback Soldier plan step 2), 60 pictures a second: 4 s playing,
    /// a pause (he slows to a freeze with the wave), 2 s still, 3 s playing again; the
    /// handle creeps on as a 3-minute song's does. `MP_TEST_PICTURES=<folder> cargo test
    /// --release -p mp-shell film -- --ignored` writes `film-0000.png` on.
    #[test]
    #[ignore]
    fn film() {
        let c = mp_ui::colours::load();
        let dir = folder();
        let fps = 60usize;
        let dt = 1.0 / fps as f32;
        // A 3-minute song over a ~330-wide bar.
        let creep = 330.0 / 180.0;
        let start = 200.0f32;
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
            shot(&c, &pose(clock, Carry::Low), Carry::Low, contact, wave, start as i32 - 70).save_png(dir.join(format!("film-{i:04}.png"))).unwrap();
        }
    }
}
