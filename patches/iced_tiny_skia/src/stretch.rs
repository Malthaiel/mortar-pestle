//! M&P (not iced's): `Renderer::with_stretch`, the jelly stretch of Caelestia's menus
//! (`BlobRect::updatePhysics`, caelestia-dots/shell `0e6da61`). The layers drawn
//! inside one go onto a scratch picture, then onto the window through a 2 x 2
//! matrix about a centre, smoothed (bilinear). Caelestia Menus plan, step 1 piece 4.
use crate::core::{Point, Rectangle, Size, Transformation};
use crate::engine::{self, Engine};
use crate::layer::Layer;

use std::fmt;

/// A stretch, in the window's logical units: what `bounds` holds lands at
/// `centre + M (p - centre)`, `M` = `[[m00, m01], [m01, m11]]` from `matrix`,
/// at `alpha` (0 to 1) of its own strength.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub bounds: Rectangle,
    pub centre: Point,
    pub matrix: [f32; 3],
    pub alpha: f32,
}

/// No stretch at all.
pub const IDENTITY: [f32; 3] = [1.0, 0.0, 1.0];

impl Stretch {
    /// Where the part of `bounds` inside the stretch lands, widened by two
    /// dots for the smoothing and the scratch's clear edge.
    pub fn reach(&self, bounds: Rectangle) -> Option<Rectangle> {
        let bounds = bounds.intersection(&self.bounds)?;
        let [a, b, d] = self.matrix;
        let Point { x: cx, y: cy } = self.centre;

        let corners = [
            (bounds.x, bounds.y),
            (bounds.x + bounds.width, bounds.y),
            (bounds.x, bounds.y + bounds.height),
            (bounds.x + bounds.width, bounds.y + bounds.height),
        ]
        .map(|(x, y)| {
            (
                cx + a * (x - cx) + b * (y - cy),
                cy + b * (x - cx) + d * (y - cy),
            )
        });

        let (mut left, mut top) = corners[0];
        let (mut right, mut bottom) = corners[0];

        for (x, y) in corners {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }

        Some(
            Rectangle {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            }
            .expand(2.0),
        )
    }
}

/// The most cores the scratch is laid down on (as `mp_ui::blob::paint`), and
/// the fewest rows worth a core of its own.
const CORES: usize = 4;
const ROWS: usize = 32;

/// Lays `picture` onto the dots of `pixels` that `lands` covers (a hard
/// edge, as the clip mask's), through `transform` at `alpha`: its rows shared
/// out over up to `CORES` cores, each band a fill of its own rows (the
/// picture's one clear dot round its edge spreads out clear).
fn lay(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    picture: tiny_skia::PixmapRef<'_>,
    transform: tiny_skia::Transform,
    quality: tiny_skia::FilterQuality,
    alpha: f32,
    lands: Rectangle,
) {
    // A dot is in when its middle is (the clip mask's fill, unsmoothed).
    let dots = |from: f32, to: f32, most: u32| {
        let start = (from - 0.5).ceil().max(0.0) as u32;
        (start.min(most), ((to - 0.5).ceil().max(0.0) as u32).min(most))
    };
    let (width, height) = (pixels.width(), pixels.height());
    let (x0, x1) = dots(lands.x, lands.x + lands.width, width);
    let (y0, y1) = dots(lands.y, lands.y + lands.height, height);

    if x0 >= x1 || y0 >= y1 {
        return;
    }

    let stride = width as usize * 4;
    let rows = (y1 - y0) as usize;
    let cores = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(CORES)
        .min(rows.div_ceil(ROWS))
        .max(1);
    let per = rows.div_ceil(cores);
    let data = &mut pixels.data_mut()
        [y0 as usize * stride..y1 as usize * stride];

    let band = |(i, rows): (usize, &mut [u8])| {
        let top = (y0 as usize + i * per) as f32;
        let h = (rows.len() / stride) as u32;
        let (Some(mut band), Some(rect)) = (
            tiny_skia::PixmapMut::from_bytes(rows, width, h),
            tiny_skia::Rect::from_ltrb(x0 as f32, 0.0, x1 as f32, h as f32),
        ) else {
            return;
        };
        let paint = tiny_skia::Paint {
            shader: tiny_skia::Pattern::new(
                picture,
                tiny_skia::SpreadMode::Pad,
                quality,
                alpha,
                transform.post_translate(0.0, -top),
            ),
            anti_alias: false,
            ..tiny_skia::Paint::default()
        };
        band.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
    };

    let mut bands = data.chunks_mut(per * stride).enumerate();
    let first = bands.next();

    std::thread::scope(|scope| {
        for b in bands {
            let _ = scope.spawn(move || band(b));
        }
        if let Some(b) = first {
            band(b);
        }
    });
}

