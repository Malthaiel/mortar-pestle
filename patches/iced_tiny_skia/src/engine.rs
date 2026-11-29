use crate::Primitive;
use crate::core::renderer::Quad;
use crate::core::{
    Background, Color, Gradient, Rectangle, Size, Transformation, Vector,
};
use crate::graphics::{Image, Text};
use crate::text;

#[derive(Debug)]
pub struct Engine {
    text_pipeline: text::Pipeline,

    #[cfg(feature = "image")]
    pub(crate) raster_pipeline: crate::raster::Pipeline,
    #[cfg(feature = "svg")]
    pub(crate) vector_pipeline: crate::vector::Pipeline,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            text_pipeline: text::Pipeline::new(),
            #[cfg(feature = "image")]
            raster_pipeline: crate::raster::Pipeline::new(),
            #[cfg(feature = "svg")]
            vector_pipeline: crate::vector::Pipeline::new(),
        }
    }

    pub fn draw_quad(
        &mut self,
        quad: &Quad,
        background: &Background,
        transformation: Transformation,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        clip_bounds: Rectangle,
    ) {
        // Ours (2026-11-23): a plain line one pixel thin (an underline, a strike, a
        // hairline) lands on the whole row its top is in, as cosmic-text sets letters
        // (it truncs their y). At a part pixel it painted soft over two rows: iced puts
        // an underline at line top + 0.5 line + 0.42 size, 18.72 at 16 / 24 (M&P Notes'
        // links beside Obsidian's crisp line, 1 under the letters).
        let mut thin = *quad;
        let quad = &mut thin;
        let first = quad.bounds * transformation;
        let plain = quad.border.width == 0.0 && <[f32; 4]>::from(quad.border.radius) == [0.0; 4] && quad.shadow.color.a == 0.0;
        if (first.height - 1.0).abs() < 0.01 && plain {
            quad.bounds.y += (first.y.floor() - first.y) / transformation.scale_factor();
        }
        // Ours (2026-11-23): a plain box's left and right sides on whole pixels, as a
        // browser snaps a background. Two boxes meeting at a part pixel each half
        // covered it and the page showed through as a dark line (M&P Notes: a
        // highlight holding a bold word or a picture is one face per piece).
        let (left, right) = (first.x.round(), (first.x + first.width).round());
        if plain && right > left {
            let scale = transformation.scale_factor();
            quad.bounds.x += (left - first.x) / scale;
            quad.bounds.width = (right - left) / scale;
        }
        let physical_bounds = quad.bounds * transformation;

        // A patch touching only a shadow's soft edge still paints the shadow there
        // (ours, 2026-11-09: the patch is cleared first, so skipping it left a hole).
        let reach = if quad.shadow.color.a > 0.0 {
            quad.shadow.offset.x.abs().max(quad.shadow.offset.y.abs()) + quad.shadow.blur_radius
        } else {
            0.0
        };
        if !clip_bounds.intersects(&(quad.bounds.expand(reach) * transformation)) {
            return;
        }

        let transform = into_transform(transformation);

        // Make sure the border radius is not larger than the bounds
        let border_width = quad
            .border
            .width
            .min(quad.bounds.width / 2.0)
            .min(quad.bounds.height / 2.0);

        let mut fill_border_radius = <[f32; 4]>::from(quad.border.radius);

        for radius in &mut fill_border_radius {
            *radius = (*radius)
                .min(quad.bounds.width / 2.0)
                .min(quad.bounds.height / 2.0);
        }

        let path = rounded_rectangle(quad.bounds, fill_border_radius);

        let shadow = quad.shadow;

        if shadow.color.a > 0.0 {
            let shadow_bounds = Rectangle {
                x: quad.bounds.x + shadow.offset.x - shadow.blur_radius,
                y: quad.bounds.y + shadow.offset.y - shadow.blur_radius,
                width: quad.bounds.width + shadow.blur_radius * 2.0,
                height: quad.bounds.height + shadow.blur_radius * 2.0,
            } * transformation;

            let radii = fill_border_radius
                .into_iter()
                .map(|radius| radius * transformation.scale_factor())
                .collect::<Vec<_>>();
            let (x0, y0, width, height) = (
                shadow_bounds.x as u32,
                shadow_bounds.y as u32,
                shadow_bounds.width as u32,
                shadow_bounds.height as u32,
            );
            // Ours: kept to the surface (a box sliding in from off it).
            let (x1, y1) = ((x0 + width).min(pixels.width()), (y0 + height).min(pixels.height()));
            let (x0, y0) = (x0.min(x1), y0.min(y1));
            let half_width = physical_bounds.width / 2.0;
            let half_height = physical_bounds.height / 2.0;

            if let Some(size) = tiny_skia::Size::from_wh(half_width, half_height)
            {
                let shade = |x: f32, y: f32| {
                    let shadow_distance = rounded_box_sdf(
                        Vector::new(
                            x - physical_bounds.position().x
                                - (shadow.offset.x * transformation.scale_factor())
                                - half_width,
                            y - physical_bounds.position().y
                                - (shadow.offset.y * transformation.scale_factor())
                                - half_height,
                        ),
                        size,
                        &radii,
                    )
                    .max(0.0);
                    let shadow_alpha = 1.0
                        - smoothstep(
                            -shadow.blur_radius * transformation.scale_factor(),
                            shadow.blur_radius * transformation.scale_factor(),
                            shadow_distance,
                        );

                    let mut color = into_color(shadow.color);
                    color.apply_opacity(shadow_alpha);

                    color.to_color_u8().premultiply()
                };

                // Ours (2026-11-09): an opaque box hides the shadow under it, so only
                // the ring round it is worked out and drawn, as four strips (the
                // side panel's 430 x 1386 card took ~20 ms a frame for its whole
                // shadow, against 4-8 ms with none). The hidden part is the box less
                // its corners' round, whole pixels only.
                let (hx0, hy0, hx1, hy1) = match background {
                    Background::Color(color) if color.a >= 1.0 => {
                        let r = radii.iter().fold(0.0_f32, |a, &b| a.max(b));
                        let left = (physical_bounds.x + r).ceil().max(0.0) as u32;
                        let top = (physical_bounds.y + r).ceil().max(0.0) as u32;
                        let right = (physical_bounds.x + physical_bounds.width - r)
                            .floor()
                            .max(0.0) as u32;
                        let bottom = (physical_bounds.y + physical_bounds.height - r)
                            .floor()
                            .max(0.0) as u32;
                        let (left, top) = (left.clamp(x0, x1), top.clamp(y0, y1));
                        (left, top, right.clamp(left, x1), bottom.clamp(top, y1))
                    }
                    // Nothing hidden: the "bottom" strip is the whole shadow.
                    _ => (x0, y0, x0, y0),
                };

                let mut paint = |x: u32, y: u32, w: u32, h: u32| {
                    let colors: Vec<_> = (y..y + h)
                        .flat_map(|y| (x..x + w).map(move |x| (x as f32, y as f32)))
                        .map(|(x, y)| shade(x, y))
                        .collect();

                    if let Some(pixmap) = tiny_skia::IntSize::from_wh(w, h)
                        .and_then(|size| {
                            tiny_skia::Pixmap::from_vec(
                                bytemuck::cast_vec(colors),
                                size,
                            )
                        })
                    {
                        pixels.draw_pixmap(
                            x as i32,
                            y as i32,
                            pixmap.as_ref(),
                            &tiny_skia::PixmapPaint::default(),
                            tiny_skia::Transform::default(),
                            // iced master's fix: the shadow kept to the patch, as all
                            // else is. Unclipped, every repaint laid it again over
                            // pixels not cleared, darker each time (the music box's
                            // menu, 2026-11-09).
                            Some(&*clip_mask),
                        );
                    }
                };

                paint(x0, y0, x1 - x0, hy0 - y0);
                paint(x0, hy1, x1 - x0, y1 - hy1);
                paint(x0, hy0, hx0 - x0, hy1 - hy0);
                paint(hx1, hy0, x1 - hx1, hy1 - hy0);
            }
        }

        let clip_mask = (!physical_bounds.is_within(&clip_bounds))
            .then_some(clip_mask as &_);

        pixels.fill_path(
            &path,
            &tiny_skia::Paint {
                shader: match background {
                    Background::Color(color) => {
                        tiny_skia::Shader::SolidColor(into_color(*color))
                    }
                    Background::Gradient(Gradient::Linear(linear)) => {
                        let (start, end) =
                            linear.angle.to_distance(&quad.bounds);

                        let stops: Vec<tiny_skia::GradientStop> = linear
                            .stops
                            .into_iter()
                            .flatten()
                            .map(|stop| {
                                tiny_skia::GradientStop::new(
                                    stop.offset,
                                    tiny_skia::Color::from_rgba(
                                        stop.color.b,
                                        stop.color.g,
                                        stop.color.r,
                                        stop.color.a,
                                    )
                                    .expect("Create color"),
                                )
                            })
                            .collect();

                        tiny_skia::LinearGradient::new(
                            tiny_skia::Point {
                                x: start.x,
                                y: start.y,
                            },
                            tiny_skia::Point { x: end.x, y: end.y },
                            if stops.is_empty() {
                                vec![tiny_skia::GradientStop::new(
                                    0.0,
                                    tiny_skia::Color::BLACK,
                                )]
                            } else {
                                stops
                            },
                            tiny_skia::SpreadMode::Pad,
                            tiny_skia::Transform::identity(),
                        )
                        .expect("Create linear gradient")
                    }
                },
                anti_alias: true,
                ..tiny_skia::Paint::default()
            },
            tiny_skia::FillRule::EvenOdd,
            transform,
            clip_mask,
        );

        if border_width > 0.0 {
            // Border path is offset by half the border width
            let border_bounds = Rectangle {
                x: quad.bounds.x + border_width / 2.0,
                y: quad.bounds.y + border_width / 2.0,
                width: quad.bounds.width - border_width,
                height: quad.bounds.height - border_width,
            };

            // Make sure the border radius is correct
            let mut border_radius = <[f32; 4]>::from(quad.border.radius);
            let mut is_simple_border = true;

            for radius in &mut border_radius {
                *radius = if *radius == 0.0 {
                    // Path should handle this fine
                    0.0
                } else if *radius > border_width / 2.0 {
                    *radius - border_width / 2.0
                } else {
                    is_simple_border = false;
                    0.0
                }
                .min(border_bounds.width / 2.0)
                .min(border_bounds.height / 2.0);
            }

            // Stroking a path works well in this case
            if is_simple_border {
                let border_path =
                    rounded_rectangle(border_bounds, border_radius);

                pixels.stroke_path(
                    &border_path,
                    &tiny_skia::Paint {
                        shader: tiny_skia::Shader::SolidColor(into_color(
                            quad.border.color,
                        )),
                        anti_alias: true,
                        ..tiny_skia::Paint::default()
                    },
                    &tiny_skia::Stroke {
                        width: border_width,
                        ..tiny_skia::Stroke::default()
                    },
                    transform,
                    clip_mask,
                );
            } else {
                // Draw corners that have too small border radii as having no border radius,
                // but mask them with the rounded rectangle with the correct border radius.
                let mut temp_pixmap = tiny_skia::Pixmap::new(
                    quad.bounds.width as u32,
                    quad.bounds.height as u32,
                )
                .unwrap();

                let mut quad_mask = tiny_skia::Mask::new(
                    quad.bounds.width as u32,
                    quad.bounds.height as u32,
                )
                .unwrap();

                let zero_bounds = Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width: quad.bounds.width,
                    height: quad.bounds.height,
                };
                let path = rounded_rectangle(zero_bounds, fill_border_radius);

                quad_mask.fill_path(
                    &path,
                    tiny_skia::FillRule::EvenOdd,
                    true,
                    transform,
                );
                let path_bounds = Rectangle {
                    x: border_width / 2.0,
                    y: border_width / 2.0,
                    width: quad.bounds.width - border_width,
                    height: quad.bounds.height - border_width,
                };

                let border_radius_path =
                    rounded_rectangle(path_bounds, border_radius);

                temp_pixmap.stroke_path(
                    &border_radius_path,
                    &tiny_skia::Paint {
                        shader: tiny_skia::Shader::SolidColor(into_color(
                            quad.border.color,
                        )),
                        anti_alias: true,
                        ..tiny_skia::Paint::default()
                    },
                    &tiny_skia::Stroke {
                        width: border_width,
                        ..tiny_skia::Stroke::default()
                    },
                    transform,
                    Some(&quad_mask),
                );

                pixels.draw_pixmap(
                    quad.bounds.x as i32,
                    quad.bounds.y as i32,
                    temp_pixmap.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    transform,
                    clip_mask,
                );
            }
        }
    }

    pub fn draw_text(
        &mut self,
        text: &Text,
        transformation: Transformation,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        clip_bounds: Rectangle,
    ) {
        match text {
            Text::Paragraph {
                paragraph,
                position,
                color,
                clip_bounds: local_clip_bounds,
                transformation: local_transformation,
            } => {
                let transformation = transformation * *local_transformation;
                let Some(clip_bounds) = clip_bounds
                    .intersection(&(*local_clip_bounds * transformation))
                else {
                    return;
                };

                let physical_bounds =
                    Rectangle::new(*position, paragraph.min_bounds)
                        * transformation;

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = match physical_bounds.is_within(&clip_bounds) {
                    true => None,
                    false => {
                        adjust_clip_mask(clip_mask, clip_bounds);
                        Some(clip_mask as &_)
                    }
                };

                self.text_pipeline.draw_paragraph(
                    paragraph,
                    *position,
                    *color,
                    pixels,
                    clip_mask.map(|mask| (mask, clip_bounds)),
                    transformation,
                );
            }
            Text::Editor {
                editor,
                position,
                color,
                clip_bounds: local_clip_bounds,
                transformation: local_transformation,
            } => {
                let transformation = transformation * *local_transformation;
                let Some(clip_bounds) = clip_bounds
                    .intersection(&(*local_clip_bounds * transformation))
                else {
                    return;
                };

                let physical_bounds =
                    Rectangle::new(*position, editor.bounds) * transformation;

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = match physical_bounds.is_within(&clip_bounds) {
                    true => None,
                    false => {
                        adjust_clip_mask(clip_mask, clip_bounds);
                        Some(clip_mask as &_)
                    }
                };

                self.text_pipeline.draw_editor(
                    editor,
                    *position,
                    *color,
                    pixels,
                    clip_mask.map(|mask| (mask, clip_bounds)),
                    transformation,
                );
            }
            Text::Cached {
                content,
                bounds,
                color,
                size,
                line_height,
                font,
                align_x,
                align_y,
                shaping,
                clip_bounds: local_clip_bounds,
            } => {
                let physical_bounds = *local_clip_bounds * transformation;

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = match physical_bounds.is_within(&clip_bounds) {
                    true => None,
                    false => {
                        adjust_clip_mask(clip_mask, clip_bounds);
                        Some(clip_mask as &_)
                    }
                };

                self.text_pipeline.draw_cached(
                    content,
                    *bounds,
                    *color,
                    *size,
                    *line_height,
                    *font,
                    *align_x,
                    *align_y,
                    *shaping,
                    pixels,
                    clip_mask.map(|mask| (mask, clip_bounds)),
                    transformation,
                );
            }
            Text::Raw {
                raw,
                transformation: local_transformation,
            } => {
                let Some(buffer) = raw.buffer.upgrade() else {
                    return;
                };

                let transformation = transformation * *local_transformation;
                let (width, height) = buffer.size();

                let physical_bounds = Rectangle::new(
                    raw.position,
                    Size::new(
                        width.unwrap_or(clip_bounds.width),
                        height.unwrap_or(clip_bounds.height),
                    ),
                ) * transformation;

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = (!physical_bounds.is_within(&clip_bounds))
                    .then_some(clip_mask as &_);

                self.text_pipeline.draw_raw(
                    &buffer,
                    raw.position,
                    raw.color,
                    pixels,
                    clip_mask.map(|mask| (mask, clip_bounds)),
                    transformation,
                );
            }
        }
    }

    pub fn draw_primitive(
        &mut self,
        primitive: &Primitive,
        transformation: Transformation,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        clip_bounds: Rectangle,
    ) {
        match primitive {
            Primitive::Fill { path, paint, rule } => {
                let physical_bounds = {
                    let bounds = path.bounds();

                    Rectangle {
                        x: bounds.x(),
                        y: bounds.y(),
                        width: bounds.width(),
                        height: bounds.height(),
                    } * transformation
                };

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = (!physical_bounds.is_within(&clip_bounds))
                    .then_some(clip_mask as &_);

                pixels.fill_path(
                    path,
                    paint,
                    *rule,
                    into_transform(transformation),
                    clip_mask,
                );
            }
            Primitive::Stroke {
                path,
                paint,
                stroke,
            } => {
                let physical_bounds = {
                    let bounds = path.bounds();

                    Rectangle {
                        x: bounds.x() - stroke.width / 2.0,
                        y: bounds.y() - stroke.width / 2.0,
                        width: bounds.width() + stroke.width,
                        height: bounds.height() + stroke.width,
                    } * transformation
                };

                if !clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = (!physical_bounds.is_within(&clip_bounds))
                    .then_some(clip_mask as &_);

                pixels.stroke_path(
                    path,
                    paint,
                    stroke,
                    into_transform(transformation),
                    clip_mask,
                );
            }
        }
    }

    pub fn draw_image(
        &mut self,
        image: &Image,
        _transformation: Transformation,
        _pixels: &mut tiny_skia::PixmapMut<'_>,
        _clip_mask: &mut tiny_skia::Mask,
        _clip_bounds: Rectangle,
    ) {
        match image {
            #[cfg(feature = "image")]
            Image::Raster { image, bounds, .. } => {
                let physical_bounds = *bounds * _transformation;

                if !_clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = (!physical_bounds.is_within(&_clip_bounds))
                    .then_some(_clip_mask as &_);

                let center = physical_bounds.center();
                let radians = f32::from(image.rotation);

                let transform = into_transform(_transformation).post_rotate_at(
                    radians.to_degrees(),
                    center.x,
                    center.y,
                );

                self.raster_pipeline.draw(
                    &image.handle,
                    image.filter_method,
                    *bounds,
                    image.opacity,
                    _pixels,
                    transform,
                    clip_mask,
                );
            }
            #[cfg(feature = "svg")]
            Image::Vector { svg, bounds, .. } => {
                let physical_bounds = *bounds * _transformation;

                if !_clip_bounds.intersects(&physical_bounds) {
                    return;
                }

                let clip_mask = (!physical_bounds.is_within(&_clip_bounds))
                    .then_some(_clip_mask as &_);

                let center = physical_bounds.center();
                let radians = f32::from(svg.rotation);

                let transform = into_transform(_transformation).post_rotate_at(
                    radians.to_degrees(),
                    center.x,
                    center.y,
                );

                self.vector_pipeline.draw(
                    &svg.handle,
                    svg.color,
                    *bounds,
                    svg.opacity,
                    _pixels,
                    transform,
                    clip_mask,
                );
            }
            #[cfg(not(feature = "image"))]
            Image::Raster { .. } => {
                log::warn!(
                    "Unsupported primitive in `iced_tiny_skia`: {image:?}",
                );
            }
            #[cfg(not(feature = "svg"))]
            Image::Vector { .. } => {
                log::warn!(
                    "Unsupported primitive in `iced_tiny_skia`: {image:?}",
                );
            }
        }
    }

    pub fn trim(&mut self) {
        self.text_pipeline.trim_cache();

        #[cfg(feature = "image")]
        self.raster_pipeline.trim_cache();

        #[cfg(feature = "svg")]
        self.vector_pipeline.trim_cache();
    }
}

