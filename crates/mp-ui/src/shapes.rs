//! Material's rounded shapes as Caelestia draws them: m3shapes @8a6fe89 (a C++ port of
//! androidx graphics-shapes; on disk at `~/.local/share/caelestia-test/src/m3shapes-8a6fe89/`).
//! The seven here carry the same numbers as Google's own `MaterialShapes.kt` (Compose at the
//! Material Sheet's pinned commit; checked 2026-12-03, Material Look step 12).
//! A polygon's corners are cut round (`core/roundedpolygon.cpp`; none of the shapes drawn
//! here has smoothing), each corner's arc one cubic, the sides straight cubics between.
//! The morph between two (`morph/*.cpp`) is drawn our plain way (his pick 2026-11-26:
//! "caelesita's numbers, plain way - but make sure the animations look identical"): both
//! outlines measured by length as m3shapes measures them, their corners paired nearest
//! first as m3shapes pairs them, and the points at paired lengths blended, where m3shapes
//! cuts and blends the cubics themselves. Used by the music box's cookie and its loading
//! shape (`music/loading.rs`; the recorder's moving button that first used it went with
//! the camera, 2026-11-27), and the left panel's timer clock (`calendar/face.rs`, `MELT`).

use std::f32::consts::PI;
use std::sync::LazyLock;

/// A point.
pub type P = (f32, f32);
/// Its two ends and two handles.
type Cubic = [P; 4];

/// m3shapes' `DistanceEpsilon`.
const EPS: f32 = 1e-4;
/// Points along a morph's outline, besides each cubic's ends (about 0.6 dots apart on the
/// recorder's button).
const SAMPLES: usize = 512;

/// A rounded polygon: its outline from corner 0's arc on, as m3shapes measures it (each
/// corner's arc, a point where unrounded, then the side to the next), and its corners.
#[derive(Clone)]
pub struct Shape {
    cubics: Vec<Cubic>,
    corners: Vec<Corner>,
}

#[derive(Clone, Copy)]
struct Corner {
    /// Half way between its arc's ends (`featureRepresentativePoint`).
    mid: P,
    convex: bool,
}

impl Shape {
    /// `RoundedPolygonShape(vertices, roundings)`: each corner cut round by a circle of its
    /// radius meeting both sides, the cuts shrunk where a side's two would overlap.
    fn new(v: &[P], round: &[f32]) -> Self {
        let n = v.len();
        let (before, after) = (|i: usize| v[(i + n - 1) % n], |i: usize| v[(i + 1) % n]);
        // Each corner's directions to its neighbours and the cut it wants (`expectedRoundCut`).
        let wants: Vec<(P, P, f32)> = (0..n)
            .map(|i| {
                let (d1, d2) = (unit(sub(before(i), v[i])), unit(sub(after(i), v[i])));
                let cos = dot(d1, d2);
                let sin = (1.0 - cos * cos).sqrt();
                (d1, d2, if sin > 1e-3 { round[i] * (cos + 1.0) / sin } else { 0.0 })
            })
            .collect();
        // A side's share of its cuts (`cutAdjusts`).
        let share: Vec<f32> = (0..n)
            .map(|i| {
                let (want, side) = (wants[i].2 + wants[(i + 1) % n].2, len(sub(after(i), v[i])));
                if want > side { side / want } else { 1.0 }
            })
            .collect();
        let arcs: Vec<Cubic> = (0..n)
            .map(|i| {
                let (d1, d2, want) = wants[i];
                let cut = (want * share[(i + n - 1) % n]).min(want * share[i]);
                if want < EPS || cut < EPS || round[i] < EPS {
                    return [v[i]; 4];
                }
                let r = round[i] * cut / want;
                let centre = add(v[i], scale(unit(add(d1, d2)), r.hypot(cut)));
                arc(centre, add(v[i], scale(d1, cut)), add(v[i], scale(d2, cut)))
            })
            .collect();
        let corners = (0..n).map(|i| Corner { mid: scale(add(arcs[i][0], arcs[i][3]), 0.5), convex: cross(sub(v[i], before(i)), sub(after(i), v[i])) > 0.0 }).collect();
        let cubics = (0..n).flat_map(|i| [arcs[i], line(arcs[i][3], arcs[(i + 1) % n][0])]).collect();
        Self { cubics, corners }
    }