/// The scratch picture and its clip, kept between frames while something is
/// stretched (the renderer drops it on the first frame with none).
#[derive(Default)]
pub struct Scratch(Option<(tiny_skia::Pixmap, tiny_skia::Mask)>);

impl fmt::Debug for Scratch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some((picture, _)) => {
                write!(f, "Scratch({} x {})", picture.width(), picture.height())
            }
            None => write!(f, "Scratch(None)"),
        }
    }
}

impl Scratch {
    /// Draws `layers` (one `with_stretch`) onto `pixels` through `stretch`,
    /// within `damage_bounds` (physical).
    pub fn draw(
        &mut self,
        engine: &mut Engine,
        layers: &[Layer],
        stretch: Stretch,
        scale_factor: f32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        damage_bounds: Rectangle,
    ) {
        let lands = stretch
            .reach(stretch.bounds)
            .and_then(|reach| (reach * scale_factor).intersection(&damage_bounds));

        let Some(lands) = lands else {
            return;
        };

        // Whole dots, one clear dot round the edge so the smoothing fades it out.
        let area = stretch.bounds * scale_factor;
        let x = area.x.floor() - 1.0;
        let y = area.y.floor() - 1.0;
        let width = ((area.x + area.width).ceil() + 1.0 - x) as u32;
        let height = ((area.y + area.height).ceil() + 1.0 - y) as u32;

        let (picture, mask) = match &mut self.0 {
            Some((picture, mask))
                if picture.width() == width && picture.height() == height =>
            {
                picture.fill(tiny_skia::Color::TRANSPARENT);
                (picture, mask)
            }
            slot => {
                let (Some(picture), Some(mask)) = (
                    tiny_skia::Pixmap::new(width, height),
                    tiny_skia::Mask::new(width, height),
                ) else {
                    return;
                };
                let (picture, mask) = slot.insert((picture, mask));
                (picture, mask)
            }
        };

        let base = Transformation::translate(-x, -y)
            * Transformation::scale(scale_factor);
        let inside = Rectangle::new(
            Point::new(area.x - x, area.y - y),
            Size::new(area.width, area.height),
        );

        for layer in layers {
            let Some(layer_bounds) = (layer.bounds * base).intersection(&inside)
            else {
                continue;
            };

            engine::adjust_clip_mask(mask, layer_bounds);

            crate::draw_layer(
                engine,
                layer,
                base,
                &mut picture.as_mut(),
                mask,
                layer_bounds,
            );
        }

        // Scratch dot q lands at c + M (q + (x, y) - c).
        let [a, b, d] = stretch.matrix;
        let cx = stretch.centre.x * scale_factor;
        let cy = stretch.centre.y * scale_factor;
        let transform = tiny_skia::Transform::from_row(
            a,
            b,
            b,
            d,
            cx + a * (x - cx) + b * (y - cy),
            cy + b * (x - cx) + d * (y - cy),
        );

        // Only faded (no stretch): whole dots onto whole dots, so as sharp as
        // drawn straight.
        let quality = if stretch.matrix == IDENTITY {
            tiny_skia::FilterQuality::Nearest
        } else {
            tiny_skia::FilterQuality::Bilinear
        };

        lay(pixels, picture.as_ref(), transform, quality, stretch.alpha, lands);
    }
}

