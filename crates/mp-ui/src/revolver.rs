//! The revolver round the watch face's bullet wheel (Revolver Face plan, his ask
//! 2026-12-08): a Colt Anaconda 6", drawn the corner camera's way (`solid`: flat outlines
//! pushed out into slabs, turned, painted flat), the steel `primary` and the details
//! `on_primary` (his pick, the camera's colours). The face draws the cylinder; this part
//! draws the gun round it.
//!
//! The outlines are traced off his photo (`~/Downloads/ANACONDA-622.webp`, 700 x 700, the
//! gun's left side, muzzle left): steel and the black grip told apart by brightness, the
//! hammer's spur cut off the frame along its back edge, each outline simplified to about
//! half a dot. In mm at 2.244 dots a mm (the 6" barrel, 152.4, is 342 dots from the
//! cylinder's front to the muzzle), from the cylinder's middle (photo 409.4, 249.9): the
//! first number toward the grip, the second down. The frame reaches a dot under the
//! details and the grip, so their edges land on paint (two fills meeting leave a seam).
//!
//! Its axes are `solid`'s: x right, y down, z toward the viewer; at rest it is seen from
//! behind, the barrel straight into the screen, the gun's left side on the left.

use iced::Color;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::solid::{self, P, Plane, Pose, Prism, Slab};

/// The cylinder (Shooting Times, PewPew Tactical: 1.905" long, 1.76" across); the face
/// draws it at its own scale, so a mm of the gun is the face's cylinder across over this.
pub const CYLINDER_LONG: f32 = 48.4;
pub const CYLINDER_WIDE: f32 = 44.7;
/// The frame's window round the cylinder (photo 349.5, 198.75 to 467, 300.5): front, top,
/// back, bottom, its corners round.
const WINDOW: [f32; 4] = [-26.7, -22.8, 25.7, 22.5];
const WINDOW_CORNER: f32 = 1.5;
/// Widths across in mm, guessed (no photo from behind): the barrel, the frame, the grip,
/// the hammer, the trigger, the rear sight.
const BARREL_WIDE: f32 = 21.0;
const FRAME_WIDE: f32 = 30.0;
const GRIP_WIDE: f32 = 38.0;
const HAMMER_WIDE: f32 = 8.0;
const TRIGGER_WIDE: f32 = 8.0;
const SIGHT_WIDE: f32 = 12.0;
/// The recoil plate over the wheel's middle: how far it stands off the cylinder's back.
const PLATE_UP: f32 = 1.0;

