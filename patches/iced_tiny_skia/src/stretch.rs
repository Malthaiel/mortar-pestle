//! M&P (not iced's): `Renderer::with_stretch`, the jelly stretch of Caelestia's menus
//! (`BlobRect::updatePhysics`, caelestia-dots/shell `0e6da61`). The layers drawn
//! inside one go onto a scratch picture, then onto the window through a 2 x 2
//! matrix about a centre, smoothed (bilinear). Caelestia Menus plan, step 1 piece 4.
use crate::core::{Point, Rectangle, Size, Transformation};
use crate::engine::{self, Engine};
use crate::layer::Layer;

use std::fmt;

/// A stretch, in the window's logical units: what `bounds` holds lands at
/// `centre + M (p - centre)`, `M` = `[[m00, m01], [m01, m11]]` from `matrix`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub bounds: Rectangle,
    pub centre: Point,
    pub matrix: [f32; 3],
}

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
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        engine: &mut Engine,
        layers: &[Layer],
        stretch: Stretch,
        scale_factor: f32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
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

        engine::adjust_clip_mask(clip_mask, lands);

        pixels.draw_pixmap(
            0,
            0,
            picture.as_ref(),
            &tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..tiny_skia::PixmapPaint::default()
            },
            tiny_skia::Transform::from_row(
                a,
                b,
                b,
                d,
                cx + a * (x - cx) + b * (y - cy),
                cy + b * (x - cx) + d * (y - cy),
            ),
            Some(clip_mask),
        );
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
        renderer.with_stretch(
            Rectangle::new(Point::new(20.0, 10.0), Size::new(60.0, 20.0)),
            Point::new(50.0, 20.0),
            matrix,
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