    /// Every point moved by `f` (`transformed`).
    fn map(&self, f: impl Fn(P) -> P) -> Self {
        Self { cubics: self.cubics.iter().map(|c| c.map(&f)).collect(), corners: self.corners.iter().map(|c| Corner { mid: f(c.mid), ..*c }).collect() }
    }

    /// Turned `degrees` (`MaterialShapes::rotated`).
    fn turned(&self, degrees: f32) -> Self {
        let (sin, cos) = (degrees * PI / 180.0).sin_cos();
        self.map(|(x, y)| (x * cos - y * sin, x * sin + y * cos))
    }

    /// Fitted, centred, into the unit square (`normalized`): by the cubics' ends and
    /// handles, corner 0's arc in two halves (`buildCubics` starts the outline half way
    /// round it), as m3shapes' rough bounds.
    fn normalized(&self) -> Self {
        let first = split(&self.cubics[0]);
        let points = self.cubics[1..].iter().chain(&first).flatten();
        let (x0, y0, x1, y1) = points.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(a, b, c, d), p| (a.min(p.0), b.min(p.1), c.max(p.0), d.max(p.1)));
        let side = (x1 - x0).max(y1 - y0);
        let (ox, oy) = ((side - (x1 - x0)) / 2.0 - x0, (side - (y1 - y0)) / 2.0 - y0);
        self.map(|(x, y)| ((x + ox) / side, (y + oy) / side))
    }

    /// The corners' arcs, each `steps + 1` points; the sides are the lines between.
    pub fn points(&self, steps: usize) -> Vec<P> {
        self.cubics.iter().step_by(2).flat_map(|c| (0..=steps).map(move |s| at(c, s as f32 / steps as f32))).collect()
    }
}

/// m3shapes' `circularArc`: the arc round `c` from `a` to `b` as one cubic.
fn arc(c: P, a: P, b: P) -> Cubic {
    let (p0, p1) = (unit(sub(a, c)), unit(sub(b, c)));
    let (r0, r1) = ((-p0.1, p0.0), (-p1.1, p1.0));
    let cos = dot(p0, p1);
    if cos > 0.999 {
        return line(a, b);
    }
    let way = if dot(r0, sub(b, c)) >= 0.0 { 1.0 } else { -1.0 };
    let k = len(sub(a, c)) * 4.0 / 3.0 * ((2.0 * (1.0 - cos)).sqrt() - (1.0 - cos * cos).sqrt()) / (1.0 - cos) * way;
    [a, add(a, scale(r0, k)), sub(b, scale(r1, k)), b]
}

/// `straightLine`: handles a third of the way along.
fn line(a: P, b: P) -> Cubic {
    [a, mix(a, b, 1.0 / 3.0), mix(a, b, 2.0 / 3.0), b]
}

/// A cubic split in two at its middle.
fn split(c: &Cubic) -> [Cubic; 2] {
    let (ab, bc, cd) = (mix(c[0], c[1], 0.5), mix(c[1], c[2], 0.5), mix(c[2], c[3], 0.5));
    let (abc, bcd) = (mix(ab, bc, 0.5), mix(bc, cd, 0.5));
    let m = mix(abc, bcd, 0.5);
    [[c[0], ab, abc, m], [m, bcd, cd, c[3]]]
}

/// The point at `t` along a cubic.
fn at(c: &Cubic, t: f32) -> P {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    (0..4).fold((0.0, 0.0), |s, i| add(s, scale(c[i], w[i])))
}

/// m3shapes' `LengthMeasurer`: a cubic's length taken as 3 straight steps, and where along
/// it (its `t`) length `m` is reached.
const STEPS: usize = 3;
fn measure(c: &Cubic, m: f32) -> (f32, f32) {
    let (mut prev, mut total) = (c[0], 0.0);
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let p = at(c, t);
        let step = len(sub(p, prev));
        // The total kept, not `m` less what is left: with `m` infinite that is no number.
        if step >= m - total {
            return (t - (1.0 - (m - total) / step) / STEPS as f32, m);
        }
        total += step;
        prev = p;
    }
    (1.0, total)
}

/// A shape measured (`MeasuredPolygon`): where along its outline (0 to 1) each cubic ends,
/// each corner sits (its arc's middle), and the point at any length.
struct Measured<'a> {
    shape: &'a Shape,
    ends: Vec<f32>,
    sizes: Vec<f32>,
}

