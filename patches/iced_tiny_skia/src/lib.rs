#![allow(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
pub mod window;

mod engine;
mod layer;
mod primitive;
mod settings;
mod sheet;
mod stretch;
mod text;

#[cfg(feature = "image")]
mod raster;

#[cfg(feature = "svg")]
mod vector;

#[cfg(feature = "geometry")]
pub mod geometry;

use iced_debug as debug;
pub use iced_graphics as graphics;
pub use iced_graphics::core;

pub use layer::Layer;
pub use primitive::Primitive;
pub use settings::Settings;

#[cfg(feature = "geometry")]
pub use geometry::Geometry;

use crate::core::renderer;
use crate::core::{
    Background, Color, Font, Pixels, Point, Rectangle, Size, Transformation,
};
use crate::engine::Engine;
use crate::graphics::Viewport;
use crate::graphics::compositor;
use crate::graphics::text::{Editor, Paragraph};

/// A [`tiny-skia`] graphics renderer for [`iced`].
///
/// [`tiny-skia`]: https://github.com/RazrFalcon/tiny-skia
/// [`iced`]: https://github.com/iced-rs/iced
#[derive(Debug)]
pub struct Renderer {
    default_font: Font,
    default_text_size: Pixels,
    layers: layer::Stack,
    engine: Engine, // TODO: Shared engine
    // M&P: the stretch the layers opened now take (`with_stretch`), and the
    // picture they are drawn onto.
    stretch: Option<stretch::Stretch>,
    scratch: stretch::Scratch,
    // M&P: the sheet the layers opened now go onto (`with_sheet`), and the
    // sheets asked for this frame, in the order asked.
    sheet: Option<u32>,
    sheets: Vec<sheet::Ask>,
}

impl Renderer {
    pub fn new(default_font: Font, default_text_size: Pixels) -> Self {
        Self {
            default_font,
            default_text_size,
            layers: layer::Stack::new(),
            engine: Engine::new(),
            stretch: None,
            scratch: stretch::Scratch::default(),
            sheet: None,
            sheets: Vec::new(),
        }
    }

    pub fn layers(&mut self) -> &[Layer] {
        self.layers.flush();
        self.layers.as_slice()
    }

    pub fn draw(
        &mut self,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        viewport: &Viewport,
        damage: &[Rectangle],
        background_color: Color,
    ) {
        let scale_factor = viewport.scale_factor();
        let mut stretched = false;

        self.layers.flush();

        for &damage_bounds in damage {
            let damage_bounds = damage_bounds * scale_factor;

            let path = tiny_skia::PathBuilder::from_rect(
                tiny_skia::Rect::from_xywh(
                    damage_bounds.x,
                    damage_bounds.y,
                    damage_bounds.width,
                    damage_bounds.height,
                )
                .expect("Create damage rectangle"),
            );

            pixels.fill_path(
                &path,
                &tiny_skia::Paint {
                    shader: tiny_skia::Shader::SolidColor(engine::into_color(
                        background_color,
                    )),
                    anti_alias: false,
                    blend_mode: tiny_skia::BlendMode::Source,
                    ..Default::default()
                },
                tiny_skia::FillRule::default(),
                tiny_skia::Transform::identity(),
                None,
            );

            let layers = self.layers.as_slice();
            let mut index = 0;

            while index < layers.len() {
                let layer = &layers[index];

                // M&P: a sheet's layers go onto its own picture (`with_sheet`).
                if layer.sheet.is_some() {
                    index += 1;
                    continue;
                }

                // M&P: the layers drawn inside one `with_stretch` go through
                // its scratch picture together.
                if let Some(stretch) = layer.stretch {
                    let group = layers[index..]
                        .iter()
                        .take_while(|layer| layer.stretch == Some(stretch))
                        .count();

                    self.scratch.draw(
                        &mut self.engine,
                        &layers[index..index + group],
                        stretch,
                        scale_factor,
                        pixels,
                        damage_bounds,
                    );
                    stretched = true;
                    index += group;
                    continue;
                }

                index += 1;

                let Some(layer_bounds) =
                    damage_bounds.intersection(&(layer.bounds * scale_factor))
                else {
                    continue;
                };

                engine::adjust_clip_mask(clip_mask, layer_bounds);

                draw_layer(
                    &mut self.engine,
                    layer,
                    Transformation::scale(scale_factor),
                    pixels,
                    clip_mask,
                    layer_bounds,
                );
            }
        }

        // M&P: the scratch picture is kept only while something is stretched.
        if !stretched {
            self.scratch = stretch::Scratch::default();
        }

        self.engine.trim();
    }

