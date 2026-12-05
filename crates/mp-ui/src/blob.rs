//! The melting shape: a menu grows out of the frame round the screen like a drop of
//! water joining another (Caelestia Menus step 1 piece 5, his picks 2026-11-21).
//! Caelestia's blobs (caelestia-dots/shell @0e6da61, `plugin/src/Caelestia/Blobs`:
//! `shaders/blob.frag` the shape, `blobshape.cpp` the numbers handed to it,
//! `blobrect.cpp` the jelly), ported line for line: each panel a rounded box, the frame
//! the window room's outside, joined by a round fillet `style::MELT` wide. Drawn on the
//! processor into a dot picture for `Renderer::draw_pixels`, holding only what the
//! frame and top bar under it (mp-wallpaper, the bar) don't already show, so the three
//! add up to Caelestia's one piece and its one shadow.
//!
//! Ours where Caelestia's can't be or has no use here: edges a 1-dot ramp like
//! mp-wallpaper's frame (his pick 2026-11-21, over Caelestia's 2-dot
//! `smoothstep(-fwidth, fwidth)`), so the two meet without a line; the shadow worked out
//! from each dot's distance to the shape (`Shadow`) instead of a blurred copy of the
//! picture; no "sinks" (the frame's wall giving way to a panel still behind it: a menu's
//! sheet can't take the bar's dots away; steps 2-5 settle it); no outer box (Caelestia's
//! sits 50 past the screen, so on screen its frame is the room's outside alone); no
//! exclude lists or per-corner radii (no user); the jelly on the exact time between
//! pictures (Caelestia's clock counts whole milliseconds); two panels' fillet kept inside
//! the box round the pair, so two whose sides lie in one line keep that side straight
//! (Caelestia's smooth-min bulges it ~5 out: the speaker menu over the side panel,
//! Caelestia Menus step 3, his photo 2026-11-21).

use std::f32::consts::SQRT_2;
use std::sync::Arc;

use iced::time::Instant;
use iced::{Color, Point, Rectangle, Size};

use crate::colours::Colours;
use crate::{shape, style};

/// The jelly at rest: no stretch.
pub const REST: [f32; 3] = [1.0, 0.0, 1.0];

/// blob.frag keeps 16 panels at most (`dArr[16]`).
const MOST: usize = 16;
/// Tiles of 8 x 8 dots (Caelestia Menus plan: whole-inside filled flat, whole-outside
/// skipped, only edge tiles per dot).
const TILE: usize = 8;
/// The most cores one picture is painted on.
const CORES: usize = 4;

/// The frame round the screen, Caelestia's `BlobInvertedRect`: all but the window room,
/// whose corners are `radius` round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub room: Rectangle,
    pub radius: f32,
    /// The screen it lies round: its outer edge.
    pub screen: Size,
}

impl Frame {
    /// The frame as mp-wallpaper and the bar draw it on a screen this big, read live:
    /// niri's struts left, right and bottom, the top bar (`style::BAR`) on top, the
    /// room's corner niri's window corner plus its gap (`shape::corner`).
    pub fn read(screen: Size) -> Self {
        let s = shape::struts();
        let room = Rectangle { x: s.left, y: style::BAR, width: screen.width - s.left - s.right, height: screen.height - style::BAR - s.bottom };
        Self { room, radius: shape::corner(), screen }
    }

    /// How far a point lies out in the room (inside the frame: below 0), blob.frag's
    /// `-dInner`; mp-wallpaper's `cover` is the same distance.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let (cx, cy, hw, hh) = centre_half(self.room);
        -sd_rounded_box(x - cx, y - cy, hw, hh, self.radius)
    }
}

/// One menu's body, Caelestia's `BlobRect` (its `PanelBg`): a rounded box, stretched by
/// its jelly about its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    pub bounds: Rectangle,
    pub radius: f32,
    /// `Jelly::matrix`; `REST` when still.
    pub jelly: [f32; 3],
}

impl Panel {
    /// Where it can change the picture at all: its box as the jelly stretches it, out a
    /// fillet or the shadow's fade more, whichever is further. A sheet this big holds
    /// all of it.
    pub fn reach(&self, shadow: &Shadow) -> Rectangle {
        let r = Rect::new(self);
        let out = style::MELT.max(shadow.fade).ceil() + 1.0;
        Rectangle { x: r.cx - r.shx - out, y: r.cy - r.shy - out, width: 2.0 * (r.shx + out), height: 2.0 * (r.shy + out) }
    }

    /// `reach` whatever its jelly does, up to `Jelly`'s most stretch either way: the room a
    /// sheet keeps while the panel moves, so a stretch never runs off it.
    pub fn reach_any(&self, shadow: &Shadow) -> Rectangle {
        let most = 1.0 + Jelly::MOST;
        // A stretch s along any way and 1/s across reaches at most s along an axis plus
        // (s - 1/s) / 2 of the other side's half.
        Self { jelly: [most, (most - 1.0 / most) / 2.0, most], ..*self }.reach(shadow)
    }
}

/// Caelestia's one shadow under frame, bar and menus (Qt 6.12's `MultiEffect`: black at
/// `strength`, `blurMax`), mixed as mp-wallpaper mixes the frame's: the shape itself
/// plus 3 to 5 copies blurred 2, 4, 8, 16, 32 wide, weighted Qt's way. Here each copy
/// comes from a dot's distance to the shape, as a straight edge blurs (exact along
/// one), not a blurred copy of the picture; how close that comes is measured in the
/// tests. Kept Caelestia's in Material Look step 8 (2026-12-01): mp-wallpaper's frame
/// casts the same one and the two must meet without a seam, so it changes only with the
/// frame's own step (Material's standard side sheet casts none, level 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    strength: f32,
    /// [0]: the shape itself; [k]: copy k, blurred `2^k` wide.
    weight: [f32; 6],
    copies: usize,
    /// How far out from a straight edge the shadow lasts: past it, under half a level
    /// (mp-wallpaper's `reach` and a half).
    fade: f32,
}

impl Shadow {
    /// Qt's weights for `blurMax` (mp-wallpaper's `shadow_setup`, from qtdeclarative
    /// v6.12.0 `qquickmultieffect.cpp`).
    pub fn new(strength: f32, blur_max: f32) -> Self {
        let strength = strength.clamp(0.0, 1.0);
        let level = if blur_max > 32.0 { 3 } else if blur_max > 16.0 { 2 } else { 1 };
        let lod = (blur_max / 64.0).sqrt() * 1.2 - 0.2;
        let mut weight = [0.0f32; 6];
        for (i, w) in weight.iter_mut().enumerate() {
            *w = (1.0 - (lod - (0.1 + 0.2 * i as f32)).abs() * 2.0).clamp(0.0, 1.0);
        }
        let sum: f32 = weight.iter().sum();
        let copies = if blur_max > 0.0 && strength > 0.0 && sum > 0.0 { level + 2 } else { 0 };
        weight = if copies > 0 { weight.map(|w| w / sum) } else { [0.0; 6] };
        let mut s = Self { strength, weight, copies, fade: 0.0 };
        if copies > 0 {
            let reach = (0..256).find(|&r| s.layer(0.0, s.blur(r as f32 + 0.5)).0 * 255.0 < 0.5).unwrap_or(256);
            s.fade = reach as f32 + 0.5;
        }
        s
    }

    /// From mp-theme's colours.toml, the frame's own two numbers.
    pub fn of(colours: &Colours) -> Self {
        Self::new(colours.shadow, colours.shadow_blur)
    }