/// The barrel, its rib and front sight on top and its lug under it.
const BARREL: &[P] = &[
    (-172.6, -37.5),
    (-174.6, -36.5),
    (-175.9, -34.7),
    (-176.4, -32.5),
    (-176.9, -23.6),
    (-178.0, -22.9),
    (-178.6, -21.8),
    (-178.7, -17.8),
    (-179.1, -16.4),
    (-178.6, -5.7),
    (-177.4, -4.0),
    (-176.8, 6.3),
    (-175.8, 6.9),
    (-73.3, 7.0),
    (-71.5, 7.4),
    (-47.0, 7.4),
    (-45.6, 7.8),
    (-27.2, 7.6),
    (-27.4, -29.5),
    (-45.2, -29.6),
    (-46.5, -29.1),
    (-52.8, -29.1),
    (-54.1, -29.6),
    (-65.7, -29.6),
    (-67.0, -30.0),
    (-78.2, -30.0),
    (-79.5, -30.5),
    (-96.4, -30.5),
    (-97.8, -30.9),
    (-109.4, -30.9),
    (-110.7, -31.4),
    (-123.2, -31.4),
    (-124.5, -31.8),
    (-148.1, -32.3),
    (-149.5, -32.7),
    (-156.1, -32.8),
    (-157.0, -34.0),
    (-162.8, -35.5),
    (-163.3, -36.6),
    (-168.2, -36.8),
    (-169.1, -37.6),
    (-170.8, -37.2),
];
/// The frame: all the steel behind the barrel, under the grip too (the grip covers it).
const FRAME: &[P] = &[
    (34.6, -36.5),
    (33.7, -35.0),
    (31.5, -34.4),
    (31.0, -33.2),
    (29.2, -33.1),
    (27.0, -31.4),
    (22.5, -31.4),
    (20.8, -30.9),
    (16.3, -31.3),
    (13.6, -30.5),
    (10.1, -30.6),
    (9.6, -31.2),
    (9.2, -30.6),
    (6.5, -30.1),
    (0.7, -30.0),
    (-0.6, -29.6),
    (-27.4, -29.5),
    (-27.7, 7.2),
    (-46.2, 7.6),
    (-46.2, 10.3),
    (-44.6, 15.2),
    (-44.5, 17.9),
    (-43.2, 23.2),
    (-43.5, 25.4),
    (-42.8, 27.7),
    (-41.8, 37.0),
    (-40.7, 37.7),
    (-20.7, 37.7),
    (-18.0, 38.2),
    (-17.6, 39.7),
    (-15.8, 39.5),
    (-15.2, 40.1),
    (-15.0, 41.5),
    (-13.4, 42.4),
    (-12.5, 44.6),
    (-12.4, 49.1),
    (-11.5, 54.4),
    (-10.1, 58.4),
    (-8.8, 60.6),
    (-8.1, 61.1),
    (-7.5, 62.4),
    (-6.2, 63.8),
    (-4.9, 64.7),
    (-4.2, 66.6),
    (-2.9, 66.7),
    (-1.5, 67.9),
    (1.6, 69.3),
    (6.5, 70.6),
    (16.3, 71.1),
    (23.0, 70.2),
    (28.3, 68.8),
    (34.8, 65.1),
    (37.9, 62.0),
    (38.3, 61.1),
    (38.1, 60.2),
    (38.6, 60.7),
    (40.4, 59.2),
    (41.3, 59.2),
    (42.2, 59.8),
    (42.6, 58.8),
    (47.5, 60.4),
    (53.3, 59.5),
    (56.4, 59.5),
    (60.4, 60.9),
    (64.0, 63.6),
    (65.0, 65.1),
    (66.0, 67.8),
    (66.0, 74.0),
    (65.5, 76.2),
    (64.6, 78.0),
    (63.4, 78.9),
    (62.5, 81.6),
    (67.3, 86.5),
    (68.6, 88.7),
    (69.1, 91.4),
    (68.6, 96.3),
    (67.7, 98.5),
    (66.1, 100.3),
    (65.6, 102.5),
    (69.8, 106.0),
    (71.3, 107.9),
    (73.1, 111.4),
    (73.3, 116.5),
    (75.1, 117.1),
    (76.5, 118.3),
    (81.4, 120.5),
    (83.6, 121.1),
    (85.4, 122.3),
    (86.7, 122.4),
    (89.4, 123.6),
    (97.4, 124.2),
    (98.7, 124.6),
    (103.6, 124.6),
    (110.3, 123.6),
    (111.7, 122.9),
    (115.2, 122.3),
    (116.1, 121.5),
    (120.1, 120.1),
    (123.3, 118.3),
    (124.8, 116.3),
    (124.8, 112.8),
    (124.3, 110.1),
    (122.2, 105.2),
    (120.3, 95.9),
    (119.5, 94.1),
    (119.0, 89.6),
    (116.9, 82.5),
    (116.3, 78.5),
    (115.5, 77.6),
    (114.1, 72.2),
    (113.3, 70.9),
    (113.2, 69.1),
    (112.0, 67.3),
    (111.8, 66.0),
    (111.1, 65.1),
    (106.9, 54.9),
    (104.4, 50.8),
    (103.4, 48.2),
    (100.8, 44.6),
    (100.2, 42.8),
    (97.3, 39.3),
    (97.1, 38.4),
    (95.3, 35.7),
    (94.6, 35.2),
    (90.9, 29.5),
    (85.7, 22.8),
    (83.9, 19.2),
    (83.3, 16.5),
    (82.0, 13.9),
    (78.7, 11.4),
    (76.9, 11.2),
    (79.2, 10.7),
    (78.5, 8.1),
    (74.7, 6.6),
    (70.7, 6.0),
    (67.6, 4.8),
    (65.8, 4.7),
    (61.3, 1.2),
    (54.6, -1.9),
    (52.8, -2.0),
    (51.1, -2.9),
    (50.8, -5.7),
    (49.9, -7.5),
    (40.2, -22.7),
    (39.6, -25.4),
    (38.4, -26.2),
    (38.0, -27.1),
    (38.4, -28.9),
    (38.3, -32.5),
    (36.7, -33.4),
    (36.1, -35.6),
    (35.0, -35.9),
];
/// The trigger guard's opening, the trigger in it.
const FRAME_HOLE: &[P] = &[
    (0.0, 37.5),
    (3.8, 37.3),
    (5.2, 37.7),
    (8.3, 37.8),
    (11.4, 38.2),
    (15.0, 39.5),
    (28.8, 39.5),
    (30.6, 39.0),
    (31.9, 39.5),
    (34.7, 42.4),
    (37.4, 47.7),
    (37.1, 49.5),
    (37.8, 50.0),
    (37.9, 52.2),
    (36.9, 56.2),
    (35.9, 56.6),
    (36.1, 57.5),
    (35.6, 58.9),
    (34.9, 59.3),
    (34.6, 60.3),
    (32.2, 61.5),
    (32.1, 62.4),
    (31.0, 63.5),
    (29.2, 63.3),
    (28.8, 64.4),
    (27.4, 65.3),
    (22.1, 66.6),
    (18.5, 67.1),
    (7.8, 67.1),
    (4.3, 66.2),
    (2.5, 64.9),
    (0.3, 64.4),
    (-0.2, 63.6),
    (-1.1, 63.5),
    (-2.2, 62.4),
    (-2.7, 61.1),
    (-3.7, 60.1),
    (-5.2, 59.3),
    (-7.0, 56.2),
    (-7.0, 55.3),
    (-6.4, 54.9),
    (-7.4, 54.4),
    (-8.4, 50.0),
    (-7.9, 45.5),
    (-7.2, 45.1),
    (-7.0, 43.3),
    (-6.1, 41.9),
    (-4.9, 41.5),
    (-4.6, 40.0),
    (-2.4, 39.0),
    (-2.0, 38.2),
];
/// The black grip.
const GRIP: &[P] = &[
    (62.2, 8.4),
    (61.6, 9.8),
    (61.5, 11.6),
    (63.3, 20.1),
    (61.9, 25.0),
    (60.9, 27.0),
    (57.8, 29.6),
    (56.0, 30.5),
    (52.4, 31.1),
    (47.5, 32.9),
    (46.2, 33.7),
    (42.4, 37.9),
    (41.9, 40.1),
    (40.8, 42.0),
    (38.6, 39.1),
    (37.1, 39.3),
    (37.5, 41.0),
    (39.6, 44.2),
    (39.7, 52.2),
    (37.9, 58.4),
    (36.2, 60.6),
    (36.2, 62.0),
    (37.5, 62.0),
    (38.8, 60.6),
    (39.5, 59.1),
    (40.4, 58.6),
    (41.3, 58.7),
    (42.2, 59.9),
    (43.5, 60.0),
    (46.6, 61.3),
    (56.0, 60.5),
    (58.6, 61.4),
    (61.8, 63.2),
    (64.1, 66.0),
    (65.1, 68.7),
    (65.0, 73.6),
    (63.7, 77.1),
    (62.5, 78.0),
    (61.9, 79.8),
    (61.2, 80.7),
    (61.2, 82.0),
    (66.4, 87.4),
    (67.7, 89.6),
    (68.2, 92.3),
    (67.7, 95.4),
    (66.8, 97.6),
    (65.2, 99.4),
    (64.4, 102.5),
    (64.9, 103.6),
    (68.9, 106.8),
    (70.4, 108.8),
    (72.2, 112.3),
    (72.5, 117.4),
    (74.2, 118.0),
    (75.6, 119.2),
    (80.5, 121.4),
    (82.7, 122.0),
    (84.5, 123.2),
    (85.8, 123.3),
    (88.5, 124.5),
    (96.5, 125.0),
    (97.9, 125.5),
    (104.5, 125.5),
    (105.9, 125.0),
    (109.0, 125.0),
    (111.2, 124.5),
    (112.6, 123.8),
    (116.1, 123.2),
    (117.0, 122.4),
    (121.0, 121.0),
    (124.1, 119.2),
    (125.6, 117.2),
    (125.7, 111.9),
    (125.2, 109.2),
    (123.1, 104.3),
    (121.2, 95.0),
    (120.4, 93.2),
    (119.9, 88.7),
    (117.8, 81.6),
    (117.2, 77.6),
    (116.4, 76.7),
    (114.9, 71.3),
    (114.2, 70.0),
    (114.1, 68.2),
    (112.9, 66.4),
    (112.7, 65.1),
    (112.0, 64.2),
    (110.0, 58.9),
    (109.3, 58.0),
    (106.9, 52.2),
    (105.3, 50.0),
    (104.3, 47.3),
    (101.7, 43.7),
    (101.1, 41.9),
    (98.1, 38.4),
    (98.0, 37.5),
    (96.2, 34.8),
    (95.5, 34.4),
    (91.8, 28.6),
    (86.6, 21.9),
    (84.8, 18.3),
    (84.2, 15.6),
    (82.3, 12.3),
    (79.6, 10.6),
    (77.4, 10.1),
    (71.1, 9.6),
    (66.7, 8.3),
];
/// The hammer's spur, behind the frame.
const HAMMER: &[P] = &[
    (39.0, -24.6),
    (38.9, -24.0),
    (39.8, -22.2),
    (49.4, -7.1),
    (50.0, -5.7),
    (50.6, -5.3),
    (50.9, -6.6),
    (52.0, -8.2),
    (54.4, -10.7),
    (58.2, -13.5),
    (62.2, -14.4),
    (67.1, -14.5),
    (68.6, -15.1),
    (68.6, -16.4),
    (68.0, -17.5),
    (58.6, -17.6),
    (56.0, -16.6),
    (53.3, -14.9),
    (50.2, -14.5),
    (47.9, -15.4),
    (45.7, -17.2),
    (44.7, -18.7),
    (43.5, -21.5),
    (40.6, -23.6),
    (39.9, -24.6),
];
/// The trigger.
const TRIGGER: &[P] = &[
    (14.5, 39.1),
    (14.7, 41.0),
    (14.1, 41.5),
    (15.6, 41.9),
    (16.5, 45.1),
    (16.5, 48.6),
    (16.0, 50.8),
    (14.8, 52.6),
    (13.3, 55.7),
    (12.6, 56.2),
    (11.4, 57.7),
    (9.6, 58.6),
    (8.3, 58.4),
    (7.8, 59.5),
    (6.5, 60.4),
    (5.6, 60.4),
    (5.2, 59.7),
    (4.7, 60.4),
    (3.8, 60.4),
    (3.4, 59.8),
    (2.9, 61.1),
    (3.5, 61.5),
    (3.7, 62.4),
    (4.7, 63.0),
    (8.3, 63.1),
    (10.5, 62.6),
    (14.5, 60.3),
    (15.0, 59.6),
    (16.8, 58.6),
    (20.0, 54.4),
    (20.6, 52.6),
    (21.4, 52.2),
    (21.5, 51.3),
    (22.3, 50.0),
    (22.9, 45.9),
    (23.5, 45.5),
    (23.3, 42.8),
    (26.1, 41.3),
    (27.4, 41.6),
    (28.9, 40.6),
    (29.3, 39.3),
    (28.8, 39.1),
];
/// The rear sight on the frame's top.
const REAR_SIGHT: &[P] = &[
    (30.6, -32.6),
    (29.2, -31.0),
    (28.3, -31.2),
    (26.1, -30.6),
    (25.7, -30.9),
    (23.4, -30.9),
    (22.9, -30.7),
    (23.0, -30.1),
    (28.8, -30.0),
    (30.3, -29.4),
    (31.0, -27.8),
    (32.4, -27.0),
    (36.9, -27.1),
    (36.8, -28.2),
    (36.4, -27.3),
    (35.5, -27.3),
    (34.6, -27.7),
    (34.1, -27.3),
    (33.2, -27.8),
    (32.8, -27.4),
    (32.2, -28.0),
    (32.1, -29.4),
    (31.6, -30.3),
    (30.5, -31.1),
    (31.1, -31.6),
    (31.1, -32.5),
];

