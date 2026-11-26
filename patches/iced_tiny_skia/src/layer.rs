use crate::Primitive;
use crate::core::renderer::Quad;
use crate::stretch::Stretch;
use crate::core::{
    self, Background, Color, Point, Rectangle, Svg, Transformation,
};
use crate::graphics::damage;
use crate::graphics::layer;
use crate::graphics::text::{Editor, Paragraph, Text};
use crate::graphics::{self, Image};

use std::fmt;
use std::sync::Arc;

pub type Stack = layer::Stack<Layer>;

#[derive(Debug, Clone)]
pub struct Layer {
    pub bounds: Rectangle,
    pub quads: Vec<(Quad, Background)>,
    pub primitives: Vec<Item<Primitive>>,
    pub images: Vec<Image>,
    pub text: Vec<Item<Text>>,
    // M&P: pictures worked out dot by dot (`Renderer::draw_pixels`), and the
    // stretch this layer is drawn through (`Renderer::with_stretch`).
    pub dots: Vec<Dots>,
    pub stretch: Option<Stretch>,
    // M&P: the sheet this layer is drawn onto (`Renderer::with_sheet`).
    pub sheet: Option<u32>,
}

/// M&P: a picture worked out dot by dot: premultiplied `0xAARRGGBB`, `width`
/// dots a row, its top left at `bounds`'s.
#[derive(Clone)]
pub struct Dots {
    pub bounds: Rectangle,
    pub width: u32,
    pub data: Arc<[u32]>,
}

impl fmt::Debug for Dots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dots")
            .field("bounds", &self.bounds)
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

impl Layer {
    pub fn draw_dots(
        &mut self,
        bounds: Rectangle,
        width: u32,
        data: Arc<[u32]>,
        transformation: Transformation,
    ) {
        self.dots.push(Dots {
            bounds: bounds * transformation,
            width,
            data,
        });
    }

    pub fn draw_quad(
        &mut self,
        mut quad: Quad,
        background: Background,
        transformation: Transformation,
    ) {
        quad.bounds = quad.bounds * transformation;
        self.quads.push((quad, background));
    }

    pub fn draw_paragraph(
        &mut self,
        paragraph: &Paragraph,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        let paragraph = Text::Paragraph {
            paragraph: paragraph.downgrade(),
            position,
            color,
            clip_bounds,
            transformation,
        };

        self.text.push(Item::Live(paragraph));
    }

    pub fn draw_editor(
        &mut self,
        editor: &Editor,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        let editor = Text::Editor {
            editor: editor.downgrade(),
            position,
            color,
            clip_bounds,
            transformation,
        };

        self.text.push(Item::Live(editor));
    }

    pub fn draw_text(
        &mut self,
        text: core::Text,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        // M&P: the box is scaled by the zoom alone. iced multiplied it through the
        // whole transform, where 0 x an endless side is NaN: the width read as 0
        // and every letter took its own line (mp-shell's lyrics, the "Media" tab
        // drawn as "M", 2026-11-03).
        let text = Text::Cached {
            content: text.content,
            bounds: Rectangle::new(
                position * transformation,
                text.bounds * transformation.scale_factor(),
            ),
            color,
            size: text.size * transformation.scale_factor(),
            line_height: text.line_height.to_absolute(text.size)
                * transformation.scale_factor(),
            font: text.font,
            align_x: text.align_x,
            align_y: text.align_y,
            shaping: text.shaping,
            clip_bounds: clip_bounds * transformation,
        };

        self.text.push(Item::Live(text));
    }

    pub fn draw_text_raw(
        &mut self,
        raw: graphics::text::Raw,
        transformation: Transformation,
    ) {
        let raw = Text::Raw {
            raw,
            transformation,
        };

        self.text.push(Item::Live(raw));
    }

    pub fn draw_text_group(
        &mut self,
        text: Vec<Text>,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        self.text
            .push(Item::Group(text, clip_bounds, transformation));
    }

    pub fn draw_text_cache(
        &mut self,
        text: Arc<[Text]>,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        self.text
            .push(Item::Cached(text, clip_bounds, transformation));
    }

    pub fn draw_image(&mut self, image: Image, transformation: Transformation) {
        match image {
            Image::Raster {
                image,
                bounds,
                clip_bounds,
            } => {
                self.draw_raster(image, bounds, clip_bounds, transformation);
            }
            Image::Vector {
                svg,
                bounds,
                clip_bounds,
            } => {
                self.draw_svg(svg, bounds, clip_bounds, transformation);
            }
        }
    }