impl<'a> Measured<'a> {
    fn new(shape: &'a Shape) -> Self {
        let sizes: Vec<f32> = shape.cubics.iter().map(|c| measure(c, f32::INFINITY).1).collect();
        let total: f32 = sizes.iter().sum();
        let ends = sizes.iter().scan(0.0, |s, l| {
            *s += l;
            Some(*s / total)
        });
        Self { shape, ends: ends.collect(), sizes }
    }

    fn start(&self, i: usize) -> f32 {
        if i == 0 { 0.0 } else { self.ends[i - 1] }
    }

    /// Corner `k`'s place along the outline: its arc is cubic `2k`.
    fn corner(&self, k: usize) -> f32 {
        (self.start(2 * k) + self.ends[2 * k]) / 2.0 % 1.0
    }

    /// The point `p` of the way along.
    fn at(&self, p: f32) -> P {
        let i = self.ends.partition_point(|&e| e < p).min(self.ends.len() - 1);
        let (from, c) = (self.start(i), &self.shape.cubics[i]);
        if self.ends[i] - from < 1e-7 {
            return c[0];
        }
        at(c, measure(c, (p - from) / (self.ends[i] - from) * self.sizes[i]).0)
    }
}

/// `progressInRange`, round the loop.
fn within(p: f32, from: f32, to: f32) -> bool {
    if to >= from { (from..=to).contains(&p) } else { p >= from || p <= to }
}

/// `progressDistance`.
fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

/// `linearMap`: `x` on the first outline to the second, straight between paired corners.
fn follow(pairs: &[(f32, f32)], x: f32, back: bool) -> f32 {
    let get = |i: usize| if back { (pairs[i].1, pairs[i].0) } else { pairs[i] };
    let n = pairs.len();
    let i = (0..n).find(|&i| within(x, get(i).0, get((i + 1) % n).0)).unwrap_or(0);
    let (a, b) = (get(i), get((i + 1) % n));
    let (wide, tall) = ((b.0 - a.0).rem_euclid(1.0), (b.1 - a.1).rem_euclid(1.0));
    let along = if wide < 0.001 { 0.5 } else { (x - a.0).rem_euclid(1.0) / wide };
    (a.1 + tall * along).rem_euclid(1.0)
}

/// `featureMapper`: the two outlines' corners paired nearest first, convex with convex,
/// never two too close or crossing; each pair (place on the first, place on the second),
/// in order along the first.
fn pairs(a: &Measured, b: &Measured) -> Vec<(f32, f32)> {
    let (ca, cb) = (&a.shape.corners, &b.shape.corners);
    let mut near: Vec<(f32, usize, usize)> = Vec::new();
    for (i, x) in ca.iter().enumerate() {
        for (j, y) in cb.iter().enumerate() {
            if x.convex == y.convex {
                let d = sub(x.mid, y.mid);
                near.push((dot(d, d), i, j));
            }
        }
    }
    near.sort_by(|x, y| x.0.total_cmp(&y.0));
    match near.len() {
        0 => return vec![(0.0, 0.0), (0.5, 0.5)],
        1 => {
            let (p, q) = (a.corner(near[0].1), b.corner(near[0].2));
            return vec![(p, q), ((p + 0.5) % 1.0, (q + 0.5) % 1.0)];
        }
        _ => {}
    }
    let (mut out, mut used) = (Vec::<(f32, f32)>::new(), (vec![false; ca.len()], vec![false; cb.len()]));
    for (_, i, j) in near {
        if used.0[i] || used.1[j] {
            continue;
        }
        let (p, q) = (a.corner(i), b.corner(j));
        let at = out.partition_point(|m| m.0 < p);
        let n = out.len();
        if n >= 1 {
            let (before, after) = (out[(at + n - 1) % n], out[at % n]);
            if apart(p, before.0) < EPS || apart(p, after.0) < EPS || apart(q, before.1) < EPS || apart(q, after.1) < EPS {
                continue;
            }
            if n > 1 && !within(q, before.1, after.1) {
                continue;
            }
        }
        out.insert(at, (p, q));
        used.0[i] = true;
        used.1[j] = true;
    }
    out
}

/// One shape into another (`Morph`): the same places along both outlines, paired by their
/// corners, blended.
pub struct Morph {
    from: Vec<P>,
    to: Vec<P>,
}