/// M&P: a dot picture (`Renderer::draw_pixels`) drawn as is, its top left on the
/// nearest whole dot, over only the part inside `clip_bounds`, under the mask
/// where it pokes out of them. Blended here, not by `draw_pixmap`: that one
/// runs tiny-skia's float pipeline over the WHOLE picture ("TODO: partially
/// clipped") and lets the mask drop the rest; a full-size panel's ring on the
/// big screen (4 pictures, 4 patches) took 3.7 ms a picture, 0.5 this way, every
/// dot the same (measured offline 2026-11-29; test below).
pub fn draw_dots(
    dots: &crate::layer::Dots,
    transformation: Transformation,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: &mut tiny_skia::Mask,
    clip_bounds: Rectangle,
) {
    let physical_bounds = dots.bounds * transformation;

    if !clip_bounds.intersects(&physical_bounds) || dots.width == 0 {
        return;
    }

    let height = dots.data.len() as u32 / dots.width;
    let (x, y) = (physical_bounds.x.round() as i32, physical_bounds.y.round() as i32);
    let (w, h) = (pixels.width(), pixels.height());
    let (l, t) = (clip_bounds.x.floor() as i32, clip_bounds.y.floor() as i32);
    let (r, b) = ((clip_bounds.x + clip_bounds.width).ceil() as i32, (clip_bounds.y + clip_bounds.height).ceil() as i32);

    let Some(part) = tiny_skia::IntRect::from_xywh(x, y, dots.width, height)
        .and_then(|p| p.intersect(&tiny_skia::IntRect::from_ltrb(l, t, r, b)?))
        .and_then(|p| p.intersect(&tiny_skia::IntRect::from_xywh(0, 0, w, h)?))
    else {
        return;
    };

    let mask = (!physical_bounds.is_within(&clip_bounds)).then_some(clip_mask.data());
    let dst: &mut [u32] = bytemuck::cast_slice_mut(pixels.data_mut());
    let (left, n) = (part.left() as usize, part.width() as usize);

    for row in part.top()..part.bottom() {
        let at = row as usize * w as usize + left;
        let from = (row - y) as usize * dots.width as usize + (part.left() - x) as usize;
        let (to, src) = (&mut dst[at..at + n], &dots.data[from..from + n]);

        match mask {
            // A mask filled without smoothing holds only 0 and 255.
            Some(m) => to.iter_mut().zip(src).zip(&m[at..at + n]).for_each(|((d, &s), &c)| *d = over(*d, s & (c as u32 * 0x0101_0101))),
            None => to.iter_mut().zip(src).for_each(|(d, &s)| *d = over(*d, s)),
        }
    }
}