    pub fn draw_raster(
        &mut self,
        image: core::Image,
        bounds: Rectangle,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        let image = Image::Raster {
            image: core::Image {
                border_radius: image.border_radius
                    * transformation.scale_factor(),
                ..image
            },
            bounds: bounds * transformation,
            clip_bounds: clip_bounds * transformation,
        };

        self.images.push(image);
    }

    pub fn draw_svg(
        &mut self,
        svg: Svg,
        bounds: Rectangle,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        let svg = Image::Vector {
            svg,
            bounds: bounds * transformation,
            clip_bounds: clip_bounds * transformation,
        };

        self.images.push(svg);
    }

    pub fn draw_primitive_group(
        &mut self,
        primitives: Vec<Primitive>,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        self.primitives.push(Item::Group(
            primitives,
            clip_bounds * transformation,
            transformation,
        ));
    }

    pub fn draw_primitive_cache(
        &mut self,
        primitives: Arc<[Primitive]>,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        self.primitives.push(Item::Cached(
            primitives,
            clip_bounds * transformation,
            transformation,
        ));
    }

    /// M&P: where this layer can reach on the window: a stretched layer's
    /// bounds go where its stretch puts them.
    pub fn footprint(&self) -> Vec<Rectangle> {
        match self.stretch {
            Some(stretch) => stretch.reach(self.bounds).into_iter().collect(),
            None => vec![self.bounds],
        }
    }

    /// M&P: a stretched layer's changes land where its stretch puts them; a new
    /// stretch repaints all it reached and reaches.
    pub fn damage(previous: &Self, current: &Self) -> Vec<Rectangle> {
        match (previous.stretch, current.stretch) {
            (None, None) => Self::changes(previous, current),
            (Some(before), Some(now))
                if before == now && previous.bounds == current.bounds =>
            {
                Self::changes(previous, current)
                    .into_iter()
                    .filter_map(|bounds| now.reach(bounds))
                    .collect()
            }
            _ => {
                let mut damage = previous.footprint();
                damage.extend(current.footprint());
                damage
            }
        }
    }

    fn changes(previous: &Self, current: &Self) -> Vec<Rectangle> {
        if previous.bounds != current.bounds {
            return vec![previous.bounds, current.bounds];
        }

        let mut damage = damage::list(
            &previous.quads,
            &current.quads,
            // iced master's: a box's shadow is part of what changes when it does.
            |(quad, _)| {
                let reach = if quad.shadow.color.a > 0.0 {
                    quad.shadow.offset.x.abs().max(quad.shadow.offset.y.abs()) + quad.shadow.blur_radius
                } else {
                    0.0
                };
                quad.bounds
                    .expand(1.0)
                    .intersection(&current.bounds)
                    .map(|bounds| bounds.expand(reach))
                    .into_iter()
                    .collect()
            },
            |(quad_a, background_a), (quad_b, background_b)| {
                quad_a == quad_b && background_a == background_b
            },
        );

        let text = damage::diff(
            &previous.text,
            &current.text,
            |item| {
                item.as_slice()
                    .iter()
                    .filter_map(visible_bounds)
                    .map(|bounds| bounds * item.transformation())
                    .collect()
            },
            |text_a, text_b| {
                damage::list(
                    text_a.as_slice(),
                    text_b.as_slice(),
                    |text| {
                        visible_bounds(text)
                            .into_iter()
                            .map(|bounds| bounds * text_a.transformation())
                            .collect()
                    },
                    |text_a, text_b| text_a == text_b,
                )
            },
        );

        let primitives = damage::list(
            &previous.primitives,
            &current.primitives,
            |item| match item {
                Item::Live(primitive) => vec![primitive.visible_bounds()],
                Item::Group(primitives, group_bounds, transformation) => {
                    primitives
                        .as_slice()
                        .iter()
                        .map(Primitive::visible_bounds)
                        .map(|bounds| bounds * *transformation)
                        .filter_map(|bounds| bounds.intersection(group_bounds))
                        .collect()
                }
                Item::Cached(_primitives, bounds, _transformation) => {
                    vec![*bounds]
                }
            },
            |primitive_a, primitive_b| match (primitive_a, primitive_b) {
                (
                    Item::Cached(cache_a, bounds_a, transformation_a),
                    Item::Cached(cache_b, bounds_b, transformation_b),
                ) => {
                    Arc::ptr_eq(cache_a, cache_b)
                        && bounds_a == bounds_b
                        && transformation_a == transformation_b
                }
                _ => false,
            },
        );

        let images = damage::list(
            &previous.images,
            &current.images,
            |image| vec![image.bounds().expand(1.0)],
            Image::eq,
        );

        let dots = damage::list(
            &previous.dots,
            &current.dots,
            |dots| vec![dots.bounds.expand(1.0)],
            |a, b| {
                a.bounds == b.bounds
                    && a.width == b.width
                    && Arc::ptr_eq(&a.data, &b.data)
            },
        );

        damage.extend(text);
        damage.extend(primitives);
        damage.extend(images);
        damage.extend(dots);
        damage
    }
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            bounds: Rectangle::INFINITE,
            quads: Vec::new(),
            primitives: Vec::new(),
            text: Vec::new(),
            images: Vec::new(),
            dots: Vec::new(),
            stretch: None,
            sheet: None,
        }
    }
}