    /// M&P: draws what `draw` draws onto a scratch picture of `bounds`, then onto
    /// the window through `matrix` (`[m00, m01, m11]` of a symmetric 2 x 2) about
    /// `centre`, smoothed (bilinear), at `alpha` (0 to 1). Caelestia's jelly
    /// (`BlobRect::updatePhysics`) stretches a moving menu's insides this way, and
    /// its dashboard fades them with its slide. The identity at full strength
    /// draws straight, so it is sharp at rest; the identity faded is laid down
    /// unsmoothed, as sharp; either way `bounds` clips; at 0 nothing is drawn. A
    /// stretch inside a stretch is a plain layer (the outer one moves it).
    pub fn with_stretch(
        &mut self,
        bounds: Rectangle,
        centre: Point,
        matrix: [f32; 3],
        alpha: f32,
        draw: impl FnOnce(&mut Self),
    ) {
        use crate::core::Renderer as _;

        // tiny-skia takes only 0 to 1 (and a NaN is nothing).
        let alpha = if alpha.is_nan() { 0.0 } else { alpha.clamp(0.0, 1.0) };

        if alpha <= 0.0 {
            return;
        }

        if self.stretch.is_some()
            || (matrix == stretch::IDENTITY && alpha >= 1.0)
        {
            self.with_layer(bounds, draw);
            return;
        }

        let transformation = self.layers.transformation();

        self.stretch = Some(stretch::Stretch {
            bounds: bounds * transformation,
            centre: centre * transformation,
            matrix,
            alpha,
        });
        self.with_layer(bounds, draw);
        self.stretch = None;
    }

    /// M&P: what `draw` draws onto a picture of its own, `bounds` big, which
    /// niri shows above the window (`sheet.rs`): its part `from` (the
    /// window's dots, whole, inside `bounds`) at `to` (whole dots), stretched
    /// to fit, or kept painted but unseen (`None`). Painted again only where
    /// what is drawn inside changes, so moving it costs nothing here. `id`
    /// tells a window's sheets apart; they lie in the order drawn, each over
    /// the window and the ones before it. Not in `screenshot`.
    pub fn with_sheet(
        &mut self,
        id: u32,
        bounds: Rectangle,
        place: Option<(Rectangle, Rectangle)>,
        draw: impl FnOnce(&mut Self),
    ) {
        use crate::core::Renderer as _;

        let t = self.layers.transformation();

        self.sheets.push(sheet::Ask {
            id,
            kind: sheet::Kind::Painted {
                bounds: bounds * t,
                place: place.map(|(from, to)| (from * t, to * t)),
            },
        });
        let outer = self.sheet.replace(id);
        self.with_layer(bounds, draw);
        self.sheet = outer;
    }

    /// M&P: a sheet (`with_sheet`) of one `colour` over `to` (whole dots):
    /// niri stretches one dot, so a big flat area costs nothing to move.
    pub fn fill_sheet(&mut self, id: u32, to: Rectangle, colour: Color) {
        let t = self.layers.transformation();

        self.sheets.push(sheet::Ask {
            id,
            kind: sheet::Kind::Colour { to: to * t, colour },
        });
    }

    pub(crate) fn sheets(&self) -> &[sheet::Ask] {
        &self.sheets
    }

    /// M&P: the layers drawn inside `with_sheet(id, ..)` onto its picture,
    /// within `damage` (the window's dots); `origin` is where the picture's
    /// top left lies on the window, in its dots.
    pub(crate) fn draw_sheet(
        &mut self,
        id: u32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        origin: Point,
        damage: Rectangle,
        scale_factor: f32,
    ) {
        let base = Transformation::translate(-origin.x, -origin.y)
            * Transformation::scale(scale_factor);
        let area = damage * base;

        if let Some(rect) =
            tiny_skia::Rect::from_xywh(area.x, area.y, area.width, area.height)
        {
            pixels.fill_rect(
                rect,
                &tiny_skia::Paint {
                    shader: tiny_skia::Shader::SolidColor(
                        tiny_skia::Color::TRANSPARENT,
                    ),
                    anti_alias: false,
                    blend_mode: tiny_skia::BlendMode::Source,
                    ..Default::default()
                },
                tiny_skia::Transform::identity(),
                None,
            );
        }

        for layer in self.layers.as_slice() {
            if layer.sheet != Some(id) {
                continue;
            }

            let Some(layer_bounds) = (layer.bounds * base).intersection(&area)
            else {
                continue;
            };

            engine::adjust_clip_mask(clip_mask, layer_bounds);
            draw_layer(
                &mut self.engine,
                layer,
                base,
                pixels,
                clip_mask,
                layer_bounds,
            );
        }
    }

