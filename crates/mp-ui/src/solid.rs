//! Flat shapes placed in 3D, turned, painted flat: Zdog's way (zzz.dog), moved out of the
//! shell's camera (Right Panel Split step 2) once the revolver face drew with it too
//! (Revolver Face plan, his pick 2026-12-08). The view is straight on (orthographic), so
//! every flat face lands on the picture by one 2D transform (`Pose::face`), and its outline,
//! pictures and words are painted through it with tiny-skia. Round things are prisms: an
//! outline pushed out of a face, its sides the strips facing the viewer. Each solid is one
//! flat colour, painted in one fill (`solid`): two fills meeting leave a seam.

use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash, Hasher};

use iced::Color;
use iced::advanced::image;
use tiny_skia::{FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::icon;

pub type V = [f32; 3];
pub type P = (f32, f32);

pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn times(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Two turns as one: `mul(a, b)` turns by `b`, then by `a`.
pub fn mul(a: [V; 3], b: [V; 3]) -> [V; 3] {
    let column = |j: usize| [b[0][j], b[1][j], b[2][j]];
    a.map(|row| [dot(row, column(0)), dot(row, column(1)), dot(row, column(2))])
}

/// A turn of `a` radians about the line `axis` (Rodrigues'), clockwise on the picture
/// about the viewer's line (`[0, 0, 1]`: z toward the viewer, y down).
pub fn about(axis: V, a: f32) -> [V; 3] {
    let len = dot(axis, axis).sqrt().max(1e-6);
    let [x, y, z] = times(axis, 1.0 / len);
    let (s, c) = a.sin_cos();
    let t = 1.0 - c;
    [[c + t * x * x, t * x * y - s * z, t * x * z + s * y], [t * x * y + s * z, c + t * y * y, t * y * z - s * x], [t * x * z - s * y, t * y * z + s * x, c + t * z * z]]
}

/// No turn.
pub const STILL: [V; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// How it is turned, and where: a unit of it is `s` dots, its middle at `o` on the picture.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub m: [V; 3],
    pub s: f32,
    pub o: P,
}

impl Pose {
    pub fn new(m: [V; 3], s: f32, o: P) -> Self {
        Self { m, s, o }
    }

    pub fn turn(&self, v: V) -> V {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    pub fn at(&self, v: V) -> P {
        let q = self.turn(v);
        (self.o.0 + q[0] * self.s, self.o.1 + q[1] * self.s)
    }

    /// A face whose outside is `n` shows.
    pub fn faces(&self, n: V) -> bool {
        self.turn(n)[2] > 1e-3
    }

    /// Face `plane`'s units onto the picture.
    pub fn face(&self, plane: Plane) -> Transform {
        let (u, v) = (self.turn(plane.u), self.turn(plane.v));
        let (e, f) = self.at(plane.o);
        Transform::from_row(u[0] * self.s, u[1] * self.s, v[0] * self.s, v[1] * self.s, e, f)
    }
}

/// A flat face: its top left, and its right and down, in units from the model's middle (x
/// right, y down, z toward the viewer at rest); its outside is right x down.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub o: V,
    pub u: V,
    pub v: V,
}

impl Plane {
    pub fn n(&self) -> V {
        cross(self.u, self.v)
    }

    pub fn at(&self, (x, y): P) -> V {
        add(self.o, add(times(self.u, x), times(self.v, y)))
    }

    pub fn up(&self, h: f32) -> Self {
        Self { o: add(self.o, times(self.n(), h)), ..*self }
    }
}

pub fn circle((x, y): P, r: f32) -> Vec<P> {
    (0..48).map(|k| k as f32 * PI / 24.0).map(|a| (x + r * a.cos(), y + r * a.sin())).collect()
}

/// A box round at its corners, clockwise from its top right.
pub fn rounded([l, t, r, b]: [f32; 4], c: f32) -> Vec<P> {
    let corners = [(r - c, t + c, -PI / 2.0), (r - c, b - c, 0.0), (l + c, b - c, PI / 2.0), (l + c, t + c, PI)];
    corners.into_iter().flat_map(|(x, y, from)| (0..=8).map(move |k| from + k as f32 * PI / 16.0).map(move |a| (x + c * a.cos(), y + c * a.sin()))).collect()
}

/// `p` inside the closed outline `poly` (ray casting).
pub fn inside(poly: &[P], p: P) -> bool {
    let mut hit = false;
    for (i, &(ax, ay)) in poly.iter().enumerate() {
        let (bx, by) = poly[(i + 1) % poly.len()];
        if (ay > p.1) != (by > p.1) && p.0 < ax + (p.1 - ay) * (bx - ax) / (by - ay) {
            hit = !hit;
        }
    }
    hit
}

/// An outline on a face, pushed `h` units out of it.
pub struct Prism {
    pub plane: Plane,
    pub outline: Vec<P>,
    pub h: f32,
}

impl Prism {
    pub fn disc(plane: Plane, at: P, r: f32, h: f32) -> Self {
        Self { plane, outline: circle(at, r), h }
    }

    pub fn cap(&self) -> Plane {
        self.plane.up(self.h)
    }

    pub fn ends(&self) -> impl Iterator<Item = V> + '_ {
        let cap = self.cap();
        self.outline.iter().flat_map(move |&p| [self.plane.at(p), cap.at(p)])
    }

    /// Its sides that face the viewer, each a four-cornered piece of the picture.
    pub fn sides(&self, pose: &Pose) -> Vec<[P; 4]> {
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
    pub fn faces(&self, pose: &Pose) -> (Vec<Vec<P>>, bool) {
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
    pub fn draw(&self, px: &mut Pixmap, pose: &Pose, colour: Color) -> bool {
        let (faces, cap) = self.faces(pose);
        solid(px, faces, colour);
        cap
    }

    /// The point `p` of the picture on it.
    pub fn covers(&self, pose: &Pose, p: P) -> bool {
        let ring = |plane: Plane| self.outline.iter().map(|&q| pose.at(plane.at(q))).collect::<Vec<_>>();
        inside(&ring(self.plane), p) || inside(&ring(self.cap()), p) || self.sides(pose).iter().any(|q| inside(q, p))
    }
}

/// Spots a dot takes across and down in `toon`: 3 x 3, its edges and tone lines smooth.
const SAMPLES: usize = 3;

/// A model of triangles (the revolver), each a group's (`tones` row), painted flat, Zdog's
/// look kept but its order not: a turned model's faces cross, so each spot takes the nearest
/// triangle (a depth buffer). Its tone is the band the light there falls in (over `bands[0]`
/// the row's first, over `bands[1]` its second, else its third), the light blended across
/// the triangle from its corners' (the test page's smooth bands, his pick 2026-12-08).
/// `SAMPLES` x `SAMPLES` spots a dot, averaged, laid over `px`.
pub fn toon(px: &mut Pixmap, pose: &Pose, tris: impl Iterator<Item = ([V; 3], [f32; 3], usize)>, tones: &[[Color; 3]], bands: [f32; 2]) {
    let (w, h) = (px.width() as usize, px.height() as usize);
    let (sw, sh, k) = (w * SAMPLES, h * SAMPLES, SAMPLES as f32);
    let mut depth = vec![f32::NEG_INFINITY; sw * sh];
    let mut tone = vec![u8::MAX; sw * sh];
    for (v, light, row) in tris {
        let p = v.map(|v| {
            let (x, y) = pose.at(v);
            (x * k, y * k, pose.turn(v)[2])
        });
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
        if area.abs() < 1e-6 {
            continue;
        }
        let span = |f: fn(&(f32, f32, f32)) -> f32, most: usize| {
            let (lo, hi) = p.iter().map(f).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            ((lo.floor().max(0.0) as usize).min(most), (hi.ceil().max(0.0) as usize).min(most))
        };
        let ((x0, x1), (y0, y1)) = (span(|q| q.0, sw), span(|q| q.1, sh));
        for y in y0..y1 {
            let gy = y as f32 + 0.5;
            for x in x0..x1 {
                let gx = x as f32 + 0.5;
                // Each corner's share of the spot: the triangle the spot makes with the other two.
                let a = ((p[1].0 - gx) * (p[2].1 - gy) - (p[1].1 - gy) * (p[2].0 - gx)) / area;
                let b = ((p[2].0 - gx) * (p[0].1 - gy) - (p[2].1 - gy) * (p[0].0 - gx)) / area;
                let c = 1.0 - a - b;
                let i = y * sw + x;
                let z = a * p[0].2 + b * p[1].2 + c * p[2].2;
                if a < 0.0 || b < 0.0 || c < 0.0 || z <= depth[i] {
                    continue;
                }
                depth[i] = z;
                let d = a * light[0] + b * light[1] + c * light[2];
                tone[i] = (row * 3
                    + if d > bands[0] {
                        0
                    } else if d > bands[1] {
                        1
                    } else {
                        2
                    }) as u8;
            }
        }
    }
    let palette: Vec<[f32; 4]> = tones.iter().flatten().map(|c| [c.r * c.a, c.g * c.a, c.b * c.a, c.a].map(|v| v * 255.0)).collect();
    for (j, out) in px.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (j % w * SAMPLES, j / w * SAMPLES);
        let mut sum = [0.0f32; 4];
        for i in (y..y + SAMPLES).flat_map(|y| (x..x + SAMPLES).map(move |x| y * sw + x)) {
            if let Some(c) = palette.get(tone[i] as usize) {
                sum = [0, 1, 2, 3].map(|n| sum[n] + c[n]);
            }
        }
        if sum[3] > 0.0 {
            // Over what is there: what shows of it through the model's see-through edge.
            let keep = 1.0 - sum[3] / (255.0 * (SAMPLES * SAMPLES) as f32);
            let [r, g, b, a] = [sum[0], sum[1], sum[2], sum[3]].map(|v| v / (SAMPLES * SAMPLES) as f32);
            let mix = |v: f32, under: u8| (v + under as f32 * keep).round().min(255.0) as u8;
            let a = mix(a, out.alpha());
            *out = tiny_skia::PremultipliedColorU8::from_rgba(mix(r, out.red()).min(a), mix(g, out.green()).min(a), mix(b, out.blue()).min(a), a).unwrap_or(*out);
        }
    }
}

pub fn path<'p>(polys: impl IntoIterator<Item = &'p [P]>) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for poly in polys {
        for (k, &(x, y)) in poly.iter().enumerate() {
            if k == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        b.close();
    }
    b.finish()
}

/// iced's colour as tiny-skia's.
pub fn skia(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba(c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0), c.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK)
}