    /// The shadow's alpha (black) `delta` out from a straight edge of the frame: what the
    /// frame casts along the bar (the bar ripple casts the same under its wave).
    pub fn edge(&self, delta: f32) -> f32 {
        self.layer(0.0, self.blur(delta)).0
    }

    /// The blurred copies together, `delta` out from a straight edge.
    fn blur(&self, delta: f32) -> f32 {
        (1..=self.copies).map(|k| self.weight[k] * 0.5 * erfc(delta / ((1 << k) as f32 * SQRT_2))).sum()
    }

    /// One layer of frame and panels over a dot it covers `c` of, the copies `blur`
    /// there: the dot's alpha and its colour's share, multieffect.frag's mix as
    /// mp-wallpaper's `paint_frame` lays it.
    fn layer(&self, c: f32, blur: f32) -> (f32, f32) {
        self.lay(c, self.weight[0] * c + blur)
    }

    /// The mix itself, the whole shadow there `s`.
    fn lay(&self, c: f32, s: f32) -> (f32, f32) {
        let shown = c + (1.0 - c) * (1.0 - s);
        ((self.strength * (1.0 - c) * s + c * shown).min(1.0), c * shown)
    }
}

/// A shadow with `Shadow::blur` tabled from a dot inside to past the fade, every 1/16 of
/// a dot: made once a picture, so a dot looks it up instead of working out an `exp` for
/// each copy.
struct Blur {
    shadow: Shadow,
    table: Vec<f32>,
}

impl Blur {
    const STEP: f32 = 16.0;

    fn new(shadow: &Shadow) -> Self {
        let table = (0..((shadow.fade + 2.0) * Self::STEP) as usize).map(|i| shadow.blur(i as f32 / Self::STEP - 1.0)).collect();
        Self { shadow: *shadow, table }
    }

    fn at(&self, delta: f32) -> f32 {
        let f = ((delta + 1.0) * Self::STEP).clamp(0.0, (self.table.len() - 2) as f32);
        let i = f as usize;
        self.table[i] + (self.table[i + 1] - self.table[i]) * (f - i as f32)
    }

    /// `Shadow::layer` at a distance `delta` out from the shape's edge.
    fn layer(&self, delta: f32) -> (f32, f32) {
        let c = cover(delta);
        self.shadow.layer(c, self.at(delta))
    }
}

/// The sheet's picture for `area` (the sheet's place on the screen, in whole dots):
/// frame, panels and their shadow as one piece, less what the frame under it already
/// shows, so laid over mp-wallpaper's frame the two add up to Caelestia's look; a dot
/// the frame alone decides stays clear. Premultiplied `0xAARRGGBB`, `area.width` dots a
/// row, for `Renderer::draw_pixels`. Painted in 8 x 8 tiles: one out of every panel's
/// reach or wholly frame skipped, one wholly inside a panel filled flat, the rest dot
/// by dot. The rows of tiles are shared out over up to `CORES` cores, taking turns (a
/// body's middle is cheap and its edges dear, so turns even the load): on one core the
/// bar's clock menu took 2.3 ms a picture, over half of the big screen's 4.2.
///
/// Along a straight side, away from every corner, a dot depends only on how far it is
/// from that side (`Scene::flat`): there one column of a tile row is worked out and
/// copied along it, or one row of a tile down it. The left panel at full size painted
/// ~450k edge dots one by one, 6.6 ms a picture on the big screen (measured
/// 2026-11-26); the copies come out dot for dot the same (test
/// `straight_sides_copy_dot_for_dot`).
pub fn paint(frame: &Frame, panels: &[Panel], area: Rectangle, colour: Color, shadow: &Shadow) -> Arc<[u32]> {
    paint_with(frame, panels, &[area], colour, shadow, true).pop().unwrap_or_else(|| Arc::from([]))
}

/// `paint` for several areas at once, one shadow table and one share-out over the
/// cores for all (the drawer paints four strips round a body's middle: four of each
/// cost ~0.5 ms a picture), with the straight sides copied (`copy`) or every dot
/// worked out.
fn paint_with(frame: &Frame, panels: &[Panel], areas: &[Rectangle], colour: Color, shadow: &Shadow, copy: bool) -> Vec<Arc<[u32]>> {
    let scene = Scene::new(frame, panels);
    let flat = if copy { scene.straight() } else { None };
    let blur = Blur::new(shadow);
    let rgb = [colour.r, colour.g, colour.b].map(|v| v.clamp(0.0, 1.0) * 255.0);
    let solid = dot(1.0, 1.0, rgb);
    // Each area's top left, size and dots.
    let mut outs: Vec<((f32, f32), (usize, usize), Vec<u32>)> = areas
        .iter()
        .map(|a| {
            let (w, h) = (a.width.round().max(0.0) as usize, a.height.round().max(0.0) as usize);
            ((a.x.round(), a.y.round()), (w, h), vec![0u32; w * h])
        })
        .collect();
    // One row of tiles of an area at `(x0, y0)`, `w` x `h`: `band` holds its dots, from
    // row `ty` of the picture.
    let row_of_tiles = |(x0, y0): (f32, f32), (w, h): (usize, usize), ty: usize, band: &mut [u32]| {
        let th = TILE.min(h - ty);
        let mut grid = [0.0f32; (TILE + 1) * (TILE + 1)];
        // One column of this row of tiles along a top or bottom side, left of the panel's
        // middle and right of it (its corners may differ, so its distances may by a bit).
        let mut along: [Option<[u32; TILE]>; 2] = [None, None];
        for tx in (0..w).step_by(TILE) {
            let tw = TILE.min(w - tx);
            // The tile's first and last dot centres on the screen.
            let (left, top) = (x0 + tx as f32 + 0.5, y0 + ty as f32 + 0.5);
            let (right, bottom) = (left + (tw - 1) as f32, top + (th - 1) as f32);
            match scene.tile(left, top, right, bottom, shadow) {
                Tile::Clear => {}
                Tile::Solid => {
                    for row in band.chunks_mut(w) {
                        row[tx..tx + tw].fill(solid);
                    }
                }
                Tile::Edges if let Some(way) = flat.as_ref().and_then(|f| f.way(left, top, right + 1.0, bottom + 1.0)) => match way {
                    Way::Rows(right_half) => {
                        // Each row the same all along: worked out once for the row of tiles
                        // at the first such tile's left column, exactly as below.
                        let column = along[usize::from(right_half)].get_or_insert_with(|| {
                            let mut column = [0u32; TILE];
                            for (j, c) in column.iter_mut().enumerate().take(th) {
                                let y = top + j as f32;
                                let d = scene.distance(left, y);
                                let slope = (scene.distance(left + 1.0, y) - d).hypot(scene.distance(left, y + 1.0) - d);
                                *c = scene.dot(left, y, d, slope, &blur, rgb);
                            }
                            column
                        });
                        for (row, &c) in band.chunks_mut(w).zip(column.iter()) {
                            row[tx..tx + tw].fill(c);
                        }
                    }
                    Way::Columns => {
                        // Each column the same all down: its top row, copied down.
                        for i in 0..tw {
                            let x = left + i as f32;
                            let d = scene.distance(x, top);
                            let slope = (scene.distance(x + 1.0, top) - d).hypot(scene.distance(x, top + 1.0) - d);
                            band[tx + i] = scene.dot(x, top, d, slope, &blur, rgb);
                        }
                        let (first, rest) = band.split_at_mut(w);
                        for row in rest.chunks_mut(w).take(th - 1) {
                            row[tx..tx + tw].copy_from_slice(&first[tx..tx + tw]);
                        }
                    }
                },
                Tile::Edges => {
                    // The shape's distance at each dot and one more right and below, for
                    // its slope: the edge's ramp stays one dot wide however steep the
                    // squeeze or the jelly makes the distance (blob.frag's `fwidth`).
                    for j in 0..=th {
                        for i in 0..=tw {
                            grid[j * (TILE + 1) + i] = scene.distance(left + i as f32, top + j as f32);
                        }
                    }
                    for j in 0..th {
                        for i in 0..tw {
                            let d = grid[j * (TILE + 1) + i];
                            let slope = (grid[j * (TILE + 1) + i + 1] - d).hypot(grid[(j + 1) * (TILE + 1) + i] - d);
                            band[j * w + tx + i] = scene.dot(left + i as f32, top + j as f32, d, slope, &blur, rgb);
                        }
                    }
                }
            }
        }
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(CORES);
    type Band<'a> = ((f32, f32), (usize, usize), usize, &'a mut [u32]);
    let mut shares: Vec<Vec<Band>> = (0..cores).map(|_| Vec::new()).collect();
    let mut i = 0;
    for (at, (w, h), out) in &mut outs {
        if *w == 0 || *h == 0 {
            continue;
        }
        for (j, band) in out.chunks_mut(TILE * *w).enumerate() {
            shares[i % cores].push((*at, (*w, *h), j * TILE, band));
            i += 1;
        }
    }
    let row_of_tiles = &row_of_tiles;
    std::thread::scope(|s| {
        let mut shares = shares.into_iter();
        let mine = shares.next().unwrap_or_default();
        for share in shares.filter(|share| !share.is_empty()) {
            s.spawn(move || share.into_iter().for_each(|(at, size, ty, band)| row_of_tiles(at, size, ty, band)));
        }
        mine.into_iter().for_each(|(at, size, ty, band)| row_of_tiles(at, size, ty, band));
    });
    outs.into_iter().map(|(_, _, out)| Arc::from(out)).collect()
}