impl Morph {
    pub fn new(a: &Shape, b: &Shape) -> Self {
        let (ma, mb) = (Measured::new(a), Measured::new(b));
        let pairs = pairs(&ma, &mb);
        // Even steps round the first, and every cubic's ends on both, so no corner is cut.
        let mut places: Vec<f32> = (0..SAMPLES).map(|k| k as f32 / SAMPLES as f32).chain(ma.ends.iter().copied()).chain(mb.ends.iter().map(|&q| follow(&pairs, q, true))).map(|p| p.rem_euclid(1.0)).collect();
        places.sort_by(f32::total_cmp);
        places.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
        Self { from: places.iter().map(|&p| ma.at(p)).collect(), to: places.iter().map(|&p| mb.at(follow(&pairs, p, false))).collect() }
    }

    /// The outline `t` of the way (0 the first shape, 1 the second).
    pub fn at(&self, t: f32) -> impl Iterator<Item = P> + '_ {
        self.from.iter().zip(&self.to).map(move |(&a, &b)| mix(a, b, t))
    }

    /// Its farthest point from the square's middle, either end (a blend lies between).
    pub fn reach(&self) -> f32 {
        self.from.iter().chain(&self.to).map(|&p| len(sub(p, (0.5, 0.5)))).fold(0.0, f32::max)
    }
}

/// `RoundedPolygonShape(numVertices, radius)` / `Shapes::star`: corners round the middle
/// from the right, each `radius[i % len]` out, all rounded `round`.
fn ring(n: usize, radius: &[f32], round: f32) -> Shape {
    let v: Vec<P> = (0..n)
        .map(|i| {
            let (r, a) = (radius[i % radius.len()], 2.0 * PI / n as f32 * i as f32);
            (r * a.cos(), r * a.sin())
        })
        .collect();
    Shape::new(&v, &vec![round; n])
}

/// `MaterialShapes::customPolygon`: `points` (x, y, rounding) repeated `reps` times round
/// (0.5, 0.5), each repeat mirrored when `mirror` (`doRepeat`).
fn custom(points: &[(f32, f32, f32)], reps: usize, mirror: bool) -> Shape {
    let polar = |&(x, y, r): &(f32, f32, f32)| ((y - 0.5).atan2(x - 0.5) * 180.0 / PI, (x - 0.5).hypot(y - 0.5), r);
    let out = |a: f32, d: f32, r: f32| (0.5 + (a * PI / 180.0).cos() * d, 0.5 + (a * PI / 180.0).sin() * d, r);
    let mut all = Vec::new();
    if mirror {
        let p: Vec<_> = points.iter().map(polar).collect();
        let section = 360.0 / (reps * 2) as f32;
        for rep in 0..reps * 2 {
            for index in 0..p.len() {
                let i = if rep % 2 == 0 { index } else { p.len() - 1 - index };
                if i > 0 || rep % 2 == 0 {
                    let a = if rep % 2 == 0 { section * rep as f32 + p[i].0 } else { section * rep as f32 + section - p[i].0 + 2.0 * p[0].0 };
                    all.push(out(a, p[i].1, p[i].2));
                }
            }
        }
    } else {
        for rep in 0..reps {
            let (sin, cos) = (2.0 * PI / reps as f32 * rep as f32).sin_cos();
            all.extend(points.iter().map(|&(x, y, r)| {
                let (dx, dy) = (x - 0.5, y - 0.5);
                (dx * cos - dy * sin + 0.5, dx * sin + dy * cos + 0.5, r)
            }));
        }
    }
    let v: Vec<P> = all.iter().map(|p| (p.0, p.1)).collect();
    Shape::new(&v, &all.iter().map(|p| p.2).collect::<Vec<_>>())
}

/// m3shapes' `cookie9Sided` before its fitting: `star(9, 1, 0.8, rounding 0.5)` turned
/// -90 degrees (a bump at the top).
fn cookie9() -> Shape {
    ring(18, &[1.0, 0.8], 0.5).turned(-90.0)
}

/// The left panel's timer clock (Calendar Timer plan, picks 5 and 9): Material's
/// `cookie12Sided` (`star(12, 1, 0.8, rounding 0.5)` turned -90 degrees, a bump at the
/// top; m3shapes `materialshapes.cpp`) melting into `Shapes::circle(8)` for a Pomodoro's
/// break, both fitted to the unit square.
pub static MELT: LazyLock<Morph> = LazyLock::new(|| {
    let cookie = ring(24, &[1.0, 0.8], 0.5).turned(-90.0).normalized();
    let circle = ring(8, &[1.0 / (PI / 8.0).cos()], 1.0).normalized();
    Morph::new(&cookie, &circle)
});