/// Outlines filled in one go (no seams where they meet), through `at`.
pub fn fill<'p>(px: &mut Pixmap, polys: impl IntoIterator<Item = &'p [P]>, colour: Color, at: Transform) {
    if let Some(path) = path(polys) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(skia(colour));
        px.fill_path(&path, &paint, FillRule::Winding, at, None);
    }
}

/// `pm` (`s` dots a unit) on a face (`at`), its middle at `(x, y)` units, turned `turn`
/// radians. Square on the picture at its own size (at rest): on whole dots, sharp.
pub fn picture(px: &mut Pixmap, pm: &Pixmap, at: Transform, (x, y): P, s: f32, turn: f32, opacity: f32) {
    let mut t = at.pre_translate(x, y).pre_concat(Transform::from_rotate(turn.to_degrees())).pre_scale(1.0 / s, 1.0 / s).pre_translate(-(pm.width() as f32) / 2.0, -(pm.height() as f32) / 2.0);
    let square = (t.sx - 1.0).abs() < 1e-3 && (t.sy - 1.0).abs() < 1e-3 && t.kx.abs() < 1e-3 && t.ky.abs() < 1e-3;
    if square {
        (t.tx, t.ty) = (t.tx.round(), t.ty.round());
    }
    let quality = if square { FilterQuality::Nearest } else { FilterQuality::Bilinear };
    px.draw_pixmap(0, 0, pm.as_ref(), &PixmapPaint { opacity, quality, ..PixmapPaint::default() }, t, None);
}