/// A slab of the side outline `outline` less `holes`, `wide` across, on the gun's middle.
fn slab(outline: &[P], holes: Vec<Vec<P>>, wide: f32) -> Slab {
    // Its right side, facing left: a point (toward the grip, down) of the outline is at
    // (x, y, z) = (wide / 2, down, toward the grip).
    let plane = Plane { o: [wide / 2.0, 0.0, 0.0], u: [0.0, 0.0, 1.0], v: [0.0, 1.0, 0.0] };
    Slab { plane, outline: outline.to_vec(), holes, h: wide }
}

/// The steel (`primary`): the barrel, and the frame with its window and its trigger guard
/// open.
fn steel() -> Vec<Slab> {
    vec![slab(BARREL, Vec::new(), BARREL_WIDE), slab(FRAME, vec![FRAME_HOLE.to_vec(), solid::rounded(WINDOW, WINDOW_CORNER)], FRAME_WIDE)]
}

/// The details (`on_primary`): the grip, the hammer's spur, the trigger, the rear sight.
fn details() -> Vec<Slab> {
    [(GRIP, GRIP_WIDE), (HAMMER, HAMMER_WIDE), (TRIGGER, TRIGGER_WIDE), (REAR_SIGHT, SIGHT_WIDE)].into_iter().map(|(outline, wide)| slab(outline, Vec::new(), wide)).collect()
}

