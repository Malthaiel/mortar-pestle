//! The revolver round the watch face's bullet wheel (Revolver Face plan, his ask 2026-12-08):
//! a Colt Anaconda 6", VistaPrime's model (CC-BY-4.0: `assets/revolver/README.md`), his pick
//! over tracing his photo ("creating it on our own from scratch isnt gonna work"), baked by
//! `assets/revolver/bake.py` into `revolver.bin` with every rule he picked on its test page:
//! the barrel cut to 6", the cylinder and its bullets left out (the face's six-bump wheel takes
//! their place, his pick 2026-12-08), two colour groups, and a light fixed to the gun at each
//! corner. Painted by `solid::toon`: flat, each spot's light snapped to three tones of its
//! group (his pick, "3 tones, smooth"), the body `on_primary_container` / `primary` /
//! `inverse_primary`, the grip and bores `primary_container` / `on_primary` /
//! `on_primary_fixed`. The face draws the cylinder; this part the gun round it.
//!
//! Its axes are `solid`'s, in mm from the cylinder's back middle: seen from behind, x right,
//! y down, z toward the viewer (the grip). The app sees it down the sights (`sights`).

use iced::Color;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::colours::Colours;
use crate::solid::{self, Plane, Pose, Prism, V};

/// The baked model: u32 triangles, f32 the cylinder's radius (mm); per triangle 9 f32
/// corners and 3 f32 corner lights; a u8 group per triangle (0 body, 1 detail).
static MODEL: &[u8] = include_bytes!("../assets/revolver/revolver.bin");
/// The light's bands: lit over, plain over, dark under (the test page's, his pick
/// 2026-12-08: the sides, light 0, read plain).
const BANDS: [f32; 2] = [0.55, -0.25];
/// The recoil plate over the wheel's middle: how far it stands off the cylinder's back.
const PLATE_UP: f32 = 1.0;
/// Down the sights, as if held in front of you (his words 2026-12-08), from 8 degrees over
/// the gun (the test page's `#90,8`, where its light was searched).
const SIGHTS: f32 = 8.0;

fn word(at: usize) -> [u8; 4] {
    MODEL[at..at + 4].try_into().expect("revolver.bin: a whole word")
}

fn triangles() -> usize {
    u32::from_le_bytes(word(0)) as usize
}

/// The cylinder's radius in mm (the model's, which the face's wheel stands in for).
pub fn radius() -> f32 {
    f32::from_le_bytes(word(4))
}

/// Each triangle: its corners, their light, its group.
fn model() -> impl Iterator<Item = ([V; 3], [f32; 3], usize)> {
    let n = triangles();
    let f = |i: usize| f32::from_le_bytes(word(8 + 4 * i));
    (0..n).map(move |t| {
        let at = |k: usize| f(12 * t + k);
        ([0, 1, 2].map(|c| [at(3 * c), at(3 * c + 1), at(3 * c + 2)]), [9, 10, 11].map(at), MODEL[8 + 48 * n + t] as usize)
    })
}

/// The turn that shows it down the sights: the muzzle tipped up the picture.
pub fn sights() -> [V; 3] {
    solid::about([1.0, 0.0, 0.0], -SIGHTS.to_radians())
}

/// Where the gun lies on the picture in `pose`: left, top, right, bottom.
pub fn room(pose: &Pose) -> [f32; 4] {
    model().flat_map(|(v, _, _)| v).map(|v| pose.at(v)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, (x, y)| [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)])
}

/// The cylinder's back, from its middle.
fn back() -> Plane {
    Plane { o: [0.0, 0.0, 0.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
}

/// The gun alone in `pose` (`pose.s` dots a mm, its middle the cylinder's back) on a
/// picture `w` x `h`, for `draw`: kept by the caller while the pose holds.
pub fn paint(pose: &Pose, (w, h): (u32, u32), c: &Colours) -> Option<Pixmap> {
    let mut px = Pixmap::new(w, h)?;
    let tones: [[Color; 3]; 2] = [[c.on_primary_container, c.primary, c.inverse_primary], [c.primary_container, c.on_primary, c.on_primary_fixed]];
    solid::toon(&mut px, pose, model(), &tones, BANDS);
    Some(px)
}

/// `gun` (`paint`'s, in `pose`) `fade` seen, then `cylinder` (the face paints it, whole),
/// then the recoil plate, `plate` mm round, over the wheel's middle. The cylinder goes over
/// the frame so its bullets show (a real frame's back covers some).
pub fn draw(px: &mut Pixmap, gun: &Pixmap, pose: &Pose, fade: f32, c: &Colours, plate: f32, cylinder: impl FnOnce(&mut Pixmap)) {
    let Some(mut layer) = Pixmap::new(px.width(), px.height()).filter(|_| fade > 0.0) else {
        cylinder(px);
        return;
    };
    let seen = PixmapPaint { opacity: fade.min(1.0), ..PixmapPaint::default() };
    px.draw_pixmap(0, 0, gun.as_ref(), &seen, Transform::identity(), None);
    cylinder(px);
    let (faces, _) = Prism::disc(back(), (0.0, 0.0), plate, PLATE_UP).faces(pose);
    solid::rimmed(&mut layer, faces, c.primary, c.on_primary);
    px.draw_pixmap(0, 0, layer.as_ref(), &seen, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_baked_model_reads_whole() {
        // Every byte read: the triangles, then a group each, nothing after.
        assert_eq!(MODEL.len(), 8 + 49 * triangles());
        assert!(model().all(|(_, _, g)| g < 2));
        // The Anaconda's cylinder: 1.76" across in the makers' numbers, 2.02" in the model.
        assert!((radius() - 25.63).abs() < 0.01, "{}", radius());
    }

    #[test]
    fn down_the_sights_the_grip_hangs_below_and_the_barrel_rises() {
        let [l, t, r, b] = room(&Pose::new(sights(), 1.0, (0.0, 0.0)));
        // The grip's foot far under the cylinder, the front sight over it; no wider than the
        // cylinder's round with the frame's sides.
        assert!(b > 100.0 && t < -radius(), "{t} {b}");
        assert!(r - l < 2.2 * radius(), "{l} {r}");
    }
}