/// A picture (`icon::svg`, its straight colour) as tiny-skia's premultiplied one.
pub fn raster(data: &[u8], size: u32, colour: Color) -> Option<Pixmap> {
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
/// meeting at an edge leave a light seam there (his photo 2026-11-28, each camera button's
/// side and top). Each face turned the same way round on the picture first, so where faces
/// overlap their windings add and never cancel into a hole.
pub fn solid(px: &mut Pixmap, faces: Vec<Vec<P>>, colour: Color) {
    cut(px, faces, Vec::new(), colour);
}

/// `solid` less `holes`, each lying in a face: turned the other way round, its
/// winding takes that face's back off, and only that, so a hole another face covers stays
/// covered.
pub fn cut(px: &mut Pixmap, mut faces: Vec<Vec<P>>, mut holes: Vec<Vec<P>>, colour: Color) {
    let twice_area = |face: &[P]| -> f32 { face.iter().zip(face.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum() };
    for face in &mut faces {
        if twice_area(face) < 0.0 {
            face.reverse();
        }
    }
    for hole in &mut holes {
        if twice_area(hole) > 0.0 {
            hole.reverse();
        }
    }
    fill(px, faces.iter().chain(&holes).map(Vec::as_slice), colour, Transform::identity());
}

/// Faces of one colour in one fill, a hairline of `rim` round them: a part lying over
/// another of its colour, cut from it (the camera's flash parts, the revolver's plate).
pub fn rimmed(px: &mut Pixmap, faces: Vec<Vec<P>>, colour: Color, rim: Color) {
    if let Some(path) = path(faces.iter().map(Vec::as_slice)) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(skia(rim));
        // 2 wide on the edges: the fill over it leaves the outer 1.
        px.stroke_path(&path, &paint, &Stroke { width: 2.0, ..Stroke::default() }, Transform::identity(), None);
    }
    solid(px, faces, colour);
}

/// Lines 1 wide (the rulebook's hairline) in `colour`, already on the picture.
pub fn stroke(px: &mut Pixmap, lines: PathBuilder, colour: Color) {
    if let Some(path) = lines.finish() {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(skia(colour));
        px.stroke_path(&path, &paint, &Stroke { width: 1.0, ..Stroke::default() }, Transform::identity(), None);
    }
}

/// A picture's key: repaint only when it changes.
pub fn hash(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// A finished picture as the window's premultiplied `0xAARRGGBB` (`draw_pixels`).
pub fn pixels(px: &Pixmap) -> std::sync::Arc<[u32]> {
    px.pixels().iter().map(|p| (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_the_viewer_line_turns_clockwise_on_the_picture() {
        let m = about([0.0, 0.0, 1.0], PI / 2.0);
        let p = Pose::new(m, 1.0, (0.0, 0.0)).at([1.0, 0.0, 0.0]);
        // Right turns to down (y runs down): clockwise as seen.
        assert!(p.0.abs() < 1e-5 && (p.1 - 1.0).abs() < 1e-5, "{p:?}");
    }

    #[test]
    fn a_face_maps_there_and_back() {
        let plane = Plane { o: [-1.0, -2.0, 3.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] };
        let pose = Pose::new(mul(about([1.0, 0.0, 0.0], 0.4), about([0.0, 1.0, 0.0], -0.3)), 2.5, (10.0, 20.0));
        let t = pose.face(plane);
        let q = (3.0, 4.0);
        let mut pts = [tiny_skia::Point::from_xy(q.0, q.1)];
        t.map_points(&mut pts);
        let (x, y) = pose.at(plane.at(q));
        assert!((pts[0].x - x).abs() < 1e-4 && (pts[0].y - y).abs() < 1e-4);
    }
}