/// The cylinder's back, from its middle.
fn back() -> Plane {
    Plane { o: [0.0, 0.0, CYLINDER_LONG / 2.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
}

/// Where the gun lies on the picture in `pose`: left, top, right, bottom.
pub fn room(pose: &Pose) -> [f32; 4] {
    let mut room = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (x, y) in steel().iter().chain(&details()).flat_map(|s| s.ends().map(|v| pose.at(v)).collect::<Vec<_>>()) {
        room = [room[0].min(x), room[1].min(y), room[2].max(x), room[3].max(y)];
    }
    room
}

/// Slabs of one colour in one fill.
fn paint(px: &mut Pixmap, slabs: &[Slab], pose: &Pose, colour: Color) {
    let (mut faces, mut holes) = (Vec::new(), Vec::new());
    for s in slabs {
        let (f, h) = s.faces(pose);
        faces.extend(f);
        holes.extend(h);
    }
    solid::cut(px, faces, holes, colour);
}

/// The gun in `pose` (`pose.s` dots a mm, its middle the cylinder's), `fade` of it seen,
/// `body` and `detail` its colours: the steel and the details, then `cylinder` (the face
/// paints it, whole), then the recoil plate, `plate` mm round, over the wheel's middle. The
/// cylinder goes over the frame so its bullets show (a real frame's back covers them).
pub fn draw(px: &mut Pixmap, pose: &Pose, fade: f32, (body, detail): (Color, Color), plate: f32, cylinder: impl FnOnce(&mut Pixmap)) {
    let Some(mut gun) = Pixmap::new(px.width(), px.height()).filter(|_| fade > 0.0) else {
        cylinder(px);
        return;
    };
    let seen = PixmapPaint { opacity: fade.min(1.0), ..PixmapPaint::default() };
    paint(&mut gun, &steel(), pose, body);
    paint(&mut gun, &details(), pose, detail);
    px.draw_pixmap(0, 0, gun.as_ref(), &seen, Transform::identity(), None);
    cylinder(px);
    gun.fill(tiny_skia::Color::TRANSPARENT);
    let (faces, _) = Prism::disc(back(), (0.0, 0.0), plate, PLATE_UP).faces(pose);
    solid::rimmed(&mut gun, faces, body, detail);
    px.draw_pixmap(0, 0, gun.as_ref(), &seen, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cylinder_fits_its_window() {
        // Its length inside the window's, and its round inside the window's height.
        assert!(WINDOW[0] < -CYLINDER_LONG / 2.0 && WINDOW[2] > CYLINDER_LONG / 2.0);
        assert!(WINDOW[1] < -CYLINDER_WIDE / 2.0 && WINDOW[3] > CYLINDER_WIDE / 2.0 - 0.5);
    }

    #[test]
    fn from_behind_the_grip_hangs_below_and_the_barrel_is_hidden() {
        let pose = Pose::new(solid::STILL, 1.0, (0.0, 0.0));
        let [l, t, r, b] = room(&pose);
        // As wide as its widest slab, the grip; the grip's foot far under the cylinder, the
        // sights over it.
        assert!((r - l - GRIP_WIDE).abs() < 0.01, "{l} {r}");
        assert!(b > 100.0 && t < -CYLINDER_WIDE / 2.0, "{t} {b}");
    }
}