#[cfg(test)]
mod tests {
    use crate::core::renderer::{Headless as _, Quad, Renderer as _};
    use crate::core::text::Renderer as _;
    use crate::core::{
        Color, Font, Pixels, Point, Rectangle, Size, Text, alignment, text,
    };
    use crate::{Layer, Renderer};

    use std::sync::Arc;

    const W: u32 = 100;
    const H: u32 = 40;

    /// A white box from x 40 to 60, y 10 to 30, in a stretch of `bounds`
    /// (20, 10, 60, 20) about (50, 20).
    fn boxed(renderer: &mut Renderer, matrix: [f32; 3]) {
        faded(renderer, matrix, 1.0);
    }

    /// The same at `alpha`.
    fn faded(renderer: &mut Renderer, matrix: [f32; 3], alpha: f32) {
        renderer.with_stretch(
            Rectangle::new(Point::new(20.0, 10.0), Size::new(60.0, 20.0)),
            Point::new(50.0, 20.0),
            matrix,
            alpha,
            |renderer| {
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(40.0, 10.0),
                            Size::new(20.0, 20.0),
                        ),
                        ..Quad::default()
                    },
                    Color::WHITE,
                );
            },
        );
    }

    fn renderer(draw: impl FnOnce(&mut Renderer)) -> Renderer {
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.0));
        renderer.reset(Rectangle::with_size(Size::new(W as f32, H as f32)));
        draw(&mut renderer);
        renderer
    }

    /// RGBA, a row of `W` dots at a time.
    fn shot(draw: impl FnOnce(&mut Renderer)) -> Vec<u8> {
        renderer(draw).screenshot(Size::new(W, H), 1.0, Color::BLACK)
    }

    fn red(shot: &[u8], x: u32, y: u32) -> u8 {
        shot[((y * W + x) * 4) as usize]
    }

    #[test]
    fn rest_draws_straight() {
        let plain = shot(|renderer| {
            renderer.with_layer(
                Rectangle::new(Point::new(20.0, 10.0), Size::new(60.0, 20.0)),
                |renderer| {
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(40.0, 10.0),
                                Size::new(20.0, 20.0),
                            ),
                            ..Quad::default()
                        },
                        Color::WHITE,
                    );
                },
            );
        });

        assert_eq!(shot(|renderer| boxed(renderer, [1.0, 0.0, 1.0])), plain);
        assert!(renderer(|renderer| boxed(renderer, [1.0, 0.0, 1.0]))
            .layers()
            .iter()
            .all(|layer| layer.stretch.is_none()));
    }

    #[test]
    fn a_fade_alone_is_half_the_plain_drawing() {
        let plain = shot(|renderer| boxed(renderer, [1.0, 0.0, 1.0]));
        let half = shot(|renderer| faded(renderer, [1.0, 0.0, 1.0], 0.5));

        // Each dot half as bright (one level either way for the rounding), no
        // smoothing: the box's edge dots stay whole.
        for (i, (&p, &h)) in plain.iter().zip(&half).enumerate() {
            if i % 4 == 3 {
                continue;
            }
            assert!((i32::from(p) / 2 - i32::from(h)).abs() <= 1, "dot {}: {p} -> {h}", i / 4);
        }
        assert_eq!(red(&half, 39, 20), 0);
        assert!((127..=128).contains(&red(&half, 40, 20)));
        assert!((127..=128).contains(&red(&half, 59, 20)));
        assert_eq!(red(&half, 60, 20), 0);
    }

    #[test]
    fn nothing_at_no_strength() {
        let black = shot(|_| {});

        assert_eq!(shot(|renderer| faded(renderer, [1.0, 0.0, 1.0], 0.0)), black);
        assert_eq!(shot(|renderer| faded(renderer, [1.5, 0.0, 1.0], -0.2)), black);
        assert_eq!(shot(|renderer| faded(renderer, [1.0, 0.0, 1.0], f32::NAN)), black);
        // Past full strength is full strength.
        assert_eq!(
            shot(|renderer| faded(renderer, [1.0, 0.0, 1.0], 1.7)),
            shot(|renderer| boxed(renderer, [1.0, 0.0, 1.0]))
        );
    }

    #[test]
    fn stretch_scales_about_the_centre() {
        // Twice as wide: the box runs 30 to 70. Dot x's middle samples the
        // scratch at 50 + (x + 0.5 - 50) / 2, so 29 and 30 (and 69, 70) are
        // part lit, a quarter and three quarters.
        let shot = shot(|renderer| boxed(renderer, [2.0, 0.0, 1.0]));
        let row: Vec<u8> = (0..W).map(|x| red(&shot, x, 20)).collect();

        assert_eq!(&row[..=28], &[0; 29][..], "{row:?}");
        assert!((60..=68).contains(&row[29]), "{row:?}");
        assert!((187..=195).contains(&row[30]), "{row:?}");
        assert!(row[31..=68].iter().all(|&v| v == 255), "{row:?}");
        assert!((187..=195).contains(&row[69]), "{row:?}");
        assert!((60..=68).contains(&row[70]), "{row:?}");
        assert_eq!(&row[71..], &[0; 29][..], "{row:?}");

        // Height kept: lit from y 10 to 29 in the box's middle.
        let column: Vec<u8> = (0..H).map(|y| red(&shot, 50, y)).collect();
        assert!(column[..10].iter().all(|&v| v == 0), "{column:?}");
        assert!(column[10..30].iter().all(|&v| v == 255), "{column:?}");
        assert!(column[30..].iter().all(|&v| v == 0), "{column:?}");
    }

    #[test]
    fn a_new_stretch_repaints_where_it_reached() {
        let before = renderer(|renderer| boxed(renderer, [2.0, 0.0, 1.0]));
        let mut after = renderer(|renderer| boxed(renderer, [1.0, 0.0, 1.0]));

        let damage = crate::graphics::damage::diff(
            before.layers.as_slice(),
            after.layers(),
            Layer::footprint,
            Layer::damage,
        );
        let all = damage.iter().fold(damage[0], |all, d| all.union(d));

        // The stretch reached 50 -+ 2 x 30 = -10 to 110 (two dots more).
        assert!(all.x <= -10.0 && all.x + all.width >= 110.0, "{damage:?}");
        assert!(all.y <= 10.0 && all.y + all.height >= 30.0, "{damage:?}");
    }

    #[test]
    fn shared_rows_match_one_core() {
        // A tall picture of every colour through a slanted stretch at 0.7,
        // onto a part-cut area of a grey window: shared out over the cores,
        // and as tiny-skia lays it in one go under a clip mask.
        let (w, h) = (120u32, 300u32);
        // With the scratch's one clear dot round its edge.
        let (pw, ph) = (80usize, 260usize);
        let mut picture = tiny_skia::Pixmap::new(pw as u32, ph as u32).unwrap();
        for (i, px) in picture.pixels_mut().iter_mut().enumerate() {
            let (x, y) = (i % pw, i / pw);
            if x == 0 || y == 0 || x == pw - 1 || y == ph - 1 {
                continue;
            }
            let a = (i * 7 % 256) as u8;
            *px = tiny_skia::ColorU8::from_rgba(
                (i % 251) as u8 / 2,
                (i * 3 % 241) as u8,
                (i * 5 % 239) as u8,
                a,
            )
            .premultiply();
        }
        let lands = Rectangle::new(Point::new(3.4, 7.7), Size::new(101.2, 270.9));
        let mut grey = tiny_skia::Pixmap::new(w, h).unwrap();
        grey.fill(tiny_skia::Color::from_rgba8(40, 60, 80, 255));

        // Smoothed through a slant; unsmoothed only ever by whole dots (no
        // stretch, only a fade).
        for (quality, transform) in [
            (
                tiny_skia::FilterQuality::Bilinear,
                tiny_skia::Transform::from_row(1.05, 0.08, 0.08, 0.97, 12.3, 9.6),
            ),
            (
                tiny_skia::FilterQuality::Nearest,
                tiny_skia::Transform::from_translate(13.0, 9.0),
            ),
        ] {
            let mut shared = grey.clone();
            super::lay(
                &mut shared.as_mut(),
                picture.as_ref(),
                transform,
                quality,
                0.7,
                lands,
            );

            let mut one = grey.clone();
            let mut mask = tiny_skia::Mask::new(w, h).unwrap();
            crate::engine::adjust_clip_mask(&mut mask, lands);
            one.draw_pixmap(
                0,
                0,
                picture.as_ref(),
                &tiny_skia::PixmapPaint {
                    quality,
                    opacity: 0.7,
                    ..tiny_skia::PixmapPaint::default()
                },
                transform,
                Some(&mask),
            );

            assert!(one.data() != grey.data(), "{quality:?}: drew nothing");
            let worst = one
                .data()
                .iter()
                .zip(shared.data())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            let differ = one.data().iter().zip(shared.data()).filter(|(a, b)| a != b).count();
            // Each band's own sum of the transform rounds a level apart in a
            // few dots (7 of 144,000, measured), never along the joins.
            assert!(worst <= 1 && differ < 50, "{quality:?}: worst {worst}, {differ} differ");
        }
    }

    #[test]
    fn dots_draw_as_is_under_the_boxes() {
        // 0xAARRGGBB, premultiplied: red, green, then blue at half.
        let data: Arc<[u32]> = Arc::new([0xFF_FF_00_00, 0xFF_00_FF_00, 0x80_00_00_80]);
        let shot = shot(|renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(Point::new(6.0, 5.0), Size::new(1.0, 1.0)),
                    ..Quad::default()
                },
                Color::WHITE,
            );
            renderer.draw_pixels(
                Rectangle::new(Point::new(4.6, 5.2), Size::new(3.0, 1.0)),
                3,
                data,
            );
        });
        let dot = |x: u32| &shot[((5 * W + x) * 4) as usize..][..4];

        assert_eq!(dot(5), [255, 0, 0, 255]);
        assert_eq!(dot(6), [255, 255, 255, 255], "the box sits over the dots");
        assert_eq!(dot(7), [0, 0, 128, 255]);
        assert_eq!(dot(8), [0, 0, 0, 255]);
    }

    /// Not a check: `MP_TEST_PICTURES=<folder>` saves a box with words at rest
    /// and stretched, raw RGBA (`ffmpeg -f rawvideo -pix_fmt rgba -s 320x120`).
    #[test]
    fn pictures() {
        let Some(folder) = std::env::var_os("MP_TEST_PICTURES") else {
            return;
        };
        let size = Size::new(320, 120);

        for (name, matrix) in [
            ("rest", [1.0, 0.0, 1.0]),
            ("wide", [1.35, 0.0, 1.0 / 1.35]),
            ("tall", [1.0 / 1.2, 0.0, 1.2]),
            ("slant", [1.15, 0.12, 0.88]),
        ] {
            let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.0));
            renderer.reset(Rectangle::with_size(Size::new(320.0, 120.0)));
            renderer.with_stretch(
                Rectangle::new(Point::new(80.0, 20.0), Size::new(160.0, 80.0)),
                Point::new(160.0, 60.0),
                matrix,
                1.0,
                |renderer| {
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(80.0, 20.0),
                                Size::new(160.0, 80.0),
                            ),
                            border: crate::core::border::rounded(16),
                            ..Quad::default()
                        },
                        Color::from_rgb8(0x2a, 0x2a, 0x2a),
                    );
                    renderer.fill_text(
                        Text {
                            content: "Bluetooth".to_owned(),
                            bounds: Size::new(160.0, 80.0),
                            size: Pixels(18.0),
                            line_height: text::LineHeight::default(),
                            font: Font::DEFAULT,
                            align_x: text::Alignment::Center,
                            align_y: alignment::Vertical::Center,
                            shaping: text::Shaping::Advanced,
                            wrapping: text::Wrapping::None,
                        },
                        Point::new(160.0, 60.0),
                        Color::WHITE,
                        Rectangle::new(Point::new(0.0, 0.0), Size::new(320.0, 120.0)),
                    );
                },
            );
            let shot = renderer.screenshot(size, 1.0, Color::BLACK);
            std::fs::write(
                std::path::Path::new(&folder).join(format!("{name}.rgba")),
                shot,
            )
            .unwrap();
        }
    }
}