impl graphics::Layer for Layer {
    fn with_bounds(bounds: Rectangle) -> Self {
        Self {
            bounds,
            ..Self::default()
        }
    }

    fn bounds(&self) -> Rectangle {
        self.bounds
    }

    fn flush(&mut self) {}

    fn resize(&mut self, bounds: Rectangle) {
        self.bounds = bounds;
    }

    fn reset(&mut self) {
        self.bounds = Rectangle::INFINITE;

        self.quads.clear();
        self.primitives.clear();
        self.text.clear();
        self.images.clear();
        self.dots.clear();
        self.stretch = None;
        self.sheet = None;
    }

    // M&P: dots are drawn first, so they are the first level.
    fn start(&self) -> usize {
        if !self.dots.is_empty() {
            return 1;
        }

        if !self.quads.is_empty() {
            return 2;
        }

        if !self.primitives.is_empty() {
            return 3;
        }

        if !self.images.is_empty() {
            return 4;
        }

        if !self.text.is_empty() {
            return 5;
        }

        usize::MAX
    }

    fn end(&self) -> usize {
        if !self.text.is_empty() {
            return 5;
        }

        if !self.images.is_empty() {
            return 4;
        }

        if !self.primitives.is_empty() {
            return 3;
        }

        if !self.quads.is_empty() {
            return 2;
        }

        if !self.dots.is_empty() {
            return 1;
        }

        0
    }

    fn merge(&mut self, layer: &mut Self) {
        self.dots.append(&mut layer.dots);
        self.quads.append(&mut layer.quads);
        self.primitives.append(&mut layer.primitives);
        self.text.append(&mut layer.text);
        self.images.append(&mut layer.images);
    }
}

#[derive(Debug, Clone)]
pub enum Item<T> {
    Live(T),
    Group(Vec<T>, Rectangle, Transformation),
    Cached(Arc<[T]>, Rectangle, Transformation),
}

impl<T> Item<T> {
    pub fn transformation(&self) -> Transformation {
        match self {
            Item::Live(_) => Transformation::IDENTITY,
            Item::Group(_, _, transformation)
            | Item::Cached(_, _, transformation) => *transformation,
        }
    }

    pub fn clip_bounds(&self) -> Rectangle {
        match self {
            Item::Live(_) => Rectangle::INFINITE,
            Item::Group(_, clip_bounds, _)
            | Item::Cached(_, clip_bounds, _) => *clip_bounds,
        }
    }

    pub fn as_slice(&self) -> &[T] {
        match self {
            Item::Live(item) => std::slice::from_ref(item),
            Item::Group(group, _, _) => group.as_slice(),
            Item::Cached(cache, _, _) => cache,
        }
    }
}

/// M&P: `Text::visible_bounds` puts a cached text's box at its anchor point, but the
/// engine draws centred, right or bottom aligned text before that point (`text.rs`
/// `draw_cached`), so a change missed that part of it: the top half of every
/// vertically centred word (a fading highlight left half-lit letters in mp-shell's
/// replay menu, 2026-11-04). The box moves as the engine moves the text, by its whole
/// side (the text is never larger); an endless side takes the clip's.
fn visible_bounds(text: &Text) -> Option<Rectangle> {
    let Text::Cached { bounds, clip_bounds, align_x, align_y, .. } = text else {
        return text.visible_bounds();
    };
    let along = |start: f32, size: f32, share: f32, clip: (f32, f32)| {
        if share == 0.0 {
            (start, size)
        } else if size.is_finite() {
            (start - size * share, size)
        } else {
            clip
        }
    };
    let (x, width) = along(
        bounds.x,
        bounds.width,
        match align_x {
            core::text::Alignment::Center => 0.5,
            core::text::Alignment::Right => 1.0,
            _ => 0.0,
        },
        (clip_bounds.x, clip_bounds.width),
    );
    let (y, height) = along(
        bounds.y,
        bounds.height,
        match align_y {
            core::alignment::Vertical::Top => 0.0,
            core::alignment::Vertical::Center => 0.5,
            core::alignment::Vertical::Bottom => 1.0,
        },
        (clip_bounds.y, clip_bounds.height),
    );
    Rectangle { x, y, width, height }.intersection(clip_bounds)
}