/// Caelestia's `LoadingIndicator` shapes with no icon inside (`containsIcon` false, so the
/// pentagon too; Compose's `IndeterminateIndicatorPolygons`, the same seven in the same
/// order), in turn, each fitted to the unit square (`materialshapes.cpp`).
pub static LOADING: LazyLock<[Shape; 7]> = LazyLock::new(|| {
    let theta = PI / 8.0;
    [
        custom(&[(0.193, 0.277, 0.053), (0.176, 0.055, 0.053)], 10, false),
        cookie9(),
        custom(&[(0.500, -0.009, 0.172), (1.030, 0.365, 0.164), (0.828, 0.970, 0.169)], 1, true),
        custom(&[(0.961, 0.039, 0.426), (1.001, 0.428, 0.0), (1.000, 0.609, 1.0)], 2, true),
        ring(16, &[1.0, 0.8], 0.15),
        custom(&[(1.237, 1.236, 0.258), (0.500, 0.918, 0.233)], 4, false),
        // `Shapes::circle(8)` (its corners' radius 1 on a polygon 1 / cos(pi / 8) out),
        // squashed to 0.64 tall and turned -45 degrees.
        ring(8, &[1.0 / theta.cos()], 1.0).map(|(x, y)| (x, y * 0.64)).turned(-45.0),
    ]
    .map(|s| s.normalized())
});

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn scale(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}
fn mix(a: P, b: P, t: f32) -> P {
    add(a, scale(sub(b, a), t))
}
fn dot(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn cross(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}
fn len(a: P) -> f32 {
    a.0.hypot(a.1)
}
fn unit(a: P) -> P {
    scale(a, 1.0 / len(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loading_shapes_fill_their_square_with_their_corners() {
        // Corners for SoftBurst, Cookie9, Pentagon, Pill, Sunny, Cookie4, Oval; the stars'
        // every other one convex.
        for (s, n) in LOADING.iter().zip([20, 18, 5, 10, 16, 8, 8]) {
            assert_eq!(s.corners.len(), n);
            let convex = s.corners.iter().filter(|c| c.convex).count();
            assert!(convex == n || convex * 2 == n || n == 10, "{n} corners, {convex} convex");
            // The drawn edge inside the square, near it across or down (the fit is by the
            // handles, which stand out from the curve: Cookie4's sharp corners, one cubic
            // each, by 6 % a side, so it draws smaller in Caelestia's too).
            let m = Measured::new(s);
            let edge: Vec<P> = m.ends.iter().map(|&p| m.at(p)).chain(s.points(16)).collect();
            let (x0, y0, x1, y1) = edge.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(a, b, c, d), p| (a.min(p.0), b.min(p.1), c.max(p.0), d.max(p.1)));
            assert!(x0 > -1e-3 && y0 > -1e-3 && x1 < 1.0 + 1e-3 && y1 < 1.0 + 1e-3, "{x0} {y0} {x1} {y1}");
            assert!((x1 - x0).max(y1 - y0) > 0.87, "{x0} {y0} {x1} {y1}");
        }
    }

    #[test]
    fn a_morph_runs_from_one_shape_to_the_next() {
        let n = LOADING.len();
        for i in 0..n {
            let (a, b) = (&LOADING[i], &LOADING[(i + 1) % n]);
            let m = Morph::new(a, b);
            // Its ends are the two outlines, read straight off their cubics (not through the
            // measure the morph walks): every point on one, and the whole of it covered.
            for (shape, t) in [(a, 0.0), (b, 1.0)] {
                let dense: Vec<P> = shape.cubics.iter().flat_map(|c| (0..200).map(move |k| at(c, k as f32 / 200.0))).collect();
                let ours: Vec<P> = m.at(t).collect();
                let near = |p: P, set: &[P]| set.iter().map(|&q| len(sub(p, q))).fold(f32::MAX, f32::min);
                for &p in &ours {
                    assert!(near(p, &dense) < 2e-3, "shape {i} at {t}: {p:?} off the outline");
                }
                for &q in dense.iter().step_by(25) {
                    assert!(near(q, &ours) < 1e-2, "shape {i} at {t}: {q:?} not covered");
                }
            }
            assert!(m.reach() < 0.75, "{}", m.reach());
        }
    }
}