/// M&P: premultiplied `s` over `d`, two channels a step in whole numbers, each
/// rounded as tiny-skia's float pipeline rounds it. `s` must be premultiplied
/// (no channel over its alpha: `Dots`), or a channel carries into the next.
#[inline(always)]
fn over(d: u32, s: u32) -> u32 {
    let k = 255 - (s >> 24);
    let rb = (d & 0x00ff_00ff) * k + 0x0080_0080;
    let ag = ((d >> 8) & 0x00ff_00ff) * k + 0x0080_0080;
    let rb = ((rb + ((rb >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff;
    let ag = (ag + ((ag >> 8) & 0x00ff_00ff)) & 0xff00_ff00;
    s + (rb | ag)
}

pub fn into_color(color: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba(color.b, color.g, color.r, color.a)
        .expect("Convert color from iced to tiny_skia")
}

fn into_transform(transformation: Transformation) -> tiny_skia::Transform {
    let translation = transformation.translation();

    tiny_skia::Transform {
        sx: transformation.scale_factor(),
        kx: 0.0,
        ky: 0.0,
        sy: transformation.scale_factor(),
        tx: translation.x,
        ty: translation.y,
    }
}

fn rounded_rectangle(
    bounds: Rectangle,
    border_radius: [f32; 4],
) -> tiny_skia::Path {
    let [top_left, top_right, bottom_right, bottom_left] = border_radius;

    if top_left == 0.0
        && top_right == 0.0
        && bottom_right == 0.0
        && bottom_left == 0.0
    {
        return tiny_skia::PathBuilder::from_rect(
            tiny_skia::Rect::from_xywh(
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
            )
            .expect("Build quad rectangle"),
        );
    }

    if top_left == top_right
        && top_left == bottom_right
        && top_left == bottom_left
        && top_left == bounds.width / 2.0
        && top_left == bounds.height / 2.0
    {
        return tiny_skia::PathBuilder::from_circle(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
            top_left,
        )
        .expect("Build circle path");
    }

    let mut builder = tiny_skia::PathBuilder::new();

    builder.move_to(bounds.x + top_left, bounds.y);
    builder.line_to(bounds.x + bounds.width - top_right, bounds.y);

    if top_right > 0.0 {
        arc_to(
            &mut builder,
            bounds.x + bounds.width - top_right,
            bounds.y,
            bounds.x + bounds.width,
            bounds.y + top_right,
            top_right,
        );
    }

    maybe_line_to(
        &mut builder,
        bounds.x + bounds.width,
        bounds.y + bounds.height - bottom_right,
    );

    if bottom_right > 0.0 {
        arc_to(
            &mut builder,
            bounds.x + bounds.width,
            bounds.y + bounds.height - bottom_right,
            bounds.x + bounds.width - bottom_right,
            bounds.y + bounds.height,
            bottom_right,
        );
    }

    maybe_line_to(
        &mut builder,
        bounds.x + bottom_left,
        bounds.y + bounds.height,
    );

    if bottom_left > 0.0 {
        arc_to(
            &mut builder,
            bounds.x + bottom_left,
            bounds.y + bounds.height,
            bounds.x,
            bounds.y + bounds.height - bottom_left,
            bottom_left,
        );
    }

    maybe_line_to(&mut builder, bounds.x, bounds.y + top_left);

    if top_left > 0.0 {
        arc_to(
            &mut builder,
            bounds.x,
            bounds.y + top_left,
            bounds.x + top_left,
            bounds.y,
            top_left,
        );
    }

    builder.finish().expect("Build rounded rectangle path")
}

fn maybe_line_to(path: &mut tiny_skia::PathBuilder, x: f32, y: f32) {
    if path.last_point() != Some(tiny_skia::Point { x, y }) {
        path.line_to(x, y);
    }
}

fn arc_to(
    path: &mut tiny_skia::PathBuilder,
    x_from: f32,
    y_from: f32,
    x_to: f32,
    y_to: f32,
    radius: f32,
) {
    let svg_arc = kurbo::SvgArc {
        from: kurbo::Point::new(f64::from(x_from), f64::from(y_from)),
        to: kurbo::Point::new(f64::from(x_to), f64::from(y_to)),
        radii: kurbo::Vec2::new(f64::from(radius), f64::from(radius)),
        x_rotation: 0.0,
        large_arc: false,
        sweep: true,
    };

    match kurbo::Arc::from_svg_arc(&svg_arc) {
        Some(arc) => {
            arc.to_cubic_beziers(0.1, |p1, p2, p| {
                path.cubic_to(
                    p1.x as f32,
                    p1.y as f32,
                    p2.x as f32,
                    p2.y as f32,
                    p.x as f32,
                    p.y as f32,
                );
            });
        }
        None => {
            path.line_to(x_to, y_to);
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);

    x * x * (3.0 - 2.0 * x)
}

fn rounded_box_sdf(
    to_center: Vector,
    size: tiny_skia::Size,
    radii: &[f32],
) -> f32 {
    let radius = match (to_center.x > 0.0, to_center.y > 0.0) {
        (true, true) => radii[2],
        (true, false) => radii[1],
        (false, true) => radii[3],
        (false, false) => radii[0],
    };

    let x = (to_center.x.abs() - size.width() + radius).max(0.0);
    let y = (to_center.y.abs() - size.height() + radius).max(0.0);

    (x.powf(2.0) + y.powf(2.0)).sqrt() - radius
}

/// M&P: only the dots the last call filled are wiped, not the whole mask
/// (`Mask::clear`): every layer of every patch comes here, and on the big
/// screen a mask is 4.8 MB, so a full-size panel's 3 layers in 3-4 patches
/// wrote ~50 MB a picture: 4.5 ms of its 4.2 ms budget (measured 2026-11-26).
/// The last rect is kept per mask, by its address and size; a mask this has
/// not seen last is cleared whole. Every write to a clip mask comes through
/// here (`quad_mask` is its own), so nothing else is ever left in one.
pub fn adjust_clip_mask(clip_mask: &mut tiny_skia::Mask, bounds: Rectangle) {
    type Filled = ((usize, u32, u32), [usize; 4]);

    thread_local! {
        static LAST: std::cell::Cell<Option<Filled>> = const { std::cell::Cell::new(None) };
    }

    let (w, h) = (clip_mask.width(), clip_mask.height());
    let key = (clip_mask.data().as_ptr() as usize, w, h);

    match LAST.take() {
        Some((last, [x0, y0, x1, y1])) if last == key => {
            for row in clip_mask.data_mut().chunks_mut(w as usize).take(y1).skip(y0) {
                row[x0..x1].fill(0);
            }
        }
        _ => clip_mask.clear(),
    }

    // What the fill below can touch: out a dot each way, on the mask.
    let clamp = |v: f32, most: u32| (v.max(0.0) as usize).min(most as usize);
    LAST.set(Some((
        key,
        [
            clamp(bounds.x.floor() - 1.0, w),
            clamp(bounds.y.floor() - 1.0, h),
            clamp((bounds.x + bounds.width).ceil() + 1.0, w),
            clamp((bounds.y + bounds.height).ceil() + 1.0, h),
        ],
    )));

    let path = {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.push_rect(
            tiny_skia::Rect::from_xywh(
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
            )
            .unwrap(),
        );

        builder.finish().unwrap()
    };

    clip_mask.fill_path(
        &path,
        tiny_skia::FillRule::EvenOdd,
        false,
        tiny_skia::Transform::default(),
    );
}

#[cfg(test)]
mod mask_tests {
    use super::adjust_clip_mask;
    use crate::core::Rectangle;

    #[test]
    fn a_mask_wiped_in_part_is_the_one_wiped_whole() {
        let r = |x, y, width, height| Rectangle { x, y, width, height };
        let mut mask = tiny_skia::Mask::new(120, 60).unwrap();
        for (a, b) in [(r(10.3, 5.5, 50.2, 20.7), r(70.0, 30.0, 40.0, 20.0)), (r(0.0, 0.0, 120.0, 60.0), r(-5.0, 55.5, 300.0, 9.0))] {
            adjust_clip_mask(&mut mask, a);
            adjust_clip_mask(&mut mask, b);
            let mut fresh = tiny_skia::Mask::new(120, 60).unwrap();
            adjust_clip_mask(&mut fresh, b);
            assert_eq!(mask.data(), fresh.data());
        }
    }

    #[test]
    fn dots_cut_to_the_patch_paint_as_the_whole_picture_did() {
        use crate::core::Transformation;
        let r = |x, y, width, height| Rectangle { x, y, width, height };
        // A see-through ramp, premultiplied, over a grey that shows the blend.
        let (w, h) = (37u32, 23u32);
        let data: std::sync::Arc<[u32]> = (0..w * h)
            .map(|i| {
                let a = i * 7 % 256;
                let c = a * (i % 5) / 4;
                a << 24 | c << 16 | (a - c / 2) << 8 | c / 3
            })
            .collect();
        let dots = crate::layer::Dots { bounds: r(9.4, 6.6, w as f32, h as f32), width: w, data };
        for patch in [r(0.0, 0.0, 30.0, 20.0), r(20.3, 10.5, 50.2, 9.7), r(-4.0, 25.2, 80.0, 3.3), r(60.0, 0.0, 5.0, 5.0), r(0.0, 0.0, 70.0, 40.0)] {
            let mut old = tiny_skia::Pixmap::new(70, 40).unwrap();
            old.fill(tiny_skia::Color::from_rgba8(90, 100, 110, 200));
            let mut new = old.clone();
            let mut mask = tiny_skia::Mask::new(70, 40).unwrap();
            adjust_clip_mask(&mut mask, patch);
            let picture = tiny_skia::PixmapRef::from_bytes(bytemuck::cast_slice(&dots.data), w, h).unwrap();
            old.draw_pixmap(9, 7, picture, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), Some(&mask));
            super::draw_dots(&dots, Transformation::IDENTITY, &mut new.as_mut(), &mut mask, patch);
            assert_eq!(old.data(), new.data(), "{patch:?}");
        }
    }
}