    /// M&P: a picture worked out dot by dot, drawn as is (no cache, no
    /// smoothing) with its top left on the nearest whole dot to `bounds`'s.
    /// `data` is premultiplied `0xAARRGGBB` (the window's own order), `width`
    /// dots a row. Within a layer it is drawn first, under its boxes.
    pub fn draw_pixels(
        &mut self,
        bounds: Rectangle,
        width: u32,
        data: std::sync::Arc<[u32]>,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_dots(bounds, width, data, transformation);
    }
}

/// One layer's contents onto `pixels`, `base` taking them to its dots.
fn draw_layer(
    engine: &mut Engine,
    layer: &Layer,
    base: Transformation,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: &mut tiny_skia::Mask,
    layer_bounds: Rectangle,
) {
    for dots in &layer.dots {
        engine::draw_dots(dots, base, pixels, clip_mask, layer_bounds);
    }

    if !layer.quads.is_empty() {
        let render_span = debug::render(debug::Primitive::Quad);
        for (quad, background) in &layer.quads {
            engine.draw_quad(
                quad,
                background,
                base,
                pixels,
                clip_mask,
                layer_bounds,
            );
        }
        render_span.finish();
    }

    if !layer.primitives.is_empty() {
        let render_span = debug::render(debug::Primitive::Triangle);

        for group in &layer.primitives {
            let Some(group_bounds) =
                (group.clip_bounds() * base).intersection(&layer_bounds)
            else {
                continue;
            };

            engine::adjust_clip_mask(clip_mask, group_bounds);

            for primitive in group.as_slice() {
                engine.draw_primitive(
                    primitive,
                    base * group.transformation(),
                    pixels,
                    clip_mask,
                    group_bounds,
                );
            }

            engine::adjust_clip_mask(clip_mask, layer_bounds);
        }

        render_span.finish();
    }

    if !layer.images.is_empty() {
        let render_span = debug::render(debug::Primitive::Image);

        for image in &layer.images {
            engine.draw_image(image, base, pixels, clip_mask, layer_bounds);
        }

        render_span.finish();
    }

    if !layer.text.is_empty() {
        let render_span = debug::render(debug::Primitive::Image);

        for group in &layer.text {
            for text in group.as_slice() {
                engine.draw_text(
                    text,
                    base * group.transformation(),
                    pixels,
                    clip_mask,
                    layer_bounds,
                );
            }
        }

        render_span.finish();
    }
}

impl core::Renderer for Renderer {
    fn start_layer(&mut self, bounds: Rectangle) {
        self.layers.push_clip(bounds);
        // M&P: a layer opened inside `with_stretch` is stretched with it.
        self.layers.current_mut().0.stretch = self.stretch;
        self.layers.current_mut().0.sheet = self.sheet;
    }

    fn end_layer(&mut self) {
        self.layers.pop_clip();
    }

    fn start_transformation(&mut self, transformation: Transformation) {
        self.layers.push_transformation(transformation);
    }

    fn end_transformation(&mut self) {
        self.layers.pop_transformation();
    }

    fn fill_quad(
        &mut self,
        quad: renderer::Quad,
        background: impl Into<Background>,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_quad(quad, background.into(), transformation);
    }

    fn reset(&mut self, new_bounds: Rectangle) {
        self.layers.reset(new_bounds);
        self.sheets.clear();
    }

    fn allocate_image(
        &mut self,
        _handle: &core::image::Handle,
        callback: impl FnOnce(Result<core::image::Allocation, core::image::Error>)
        + Send
        + 'static,
    ) {
        #[cfg(feature = "image")]
        #[allow(unsafe_code)]
        // TODO: Concurrency
        callback(self.engine.raster_pipeline.load(_handle));

        #[cfg(not(feature = "image"))]
        callback(Err(core::image::Error::Unsupported));
    }
}

impl core::text::Renderer for Renderer {
    type Font = Font;
    type Paragraph = Paragraph;
    type Editor = Editor;

    const ICON_FONT: Font = Font::with_name("Iced-Icons");
    const CHECKMARK_ICON: char = '\u{f00c}';
    const ARROW_DOWN_ICON: char = '\u{e800}';
    const ICED_LOGO: char = '\u{e801}';
    const SCROLL_UP_ICON: char = '\u{e802}';
    const SCROLL_DOWN_ICON: char = '\u{e803}';
    const SCROLL_LEFT_ICON: char = '\u{e804}';
    const SCROLL_RIGHT_ICON: char = '\u{e805}';