/// The part of a body surely solid whatever its corners and jelly, in to whole dots: in
/// from its edges by its corner, a dot for the edge's ramp, and as far as the jelly's
/// stretch and shear could pull an edge in (its matrix's distance from rest times the
/// body's larger half). None when nothing is left. Its users paint only the body's edges
/// as dots (`Picture::keep` over the areas round it) and show this as one flat box niri
/// stretches (`fill_sheet`): the drawers and the bar's menu, side panel and pop-ups.
pub fn middle(panel: &Panel) -> Option<Rectangle> {
    let b = panel.bounds;
    let m = panel.jelly;
    let corner = panel.radius.min(b.width.min(b.height) / 2.0) + 1.0;
    // The jelly stretches the box about its centre (`blob::Rect`), so with no slant (the
    // drawers' jelly is fed one way) its inner box lands at the centre plus each half
    // times its own stretch. The bound for a slant pulls in by the larger half both ways:
    // on a full-size panel that thickened the painted ring to ~170 dots all round while
    // it wobbled, 1-3.5 million dots a picture (measured 2026-11-26).
    let (hx, hy) = if m[1] == 0.0 {
        (m[0] * (b.width / 2.0 - corner), m[2] * (b.height / 2.0 - corner))
    } else {
        let off = (m[0] - 1.0).abs() + m[1].abs() + (m[2] - 1.0).abs();
        let inset = corner + off * b.width.max(b.height) / 2.0;
        (b.width / 2.0 - inset, b.height / 2.0 - inset)
    };
    let c = b.center();
    let (x, y) = ((c.x - hx).ceil(), (c.y - hy).ceil());
    let (r, d) = ((c.x + hx).floor(), (c.y + hy).floor());
    (r - x >= 1.0 && d - y >= 1.0).then_some(Rectangle { x, y, width: r - x, height: d - y })
}

/// A sheet's dot pictures and what they were painted for, so a still sheet is never
/// painted twice (Caelestia Menus step 3, his pick: one keeper for the bar's menu, the
/// music box and the side panel, which each kept a copy of it).
pub struct Picture {
    panels: Vec<Panel>,
    colour: Color,
    shadow: Shadow,
    /// Each area painted, on the screen in whole dots, and its dots.
    parts: Vec<(Rectangle, Arc<[u32]>)>,
}

impl Picture {
    /// `old` while it was painted for the same panels, areas, colour and shadow; else
    /// frame and panels painted afresh over each area (`paint`). The areas must not
    /// overlap (a dot painted twice would lay its shadow on twice: `less`). Leave each
    /// body's `middle` out of them and show it as a flat box: a body painted whole costs
    /// 2-3 ms a picture on the big screen (the bar's menu, 2026-11-29; the drawers' before).
    pub fn keep(old: Option<Self>, frame: &Frame, panels: &[Panel], areas: &[Rectangle], colour: Color, shadow: &Shadow) -> Self {
        match old {
            Some(p) if p.panels == panels && p.colour == colour && p.shadow == *shadow && p.parts.iter().map(|(a, _)| *a).eq(areas.iter().copied()) => p,
            _ => Self { panels: panels.to_vec(), colour, shadow: *shadow, parts: areas.iter().copied().zip(paint_with(frame, panels, areas, colour, shadow, true)).collect() },
        }
    }

    /// Each area and its dots, for `Renderer::draw_pixels`.
    pub fn parts(&self) -> impl Iterator<Item = &(Rectangle, Arc<[u32]>)> {
        self.parts.iter()
    }
}

/// `b` less every box in `taken`: boxes covering what of `b` lies outside them all, so
/// the areas of several panels on one sheet are painted once each (the bar's menu, the
/// pop-ups, the side panel).
pub fn less(b: Rectangle, taken: &[Rectangle]) -> Vec<Rectangle> {
    taken.iter().fold(vec![b], |rest, &a| rest.into_iter().flat_map(|r| less_one(r, a)).collect())
}

/// `b` less `a`: up to four boxes covering what of `b` lies outside `a` (above, below,
/// then left and right between them).
fn less_one(b: Rectangle, a: Rectangle) -> Vec<Rectangle> {
    let Some(i) = b.intersection(&a) else { return vec![b] };
    let (top, bottom) = (i.y, i.y + i.height);
    [
        Rectangle { height: top - b.y, ..b },
        Rectangle { y: bottom, height: b.y + b.height - bottom, ..b },
        Rectangle { x: b.x, y: top, width: i.x - b.x, height: i.height },
        Rectangle { x: i.x + i.width, y: top, width: b.x + b.width - i.x - i.width, height: i.height },
    ]
    .into_iter()
    .filter(|r| r.width > 0.0 && r.height > 0.0)
    .collect()
}

/// The jelly: a panel stretches along the way it moves and thins across it, springing
/// back to its shape once it stops (Caelestia's `BlobRect::updatePhysics`,
/// `checkAtRest` and `updatePolish`'s snap, their numbers). Fed the panel's centre once
/// a picture; its matrix goes into `Panel::jelly` and, about the panel's centre, onto
/// what it holds (the sheet niri stretches, `drawer::placed`).
#[derive(Debug, Clone, Copy)]
pub struct Jelly {
    /// m00, m01 (= m10), m11.
    m: [f32; 3],
    speed: [f32; 3],
    last: Option<(Point, Instant)>,
    active: bool,
}

impl Default for Jelly {
    fn default() -> Self {
        Self { m: REST, speed: [0.0; 3], last: None, active: false }
    }
}

impl Jelly {
    /// Caelestia's spring (`BlobRect` `m_stiffness`, `m_damping`) and its most stretch.
    const STIFFNESS: f32 = 200.0;
    const DAMPING: f32 = 16.0;
    const MOST: f32 = 0.35;