    fn default_font(&self) -> Self::Font {
        self.default_font
    }

    fn default_size(&self) -> Pixels {
        self.default_text_size
    }

    fn fill_paragraph(
        &mut self,
        text: &Self::Paragraph,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();

        layer.draw_paragraph(
            text,
            position,
            color,
            clip_bounds,
            transformation,
        );
    }

    fn fill_editor(
        &mut self,
        editor: &Self::Editor,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_editor(editor, position, color, clip_bounds, transformation);
    }

    fn fill_text(
        &mut self,
        text: core::Text,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_text(text, position, color, clip_bounds, transformation);
    }
}

impl graphics::text::Renderer for Renderer {
    fn fill_raw(&mut self, raw: graphics::text::Raw) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_text_raw(raw, transformation);
    }
}

#[cfg(feature = "geometry")]
impl graphics::geometry::Renderer for Renderer {
    type Geometry = Geometry;
    type Frame = geometry::Frame;

    fn new_frame(&self, bounds: Rectangle) -> Self::Frame {
        geometry::Frame::new(bounds)
    }

    fn draw_geometry(&mut self, geometry: Self::Geometry) {
        let (layer, transformation) = self.layers.current_mut();

        match geometry {
            Geometry::Live {
                primitives,
                images,
                text,
                clip_bounds,
            } => {
                layer.draw_primitive_group(
                    primitives,
                    clip_bounds,
                    transformation,
                );

                for image in images {
                    layer.draw_image(image, transformation);
                }

                layer.draw_text_group(text, clip_bounds, transformation);
            }
            Geometry::Cache(cache) => {
                layer.draw_primitive_cache(
                    cache.primitives,
                    cache.clip_bounds,
                    transformation,
                );

                for image in cache.images.iter() {
                    layer.draw_image(image.clone(), transformation);
                }

                layer.draw_text_cache(
                    cache.text,
                    cache.clip_bounds,
                    transformation,
                );
            }
        }
    }
}

impl graphics::mesh::Renderer for Renderer {
    fn draw_mesh(&mut self, _mesh: graphics::Mesh) {
        log::warn!("iced_tiny_skia does not support drawing meshes");
    }

    fn draw_mesh_cache(&mut self, _cache: iced_graphics::mesh::Cache) {
        log::warn!("iced_tiny_skia does not support drawing meshes");
    }
}

#[cfg(feature = "image")]
impl core::image::Renderer for Renderer {
    type Handle = core::image::Handle;

    fn load_image(
        &self,
        handle: &Self::Handle,
    ) -> Result<core::image::Allocation, core::image::Error> {
        self.engine.raster_pipeline.load(handle)
    }

    fn measure_image(
        &self,
        handle: &Self::Handle,
    ) -> Option<crate::core::Size<u32>> {
        self.engine.raster_pipeline.dimensions(handle)
    }

    fn draw_image(
        &mut self,
        image: core::Image,
        bounds: Rectangle,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_raster(image, bounds, clip_bounds, transformation);
    }
}

#[cfg(feature = "svg")]
impl core::svg::Renderer for Renderer {
    fn measure_svg(
        &self,
        handle: &core::svg::Handle,
    ) -> crate::core::Size<u32> {
        self.engine.vector_pipeline.viewport_dimensions(handle)
    }

    fn draw_svg(
        &mut self,
        svg: core::Svg,
        bounds: Rectangle,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_svg(svg, bounds, clip_bounds, transformation);
    }
}

impl compositor::Default for Renderer {
    type Compositor = window::Compositor;
}

impl renderer::Headless for Renderer {
    async fn new(
        default_font: Font,
        default_text_size: Pixels,
        backend: Option<&str>,
    ) -> Option<Self> {
        if backend.is_some_and(|backend| {
            !["tiny-skia", "tiny_skia"].contains(&backend)
        }) {
            return None;
        }

        Some(Self::new(default_font, default_text_size))
    }

    fn name(&self) -> String {
        "tiny-skia".to_owned()
    }

    fn screenshot(
        &mut self,
        size: Size<u32>,
        scale_factor: f32,
        background_color: Color,
    ) -> Vec<u8> {
        let viewport = Viewport::with_physical_size(size, scale_factor);

        window::compositor::screenshot(self, &viewport, background_color)
    }
}