    /// One picture: the panel's centre now. `amount` is Caelestia's `deformAmount`
    /// (the bar's menu 0.15 open, 0.1 closing): its stretch per pixel a second is
    /// `amount / 10000` (`PanelBg`, at Caelestia's default `appearance.deformScale` 1).
    pub fn step(&mut self, centre: Point, now: Instant, amount: f32) {
        self.physics(centre, now, amount / 10_000.0);
        // updatePolish: a stretch too small to see snaps to rest.
        let off = (self.m[0] - 1.0).abs() + self.m[1].abs() + (self.m[2] - 1.0).abs();
        if self.active && off < 0.004 && self.speed.iter().map(|v| v.abs()).sum::<f32>() < 0.05 {
            self.rest();
        }
    }

    fn physics(&mut self, centre: Point, now: Instant, scale: f32) {
        let Some((prev, then)) = self.last.replace((centre, now)) else { return };
        let dt = now.saturating_duration_since(then).as_secs_f32();
        if !(0.001..=0.1).contains(&dt) {
            if self.active {
                self.settle(0.0);
            }
            return;
        }
        let (vx, vy) = ((centre.x - prev.x) / dt, (centre.y - prev.y) / dt);
        let speed = vx.hypot(vy);
        if !self.active {
            if speed < 5.0 {
                return;
            }
            self.active = true;
        }
        // R(angle) * diag(stretch, 1 / stretch) * R(angle)^T.
        let mut target = REST;
        if speed > 5.0 {
            let stretch = 1.0 + (speed * scale).min(Self::MOST);
            let thin = 1.0 / stretch;
            let (c, s) = (vx / speed, vy / speed);
            target = [stretch * c * c + thin * s * s, (stretch - thin) * c * s, stretch * s * s + thin * c * c];
        }
        // A spring per entry, its damping implicit so a slow picture can't make it grow.
        let damp = 1.0 / (1.0 + Self::DAMPING * dt);
        for i in 0..3 {
            self.speed[i] = (self.speed[i] - Self::STIFFNESS * (self.m[i] - target[i]) * dt) * damp;
            self.m[i] += self.speed[i] * dt;
        }
        self.settle(speed);
    }

    /// checkAtRest.
    fn settle(&mut self, speed: f32) {
        let near = |v: f32| v.abs() < 0.002;
        if near(self.m[0] - 1.0) && near(self.m[1]) && near(self.m[2] - 1.0) && self.speed.iter().all(|&v| near(v)) && speed < 5.0 {
            self.rest();
        }
    }

    fn rest(&mut self) {
        (self.m, self.speed, self.active) = (REST, [0.0; 3], false);
    }

    pub fn matrix(&self) -> [f32; 3] {
        self.m
    }

    /// Still wobbling: keep feeding it pictures.
    pub fn moving(&self) -> bool {
        self.active
    }
}

/// A panel as blob.frag is handed it (`BlobShape::writeRectData`, `applyCornerFill`).
#[derive(Debug, Clone, Copy)]
struct Rect {
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    /// Top right, bottom right, bottom left, top left.
    radii: [f32; 4],
    /// The jelly's inverse, column by column (blob.frag's `invDeform`).
    inv: [f32; 4],
    /// The jelly's smaller stretch, keeping the stretched distance honest.
    min_eig: f32,
    /// Half its size as the jelly stretches it.
    shx: f32,
    shy: f32,
    /// How close it is to hiding in the frame on each axis, 0 far (blob.frag's `xProx`,
    /// `yProx`): there its fillet narrows on that axis.
    prox: (f32, f32),
}

impl Rect {
    fn new(p: &Panel) -> Self {
        let [m00, m01, m11] = p.jelly;
        let m10 = m01;
        let (cx, cy, hw, hh) = centre_half(p.bounds);
        let base = p.radius.min(hw.min(hh));
        let det = m00 * m11 - m01 * m10;
        let inv_det = if det.abs() > 1e-6 { 1.0 / det } else { 1.0 };
        let (half_tr, half_diff) = (0.5 * (m00 + m11), 0.5 * (m00 - m11));
        Self {
            cx,
            cy,
            hw,
            hh,
            radii: [base; 4],
            inv: [m11 * inv_det, -m10 * inv_det, -m01 * inv_det, m00 * inv_det],
            min_eig: half_tr - half_diff.hypot(m01),
            shx: m00.abs() * hw + m01.abs() * hh,
            shy: m10.abs() * hw + m11.abs() * hh,
            prox: (0.0, 0.0),
        }
    }

    /// The jellied box's distance from a point `(vx, vy)` from its centre, before the
    /// frame squeezes it.
    fn distance(&self, vx: f32, vy: f32) -> f32 {
        let [a, b, c, d] = self.inv;
        sd_rounded_box4(a * vx + c * vy, b * vx + d * vy, self.hw, self.hh, self.radii) * self.min_eig.max(0.01)
    }
}

/// Frame and panels, ready to measure from.
struct Scene {
    frame: Frame,
    rects: Vec<Rect>,
}

enum Tile {
    Clear,
    Solid,
    Edges,
}

/// Which way a stretch of edge tiles runs straight (`Flat::way`).
enum Way {
    /// Along a top or bottom side: each row one dot all along; in the right half of
    /// the panel (true) or the left.
    Rows(bool),
    /// Down a left or right side: each column one dot all down.
    Columns,
}

/// Where one panel with no sideways slant (its jelly only stretching and squeezing) and
/// the frame run straight: there each distance `Scene::distance` and `Scene::dot`
/// read is a sum of the same numbers whatever the dot's place along the side, so the
/// dots are too, bit for bit.
struct Flat {
    rect: Rect,
    /// The jelly's inverse along x and y (no slant: the other two are 0).
    a: f32,
    d: f32,
    /// The panel's largest corner.
    round: f32,
    /// The room's centre, half size and corner.
    room: (f32, f32, f32, f32, f32),
}

impl Flat {
    /// Which way the box of dot centres `left..=right`, `top..=bottom` (its slope's dots
    /// included) runs straight, if it does: each test below holds on a convex set once
    /// the box keeps to one side of the panel's middle and the room's, so its four
    /// corners holding means all of it does.
    fn way(&self, left: f32, top: f32, right: f32, bottom: f32) -> Option<Way> {
        let r = &self.rect;
        let (fx, fy, fw, fh, fr) = self.room;
        // One side of each middle (the jelly's inverse is above 0, so its sign follows
        // the dot's: two corners tell).
        let right_half = self.a * (left - r.cx) > 0.0;
        if right_half != (self.a * (right - r.cx) > 0.0) || (self.d * (top - r.cy) > 0.0) != (self.d * (bottom - r.cy) > 0.0) || (left > fx) != (right > fx) || (top > fy) != (bottom > fy) {
            return None;
        }
        let squeezed = r.prox != (0.0, 0.0);
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        // Along a top or bottom: nearer that side than the panel's left or right, past its
        // corners' round (`sd_rounded_box4` is then |Y| - hh), the frame's too
        // (`-sd_rounded_box`); down a side the same, turned.
        let (mut rows, mut columns) = (true, true);
        for (x, y) in corners {
            let (vx, vy) = (x - r.cx, y - r.cy);
            let (big_x, big_y) = ((self.a * vx).abs(), (self.d * vy).abs());
            let (rx, ry) = ((x - fx).abs(), (y - fy).abs());
            let (sx, sy) = (vx.abs() - r.shx, vy.abs() - r.shy);
            rows &= big_x <= r.hw - self.round && big_x - r.hw <= big_y - r.hh && (!squeezed || sy - sx >= 4.0) && rx <= fw - fr && rx - fw <= ry - fh;
            columns &= big_y <= r.hh - self.round && big_y - r.hh <= big_x - r.hw && (!squeezed || sx - sy >= 4.0) && ry <= fh - fr && ry - fh <= rx - fw;
            if !rows && !columns {
                return None;
            }
        }
        if rows { Some(Way::Rows(right_half)) } else { Some(Way::Columns) }
    }
}

impl Scene {
    fn new(frame: &Frame, panels: &[Panel]) -> Self {
        let k = style::MELT;
        let (ix, iy, iw, ih) = centre_half(frame.room);
        let mut rects: Vec<Rect> = panels.iter().take(MOST).map(Rect::new).collect();
        let boxes: Vec<_> = rects.iter().map(|r| (r.cx, r.cy, r.hw, r.hh)).collect();
        for (i, r) in rects.iter_mut().enumerate() {
            // applyCornerFill: a corner near a neighbour's edge or the frame's squares off
            // (to 2), so the fillet there runs on straight.
            let corners = [(r.cx + r.hw, r.cy - r.hh), (r.cx + r.hw, r.cy + r.hh), (r.cx - r.hw, r.cy + r.hh), (r.cx - r.hw, r.cy - r.hh)];
            for (radius, (x, y)) in r.radii.iter_mut().zip(corners) {
                let mut fill: f32 = 1.0;
                for (j, &(jx, jy, jw, jh)) in boxes.iter().enumerate() {
                    if j != i {
                        let sd = sd_box(x - jx, y - jy, jw, jh);
                        fill = fill.min(smoothstep(0.0, k, sd).max(smoothstep(0.0, -k, sd)));
                    }
                }
                fill = fill.min(smoothstep(0.0, k, -sd_box(x - ix, y - iy, iw, ih)));
                *radius = (*radius * fill).max(2.0);
            }
            // How close each side is to the frame's inner edge (blob.frag's distX0..distY1).
            let near = |a: f32, b: f32| 1.0 - smoothstep(0.0, k, a).min(smoothstep(0.0, k, b));
            r.prox = (
                near((r.cx + r.shx) - (ix - iw), (ix + iw) - (r.cx - r.shx)),
                near((r.cy + r.shy) - (iy - ih), (iy + ih) - (r.cy - r.shy)),
            );
        }
        Self { frame: *frame, rects }
    }

    /// blob.frag's merged distance at a point: below 0 inside frame or panels.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let k = style::MELT;
        // blob.frag skips a panel 1.5 fillets past its box, a cut its own pieces never
        // reach; a sheet would show it as a line, so here the tiles skip instead (`tile`).
        let mut d = [1e10f32; MOST];
        let mut merged = 1e10f32;
        for (r, di) in self.rects.iter().zip(&mut d) {
            let (vx, vy) = (x - r.cx, y - r.cy);
            let mut v = r.distance(vx, vy);
            if r.prox != (0.0, 0.0) {
                // The squeeze on the axis facing the frame: gradient-led in the corner,
                // face-led along the sides.
                let (qx, qy) = (vx.abs() - r.shx, vy.abs() - r.shy);
                let (px, py) = (qx.max(0.0), qy.max(0.0));
                let len = px.hypot(py);
                let face_y = smoothstep(-4.0, 4.0, qy - qx);
                let t = smoothstep(0.0, 2.0, len);
                let (xw, yw) = (mix(1.0 - face_y, px / len.max(0.001), t), mix(face_y, py / len.max(0.001), t));
                v *= 1.0 + (r.prox.0 * xw + r.prox.1 * yw) * 3.0;
            }
            *di = v;
            merged = merged.min(v);
        }
        let n = self.rects.len();
        for i in 0..n {
            for j in i + 1..n {
                if d[i].max(d[j]) < k {
                    // Kept inside the box round the two (ours): two sides in one line (a
                    // menu as wide as the side panel under it) stay one straight side,
                    // where the fillet alone bulges ~6 out (Caelestia's pieces never line
                    // up); a corner between them still fills.
                    let (a, b) = (&self.rects[i], &self.rects[j]);
                    let (l, r) = ((a.cx - a.shx).min(b.cx - b.shx), (a.cx + a.shx).max(b.cx + b.shx));
                    let (t, u) = ((a.cy - a.shy).min(b.cy - b.shy), (a.cy + a.shy).max(b.cy + b.shy));
                    let around = sd_box(x - (l + r) / 2.0, y - (t + u) / 2.0, (r - l) / 2.0, (u - t) / 2.0);
                    merged = merged.min(smin(d[i], d[j], k).max(around));
                }
            }
        }
        smin(merged, self.frame.distance(x, y), k)
    }

    /// Where the sides run straight (`Flat`): one panel, no slant. Two or more meet in
    /// fillets of their own; every dot is worked out there.
    fn straight(&self) -> Option<Flat> {
        let [rect] = self.rects.as_slice() else { return None };
        let [a, b, c, d] = rect.inv;
        if b != 0.0 || c != 0.0 || a <= 0.0 || d <= 0.0 {
            return None;
        }
        let (fx, fy, fw, fh) = centre_half(self.frame.room);
        Some(Flat { rect: *rect, a, d, round: rect.radii.iter().copied().fold(0.0, f32::max), room: (fx, fy, fw, fh, self.frame.radius) })
    }

    /// What a tile of dot centres `left..=right`, `top..=bottom` needs.
    fn tile(&self, left: f32, top: f32, right: f32, bottom: f32, shadow: &Shadow) -> Tile {
        // Both distances move no faster than the point (the jelly's `minEig` keeps a
        // panel's so; the squeeze only pushes it further from 0), so the centre's tells
        // the tile.
        let (mx, my) = ((left + right) / 2.0, (top + bottom) / 2.0);
        let spread = ((right - left) / 2.0).hypot((bottom - top) / 2.0);
        // On the stack: a list made per tile cost ~70k allocations a picture at full size.
        let mut rects = [0.0f32; MOST];
        for (d, r) in rects.iter_mut().zip(&self.rects) {
            *d = r.distance(mx - r.cx, my - r.cy);
        }
        let rects = &rects[..self.rects.len()];
        // A fillet or more from every panel the shape is the frame's or a panel's own
        // (`smin` is the plain min there), and past the shadow's fade the panels cast
        // nothing: nothing to add.
        if rects.iter().all(|&d| d - spread >= style::MELT.max(shadow.fade)) || self.frame.distance(mx, my) + spread <= -0.5 {
            return Tile::Clear;
        }
        if rects.iter().any(|&d| d + spread <= -8.0) {
            return Tile::Solid;
        }
        Tile::Edges
    }

    /// One dot at `(x, y)`, the shape `d` from its edge, sloping `slope` a dot: the
    /// union's look less the frame's, so the sheet over the frame shows the union.
    fn dot(&self, x: f32, y: f32, d: f32, slope: f32, blur: &Blur, rgb: [f32; 3]) -> u32 {
        let df = self.frame.distance(x, y);
        if (d - df).abs() < 1e-3 {
            return 0; // the frame alone: mp-wallpaper drew it
        }
        let delta = d / slope.max(0.25);
        if delta >= blur.shadow.fade && df >= blur.shadow.fade {
            return 0; // out in the room past both shadows
        }
        let ((au, ku), (af, kf)) = (blur.layer(delta), blur.layer(df));
        let a = if af >= 1.0 { 0.0 } else { (1.0 - (1.0 - au) / (1.0 - af)).clamp(0.0, 1.0) };
        dot(a, (ku - (1.0 - a) * kf).clamp(0.0, a), rgb)
    }
}

/// A dot's share of its shape a distance `d` from the edge: one dot's ramp, as
/// mp-wallpaper edges the frame.
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Premultiplied `0xAARRGGBB`: alpha `a`, the colour at `share`.
fn dot(a: f32, share: f32, rgb: [f32; 3]) -> u32 {
    let [r, g, b] = rgb.map(|v| (v * share).round() as u32);
    ((a * 255.0).round() as u32) << 24 | r << 16 | g << 8 | b
}

fn centre_half(r: Rectangle) -> (f32, f32, f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0, r.width / 2.0, r.height / 2.0)
}

// blob.frag's distance helpers, each point given from the box's centre.

fn sd_rounded_box(x: f32, y: f32, hw: f32, hh: f32, radius: f32) -> f32 {
    let (dx, dy) = (x.abs() - hw + radius, y.abs() - hh + radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// Radii top right, bottom right, bottom left, top left (down the screen is +y). Also
/// `elevation`'s hit test.
pub(crate) fn sd_rounded_box4(x: f32, y: f32, hw: f32, hh: f32, radii: [f32; 4]) -> f32 {
    let (top, bottom) = if x > 0.0 { (radii[0], radii[1]) } else { (radii[3], radii[2]) };
    let r = if y > 0.0 { bottom } else { top };
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}

fn sd_box(x: f32, y: f32, hw: f32, hh: f32) -> f32 {
    let (dx, dy) = (x.abs() - hw, y.abs() - hh);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

/// The circular smooth min: the fillet is a true circle `k` round, touching both
/// shapes; it differs from the plain min only where both are nearer than `k`.
pub(crate) fn smin(a: f32, b: f32, k: f32) -> f32 {
    k.max(a.min(b)) - (k - a).max(0.0).hypot((k - b).max(0.0))
}

/// `blobshape.cpp`'s `cpuSmoothstep`, either way round.
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 1 - erf, to 1.5e-7 (Abramowitz and Stegun 7.1.26); std has none yet.
fn erfc(x: f32) -> f32 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)))) * (-z * z).exp();
    if x >= 0.0 { y } else { 2.0 - y }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The smaller screen (1920 x 1080): niri's struts 8, the bar 38, corner 18 + 7.
    const FRAME: Frame = Frame { room: Rectangle { x: 8.0, y: 38.0, width: 1904.0, height: 1034.0 }, radius: 25.0, screen: Size::new(1920.0, 1080.0) };

    /// A bar menu `w` wide showing `shown` below the bar, a fifth more of it up inside the
    /// bar (Caelestia's pop-out `extraWidth` 0.2), corners 28.
    fn menu(x: f32, w: f32, shown: f32, jelly: [f32; 3]) -> Panel {
        Panel { bounds: Rectangle { x, y: 38.0 - 0.2 * shown, width: w, height: 1.2 * shown }, radius: 28.0, jelly }
    }

    /// The big screen (3440 x 1440): struts 8, the bar 48, corner 25.
    const BIG: Frame = Frame { room: Rectangle { x: 8.0, y: 48.0, width: 3424.0, height: 1384.0 }, radius: 25.0, screen: Size::new(3440.0, 1440.0) };

    /// Copying the straight sides gives every dot exactly as working each out does: the
    /// left panel small and full size, sliding, wobbling and growing, the music box, the
    /// side panel, a bar menu, a slanted jelly (never copied) and two panels at once.
    #[test]
    fn straight_sides_copy_dot_for_dot() {
        let shadow = Shadow::new(0.7, 15.0);
        let colour = Color::from_rgb(0.08, 0.09, 0.11);
        let left = |x: f32, w: f32, y: f32, h: f32, jelly: [f32; 3]| Panel { bounds: Rectangle { x, y, width: w, height: h / jelly[2] + 2.0 }, radius: 28.0, jelly };
        let scenes: [(&str, Frame, Vec<Panel>); 12] = [
            ("left small", BIG, vec![left(0.0, 462.0, 40.0, 1400.0, REST)]),
            ("left small sliding", BIG, vec![left(-200.0, 462.0, 40.0, 1400.0, [1.02, 0.0, 0.98])]),
            ("left full", BIG, vec![left(0.0, 3384.0, 96.0, 1288.0, REST)]),
            ("left full sliding", BIG, vec![left(-1500.0, 3384.0, 96.0, 1288.0, [1.04, 0.0, 1.0 / 1.04])]),
            ("left full wobbling", BIG, vec![left(-3.0, 3384.0, 96.0, 1288.0, [0.985, 0.0, 1.012])]),
            ("left growing", BIG, vec![left(0.0, 1811.5, 71.25, 1340.3, REST)]),
            ("left on the small screen", FRAME, vec![left(0.0, 1856.0, 86.0, 938.0, REST)]),
            ("music box", BIG, vec![menu(1000.0, 1472.0, 340.0, [0.99, 0.0, 1.03])]),
            ("side panel", FRAME, vec![Panel { bounds: Rectangle { x: 1490.0, y: 40.0, width: 430.0, height: 1040.0 }, radius: 28.0, jelly: [1.01, 0.0, 0.99] }]),
            ("bar menu", FRAME, vec![menu(700.0, 370.0, 200.0, REST)]),
            ("slanted", FRAME, vec![menu(700.0, 370.0, 200.0, [1.02, 0.01, 0.98])]),
            ("two", FRAME, vec![menu(1482.0, 430.0, 300.0, REST), Panel { bounds: Rectangle { x: 1482.0, y: 343.0, width: 430.0, height: 729.0 }, radius: 28.0, jelly: REST }]),
        ];
        for (name, frame, panels) in scenes {
            let screen = Rectangle::with_size(frame.screen);
            let area = panels.iter().map(|p| p.reach(&shadow)).reduce(|a, b| a.union(&b)).and_then(|r| whole(r).intersection(&screen)).unwrap();
            // The whole sheet, then only round the edges (the drawer's middle, 40 in).
            let b = panels[0].bounds;
            let middle = Rectangle { x: b.x + 40.0, y: b.y + 40.0, width: b.width - 80.0, height: b.height - 80.0 };
            for (what, areas) in [("whole", vec![area]), ("edges", less(area, &[middle]))] {
                let (mut slow, mut fast, mut off) = (Duration::ZERO, Duration::ZERO, 0);
                let t = Instant::now();
                let each = paint_with(&frame, &panels, &areas, colour, &shadow, false);
                slow += t.elapsed();
                let t = Instant::now();
                let copied = paint_with(&frame, &panels, &areas, colour, &shadow, true);
                fast += t.elapsed();
                for (each, copied) in each.iter().zip(&copied) {
                    off += each.iter().zip(copied.iter()).filter(|(a, b)| a != b).count();
                }
                println!("{name} ({what}): every dot {slow:.2?}, copied {fast:.2?}, {off} dots differ");
                assert_eq!(off, 0, "{name}");
            }
        }
    }

    fn whole(r: Rectangle) -> Rectangle {
        let (x, y) = (r.x.floor(), r.y.floor());
        Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
    }

    #[test]
    fn a_still_picture_is_kept() {
        let shadow = Shadow::new(0.7, 15.0);
        let panels = [menu(100.0, 200.0, 150.0, REST)];
        let area = [Rectangle { x: 60.0, y: 38.0, width: 280.0, height: 200.0 }];
        let first = Picture::keep(None, &FRAME, &panels, &area, Color::BLACK, &shadow);
        let dots = first.parts().next().unwrap().1.clone();
        let same = Picture::keep(Some(first), &FRAME, &panels, &area, Color::BLACK, &shadow);
        assert!(Arc::ptr_eq(&dots, &same.parts().next().unwrap().1));
        let moved = [menu(101.0, 200.0, 150.0, REST)];
        let again = Picture::keep(Some(same), &FRAME, &moved, &area, Color::BLACK, &shadow);
        assert!(!Arc::ptr_eq(&dots, &again.parts().next().unwrap().1));
    }

    #[test]
    fn less_covers_the_rest_once() {
        let b = Rectangle { x: 0.0, y: 0.0, width: 100.0, height: 80.0 };
        for a in [
            Rectangle { x: 30.0, y: 20.0, width: 40.0, height: 30.0 },
            Rectangle { x: -10.0, y: -10.0, width: 50.0, height: 200.0 },
            Rectangle { x: 200.0, y: 0.0, width: 10.0, height: 10.0 },
            b,
        ] {
            let rest = less(b, &[a]);
            for y in 0..80 {
                for x in 0..100 {
                    let p = Point::new(x as f32 + 0.5, y as f32 + 0.5);
                    let n = rest.iter().filter(|r| r.contains(p)).count();
                    assert_eq!(n, usize::from(!a.contains(p)), "{p:?} in {a:?}");
                }
            }
        }
        // Less two that overlap each other: every dot outside both, once.
        let (a1, a2) = (Rectangle { x: 10.0, y: 10.0, width: 50.0, height: 30.0 }, Rectangle { x: 40.0, y: 25.0, width: 40.0, height: 40.0 });
        let rest = less(b, &[a1, a2]);
        for y in 0..80 {
            for x in 0..100 {
                let p = Point::new(x as f32 + 0.5, y as f32 + 0.5);
                let n = rest.iter().filter(|r| r.contains(p)).count();
                assert_eq!(n, usize::from(!a1.contains(p) && !a2.contains(p)), "{p:?}");
            }
        }
    }

    #[test]
    fn smin_is_a_round_fillet() {
        // At a == b it sinks (sqrt 2 - 1) k below both (blob.frag's own note).
        assert!((smin(0.0, 0.0, 20.0) + 20.0 * (SQRT_2 - 1.0)).abs() < 1e-4);
        // k or more from either: the plain min.
        assert_eq!(smin(25.0, 3.0, 20.0), 3.0);
    }

    #[test]
    fn a_menu_melts_into_the_bar() {
        let s = Scene::new(&FRAME, &[menu(100.0, 300.0, 300.0, REST)]);
        // Corner fill: the two corners up in the bar square off to 2, the two below stay 28.
        assert_eq!(s.rects[0].radii, [2.0, 28.0, 28.0, 2.0]);
        assert_eq!(s.rects[0].prox, (0.0, 0.0));
        // Beside it under the bar: 10 from the menu, 7 from the bar, so on a circle 20
        // round touching both (its centre at 420, 58): 20 - hypot(10, 13) out.
        assert!((s.distance(410.0, 45.0) - (20.0 - 10f32.hypot(13.0))).abs() < 1e-3);
        // Far from it: the frame alone, 7 into the room.
        assert!((s.distance(800.0, 45.0) - 7.0).abs() < 1e-4);
    }

    #[test]
    fn panels_in_one_line_keep_a_straight_side() {
        // A menu 430 wide over the side panel's column, 5 above it, both flush with the
        // room's right: their left sides stay one line across the gap, filled, no bulge.
        let column = Panel { bounds: Rectangle { x: 1482.0, y: 343.0, width: 430.0, height: 729.0 }, radius: 28.0, jelly: REST };
        let s = Scene::new(&FRAME, &[menu(1482.0, 430.0, 300.0, REST), column]);
        assert!(s.distance(1480.0, 340.5) > 1.5, "bulges out");
        assert!(s.distance(1484.0, 340.5) < -1.5, "gap not filled");
        // A narrower menu over it: the corner between them still fills round.
        let s = Scene::new(&FRAME, &[menu(1700.0, 200.0, 300.0, REST), column]);
        assert!(s.distance(1698.0, 341.0) < 0.0);
    }

    #[test]
    fn a_nearly_hidden_menu_narrows_its_fillet() {
        // 5 showing: blob.frag's yProx = 1 - smoothstep(0, 20, 5) = 0.84375, so under the
        // menu's middle its distance grows 1 + 3 x 0.84375 times and the frame's 15
        // stays: no bulge (unsqueezed, smin(10, 15, 20) would bulge it to 8.82).
        let s = Scene::new(&FRAME, &[menu(100.0, 300.0, 5.0, REST)]);
        assert!((s.rects[0].prox.1 - 0.84375).abs() < 1e-5);
        assert!((s.distance(250.0, 53.5) - 15.5).abs() < 1e-3);
        assert!((smin(10.0, 15.0, 20.0) - (20.0 - 10f32.hypot(5.0))).abs() < 1e-4);
    }

    #[test]
    fn jelly_steps_as_caelestia() {
        let (t0, frame) = (Instant::now(), Duration::from_secs_f64(1.0 / 60.0));
        let mut j = Jelly::default();
        j.step(Point::new(0.0, 0.0), t0, 0.15);
        assert!(!j.moving());
        // 1000 px a second along x at 0.15: target stretch 1 + 1000 x 0.15 / 10000 =
        // 1.015, thinning 1 / 1.015; worked by hand from updatePhysics for one 1/60 s step:
        // speed (0 - 200 (1 - 1.015) / 60) / (1 + 16 / 60) = 0.0394737, m00 = 1.0006579;
        // m11 = 1 - 0.0388903 / 60 = 0.9993518.
        j.step(Point::new(1000.0 / 60.0, 0.0), t0 + frame, 0.15);
        let [m00, m01, m11] = j.matrix();
        assert!(j.moving());
        assert!((m00 - 1.000_657_9).abs() < 2e-6 && m01 == 0.0 && (m11 - 0.999_351_8).abs() < 2e-6, "{m00} {m01} {m11}");
        // Held at that speed it settles on the stretch; stopped, it snaps back to rest.
        let mut t = t0 + frame;
        for i in 2..120 {
            t += frame;
            j.step(Point::new(1000.0 * i as f32 / 60.0, 0.0), t, 0.15);
        }
        assert!((j.matrix()[0] - 1.015).abs() < 1e-4 && (j.matrix()[2] - 1.0 / 1.015).abs() < 1e-4);
        for _ in 0..120 {
            t += frame;
            j.step(Point::new(1000.0 * 119.0 / 60.0, 0.0), t, 0.15);
        }
        assert_eq!((j.matrix(), j.moving()), (REST, false));
    }

    #[test]
    fn shadow_is_qts_and_the_frames() {
        let s = Shadow::new(0.7, 15.0);
        assert_eq!((s.copies, s.fade), (3, 17.5));
        for (w, want) in s.weight.iter().zip([0.1825, 0.3492, 0.3175, 0.1508, 0.0, 0.0]) {
            assert!((w - want).abs() < 1e-4, "{:?}", s.weight);
        }
        // Along a straight edge, dot by dot into the room: the darkening x 255 measured on
        // the screen under mp-wallpaper's frame (an on / off photo pair, 2026-11-21).
        let photo = [63, 45, 32, 22, 16, 12, 9, 6, 5, 4, 3, 2, 2, 1, 1, 1, 1];
        for (i, want) in photo.into_iter().enumerate() {
            let a = s.layer(0.0, s.blur(i as f32 + 0.5)).0 * 255.0;
            assert!((a.round() - want as f32).abs() <= 1.0, "dot {i}: {a} against {want}");
        }
        let none = Shadow::new(0.0, 15.0);
        assert_eq!(none.layer(0.0, none.blur(0.5)), (0.0, 0.0));
        // The table a picture looks the copies up in stays on them.
        let table = Blur::new(&s);
        for i in 0..185 {
            let d = i as f32 / 10.0 - 1.0;
            assert!((table.at(d) - s.blur(d)).abs() * 255.0 < 0.05, "{d}");
        }
    }

    #[test]
    fn paint_leaves_the_frame_alone() {
        let panel = menu(100.0, 300.0, 300.0, REST);
        let shadow = Shadow::new(0.7, 15.0);
        let area = panel.reach(&shadow);
        let px = paint(&FRAME, &[panel], area, Color::WHITE, &shadow);
        let w = area.width.round() as usize;
        let at = |x: f32, y: f32| px[(y - area.y.round()) as usize * w + (x - area.x.round()) as usize];
        assert_eq!(at(250.0, 20.0), 0, "up in the bar: the bar's own");
        assert_eq!(at(250.0, 200.0), 0xffff_ffff, "inside the menu: solid");
        assert_eq!(at(area.x + 1.0, 45.0), 0, "past its reach under the bar: the frame's own");
        assert_eq!(at(250.0, area.y + area.height - 1.0), 0, "past the shadow's reach");
        assert!(at(250.0, 339.0) >> 24 > 40, "just under the menu: its shadow");
    }

    /// Caelestia's way, as mp-wallpaper does it for the frame: the cover blurred by each
    /// copy's Gaussian exactly. (alpha, colour share) per dot of a `w` x `h` area.
    fn blurred(cover: &dyn Fn(f32, f32) -> f32, (x0, y0): (f32, f32), w: usize, h: usize, s: &Shadow) -> Vec<(f32, f32)> {
        let pad = 4 << s.copies;
        let (pw, ph) = (w + 2 * pad, h + 2 * pad);
        let c: Vec<f32> = (0..pw * ph).map(|i| cover(x0 + (i % pw) as f32 - pad as f32 + 0.5, y0 + (i / pw) as f32 - pad as f32 + 0.5)).collect();
        let inner = |i: usize| (i / w + pad) * pw + i % w + pad;
        let mut sum: Vec<f32> = (0..w * h).map(|i| s.weight[0] * c[inner(i)]).collect();
        for (k, weight) in s.weight.iter().enumerate().take(s.copies + 1).skip(1) {
            let sigma = (1 << k) as f32;
            let r = (4.0 * sigma).ceil() as usize;
            let kernel: Vec<f32> = (0..=2 * r).map(|i| (-(i as f32 - r as f32).powi(2) / (2.0 * sigma * sigma)).exp()).collect();
            let total: f32 = kernel.iter().sum();
            let mut across = vec![0.0f32; w * ph];
            for y in 0..ph {
                for x in 0..w {
                    across[y * w + x] = kernel.iter().enumerate().map(|(i, q)| q * c[y * pw + x + pad - r + i]).sum::<f32>() / total;
                }
            }
            for y in 0..h {
                for x in 0..w {
                    sum[y * w + x] += weight * kernel.iter().enumerate().map(|(i, q)| q * across[(y + pad - r + i) * w + x]).sum::<f32>() / total;
                }
            }
        }
        (0..w * h).map(|i| s.lay(c[inner(i)], sum[i])).collect()
    }

    /// The sheet laid over mp-wallpaper's frame (blurred exactly, as it draws it) against
    /// Caelestia's one piece (frame and panels blurred exactly together): the worst dot's
    /// alpha and colour, x 255, and the scene's paint time. Saves the screen as it would
    /// look into `MP_TEST_PICTURES` when set.
    fn against_caelestia(name: &str, panels: &[Panel], area: Rectangle) -> (f32, f32, f32) {
        let shadow = Shadow::new(0.7, 15.0);
        let start = std::time::Instant::now();
        let runs = 10;
        let mut px = paint(&FRAME, panels, area, Color::WHITE, &shadow);
        for _ in 1..runs {
            px = paint(&FRAME, panels, area, Color::WHITE, &shadow);
        }
        let ms = start.elapsed().as_secs_f32() * 1000.0 / runs as f32;
        let scene = Scene::new(&FRAME, panels);
        let union = |x: f32, y: f32| {
            let d = scene.distance(x, y);
            cover(d / (scene.distance(x + 1.0, y) - d).hypot(scene.distance(x, y + 1.0) - d).max(0.25))
        };
        let (x0, y0, w, h) = (area.x.round(), area.y.round(), area.width.round() as usize, area.height.round() as usize);
        let one = blurred(&union, (x0, y0), w, h, &shadow);
        let frame = blurred(&|x, y| cover(FRAME.distance(x, y)), (x0, y0), w, h, &shadow);
        let (mut worst_a, mut worst_k) = (0.0f32, 0.0f32);
        let mut shot = Vec::with_capacity(w * h * 4);
        for i in 0..w * h {
            let (sa, sk) = ((px[i] >> 24) as f32 / 255.0, (px[i] & 0xff) as f32 / 255.0);
            let ((fa, fk), (ua, uk)) = (frame[i], one[i]);
            let (a, k) = (1.0 - (1.0 - sa) * (1.0 - fa), sk + (1.0 - sa) * fk);
            worst_a = worst_a.max((a - ua).abs() * 255.0);
            worst_k = worst_k.max((k - uk).abs() * 255.0);
            // On screen: a pale wallpaper under a dark frame colour.
            let (wall, ink) = ([0.80, 0.78, 0.74], [0.11, 0.11, 0.12]);
            shot.extend(wall.iter().zip(ink).map(|(b, f)| ((f * k + (1.0 - a) * b) * 255.0).round() as u8));
            shot.push(255);
        }
        if let Some(dir) = std::env::var_os("MP_TEST_PICTURES") {
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}-{w}x{h}.rgba")), shot).unwrap();
        }
        println!("{name}: worst alpha {worst_a:.2}/255, colour {worst_k:.2}/255, paint {ms:.2} ms ({w} x {h})");
        (worst_a, worst_k, ms)
    }

    #[test]
    fn sheet_over_the_frame_adds_up_to_caelestias() {
        let screen = |r: Rectangle| r.intersection(&Rectangle::new(Point::ORIGIN, Size::new(1920.0, 1080.0))).unwrap();
        // Stretched about 3% at 45 degrees, past Caelestia's fastest bar menu (~2%).
        let s = 1.03f32;
        let slant = [(s + 1.0 / s) / 2.0, (s - 1.0 / s) / 2.0, (s + 1.0 / s) / 2.0];
        // The worst dot, measured 2026-11-21: 7/255 lighter in the fillet where menu and
        // bar meet (two shapes blur darker than the nearer one alone), 15/255 darker while
        // only a sliver shows (a thin piece blurs lighter than an edge); colour within 3.
        let scenes = [
            ("open", menu(100.0, 300.0, 300.0, REST), 7.5),
            ("half", menu(100.0, 300.0, 60.0, REST), 7.5),
            ("hidden", menu(100.0, 300.0, 6.0, REST), 16.0),
            ("jelly", menu(100.0, 300.0, 300.0, slant), 7.5),
            ("corner", menu(1912.0 - 300.0, 300.0, 300.0, REST), 7.5),
        ];
        for (name, panel, most) in scenes {
            let (a, k, _) = against_caelestia(name, &[panel], screen(panel.reach(&Shadow::new(0.7, 15.0))));
            assert!(a <= most && k <= 3.0, "{name}: alpha {a}, colour {k}");
        }
    }
}
