use crate::core::alignment;
use crate::core::text::{Alignment, Shaping};
use crate::core::{Color, Font, Pixels, Point, Rectangle, Transformation};
use crate::graphics::text::cache::{self, Cache};
use crate::graphics::text::editor;
use crate::graphics::text::font_system;
use crate::graphics::text::paragraph;

use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    glyph_cache: GlyphCache,
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Pipeline {
            glyph_cache: GlyphCache::new(),
            cache: RefCell::new(Cache::new()),
        }
    }

    // TODO: Shared engine
    #[allow(dead_code)]
    pub fn load_font(&mut self, bytes: Cow<'static, [u8]>) {
        font_system()
            .write()
            .expect("Write font system")
            .load_font(bytes);

        self.cache = RefCell::new(Cache::new());
    }

    pub fn draw_paragraph(
        &mut self,
        paragraph: &paragraph::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip: Option<(&tiny_skia::Mask, Rectangle)>,
        transformation: Transformation,
    ) {
        let Some(paragraph) = paragraph.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            paragraph.buffer(),
            position,
            color,
            pixels,
            clip,
            transformation,
        );
    }

    pub fn draw_editor(
        &mut self,
        editor: &editor::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip: Option<(&tiny_skia::Mask, Rectangle)>,
        transformation: Transformation,
    ) {
        let Some(editor) = editor.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            editor.buffer(),
            position,
            color,
            pixels,
            clip,
            transformation,
        );
    }

    pub fn draw_cached(
        &mut self,
        content: &str,
        bounds: Rectangle,
        color: Color,
        size: Pixels,
        line_height: Pixels,
        font: Font,
        align_x: Alignment,
        align_y: alignment::Vertical,
        shaping: Shaping,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        clip_bounds: Rectangle,
        transformation: Transformation,
    ) {
        let line_height = f32::from(line_height);

        let mut font_system = font_system().write().expect("Write font system");
        let font_system = font_system.raw();

        let key = cache::Key {
            bounds: bounds.size(),
            content,
            font,
            size: size.into(),
            line_height,
            shaping,
            align_x,
        };

        let (_, entry) = self.cache.get_mut().allocate(font_system, key);

        let width = entry.min_bounds.width;
        let height = entry.min_bounds.height;

        let x = match align_x {
            Alignment::Default | Alignment::Left | Alignment::Justified => {
                bounds.x
            }
            Alignment::Center => bounds.x - width / 2.0,
            Alignment::Right => bounds.x - width,
        };

        let y = match align_y {
            alignment::Vertical::Top => bounds.y,
            alignment::Vertical::Center => bounds.y - height / 2.0,
            alignment::Vertical::Bottom => bounds.y - height,
        };

        // M&P: `clip_bounds` is the layer's clip cut to the text's own; as a
        // paragraph, only a text reaching past it takes the mask, set to it here.
        let placed = Rectangle::new(Point::new(x, y), entry.min_bounds)
            * transformation;

        if !clip_bounds.intersects(&placed) {
            return;
        }

        let clip = if placed.is_within(&clip_bounds) {
            None
        } else {
            crate::engine::adjust_clip_mask(clip_mask, clip_bounds);
            Some((&*clip_mask, clip_bounds))
        };

        draw(
            font_system,
            &mut self.glyph_cache,
            &entry.buffer,
            Point::new(x, y),
            color,
            pixels,
            clip,
            transformation,
        );
    }

    pub fn draw_raw(
        &mut self,
        buffer: &cosmic_text::Buffer,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip: Option<(&tiny_skia::Mask, Rectangle)>,
        transformation: Transformation,
    ) {
        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            buffer,
            position,
            color,
            pixels,
            clip,
            transformation,
        );
    }

    pub fn trim_cache(&mut self) {
        self.cache.get_mut().trim();
        self.glyph_cache.trim();
    }
}

fn draw(
    font_system: &mut cosmic_text::FontSystem,
    glyph_cache: &mut GlyphCache,
    buffer: &cosmic_text::Buffer,
    position: Point,
    color: Color,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip: Option<(&tiny_skia::Mask, Rectangle)>,
    transformation: Transformation,
) {
    let position = position * transformation;
    let scale = transformation.scale_factor();

    // M&P: under a mask, only the letters that reach the patch it lets
    // through (out to whole dots: the mask's edge dots let a part through);
    // the rest leave every dot as it is. A scroll bar fading in at a page's
    // edge (8 dots wide) drew all its text again, ~3 ms a picture on the
    // big screen (2026-11-29).
    let (clip_mask, cut) = match clip {
        Some((mask, cut)) => (
            Some(mask),
            Some((
                cut.x.floor(),
                cut.y.floor(),
                (cut.x + cut.width).ceil(),
                (cut.y + cut.height).ceil(),
            )),
        ),
        None => (None, None),
    };

    let mut swash = cosmic_text::SwashCache::new();

    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical_glyph = glyph.physical(
                (position.x, position.y),
                scale,
            );

            if let Some((buffer, placement)) = glyph_cache.allocate(
                physical_glyph.cache_key,
                glyph.color_opt.map(from_color).unwrap_or(color),
                font_system,
                &mut swash,
            ) {
                let x = physical_glyph.x + placement.left;
                let y = physical_glyph.y - placement.top
                    + (run.line_y * scale).round() as i32;
                if let Some((left, top, right, bottom)) = cut
                    && (x as f32 >= right
                        || y as f32 >= bottom
                        || (x + placement.width as i32) as f32 <= left
                        || (y + placement.height as i32) as f32 <= top)
                {
                    continue;
                }

                let pixmap = tiny_skia::PixmapRef::from_bytes(
                    buffer,
                    placement.width,
                    placement.height,
                )
                .expect("Create glyph pixel map");

                let opacity = color.a
                    * glyph
                        .color_opt
                        .map(|c| c.a() as f32 / 255.0)
                        .unwrap_or(1.0);

                pixels.draw_pixmap(
                    x,
                    y,
                    pixmap,
                    &tiny_skia::PixmapPaint {
                        opacity,
                        ..tiny_skia::PixmapPaint::default()
                    },
                    tiny_skia::Transform::identity(),
                    clip_mask,
                );
            }
        }
    }
}

fn from_color(color: cosmic_text::Color) -> Color {
    let [r, g, b, a] = color.as_rgba();

    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}

#[derive(Debug, Clone, Default)]
struct GlyphCache {
    entries: FxHashMap<
        (cosmic_text::CacheKey, [u8; 3]),
        (Vec<u32>, cosmic_text::Placement),
    >,
    recently_used: FxHashSet<(cosmic_text::CacheKey, [u8; 3])>,
    trim_count: usize,
}

impl GlyphCache {
    const TRIM_INTERVAL: usize = 300;
    const CAPACITY_LIMIT: usize = 16 * 1024;

    fn new() -> Self {
        GlyphCache::default()
    }

    fn allocate(
        &mut self,
        cache_key: cosmic_text::CacheKey,
        color: Color,
        font_system: &mut cosmic_text::FontSystem,
        swash: &mut cosmic_text::SwashCache,
    ) -> Option<(&[u8], cosmic_text::Placement)> {
        let [r, g, b, _a] = color.into_rgba8();
        let key = (cache_key, [r, g, b]);

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(key) {
            // TODO: Outline support
            let image = swash.get_image_uncached(font_system, cache_key)?;

            let glyph_size = image.placement.width as usize
                * image.placement.height as usize;

            if glyph_size == 0 {
                return None;
            }

            let mut buffer = vec![0u32; glyph_size];

            match image.content {
                cosmic_text::SwashContent::Mask => {
                    let mut i = 0;
                    // M&P: the edge greys corrected (`edge`, below).
                    let edge = edge::for_colour(r, g, b);

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            buffer[i] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    b,
                                    g,
                                    r,
                                    edge[image.data[i] as usize],
                                )
                                .premultiply(),
                            );

                            i += 1;
                        }
                    }
                }
                cosmic_text::SwashContent::Color => {
                    let mut i = 0;

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            // TODO: Blend alpha
                            buffer[i >> 2] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    image.data[i + 2],
                                    image.data[i + 1],
                                    image.data[i],
                                    image.data[i + 3],
                                )
                                .premultiply(),
                            );

                            i += 4;
                        }
                    }
                }
                cosmic_text::SwashContent::SubpixelMask => {
                    // TODO
                }
            }

            let _ = entry.insert((buffer, image.placement));
        }

        let _ = self.recently_used.insert(key);

        self.entries.get(&key).map(|(buffer, placement)| {
            (bytemuck::cast_slice(buffer.as_slice()), *placement)
        })
    }

    pub fn trim(&mut self) {
        if self.trim_count > Self::TRIM_INTERVAL
            || self.recently_used.len() >= Self::CAPACITY_LIMIT
        {
            self.entries
                .retain(|key, _| self.recently_used.contains(key));

            self.recently_used.clear();

            self.entries.shrink_to(Self::CAPACITY_LIMIT);
            self.recently_used.shrink_to(Self::CAPACITY_LIMIT);

            self.trim_count = 0;
        } else {
            self.trim_count += 1;
        }
    }
}

/// M&P: a letter's edge greys corrected as Skia corrects them (`SkMaskGamma`,
/// `src/core/SkMaskGamma.cpp`, read 2026-12-11): its coverage mixed in linear light
/// against the colour opposite the text's, then turned back into the plain mix the
/// painter does. Skia's own defaults (`SkTypes.h`: the sRGB curve, contrast 0.5);
/// on light text over dark they draw as Chromium's Mac setting (contrast has no
/// effect there), which copies the Mac's own text. The plain mix drew light letters
/// on dark thin and fuzzy at our screens' 92 and 109 dots an inch (his MacBook
/// beside them, 2026-12-11). One table per grey level (Skia's 3 bits for grey
/// letters), made once; the glyph cache keys on the colour, so each letter shape
/// runs through it once, never per picture.
mod edge {
    use std::sync::OnceLock;

    const CONTRAST: f32 = 0.5;
    const LEVELS: usize = 8;

    fn to_linear(v: f32) -> f32 {
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    }

    fn from_linear(v: f32) -> f32 {
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    }

    /// Skia's `build_power_table` for text of grey `src` (0 to 1).
    fn table(src: f32) -> [u8; 256] {
        let dst = 1.0 - src;
        let (lin_src, lin_dst) = (to_linear(src), to_linear(dst));
        let contrast = CONTRAST * lin_dst;
        std::array::from_fn(|i| {
            let raw = i as f32 / 255.0;
            let a = raw + (1.0 - raw) * contrast * raw;
            let out = if (src - dst).abs() < 1.0 / 256.0 {
                a
            } else {
                (from_linear(lin_src * a + (1.0 - a) * lin_dst) - dst) / (src - dst)
            };
            (out * 255.0).round().clamp(0.0, 255.0) as u8
        })
    }

    /// Skia's `sk_t_scale255<3>`: a 3-bit level back to 0 to 255.
    fn level_grey(level: usize) -> f32 {
        let l = level as u32;
        ((l << 5) | (l << 2) | (l >> 1)) as f32 / 255.0
    }

    /// The table for letters drawn in `r g b`: Skia's `SkComputeLuminance` grey, its top 3 bits.
    pub(super) fn for_colour(r: u8, g: u8, b: u8) -> &'static [u8; 256] {
        static TABLES: OnceLock<[[u8; 256]; LEVELS]> = OnceLock::new();
        let tables = TABLES.get_or_init(|| std::array::from_fn(|l| table(level_grey(l))));
        let grey = (u32::from(r) * 54 + u32::from(g) * 183 + u32::from(b) * 19) >> 8;
        &tables[(grey >> 5) as usize]
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn edges_keep_their_ends_and_order_and_lean_the_right_way() {
            for level in 0..LEVELS {
                let t = table(level_grey(level));
                assert_eq!((t[0], t[255]), (0, 255), "level {level}");
                assert!(t.windows(2).all(|w| w[0] <= w[1]), "level {level}: rising");
            }
            // Light letters on dark get fuller edges, dark letters on light thinner ones.
            assert!(for_colour(255, 255, 255)[128] > 128);
            assert!(for_colour(0, 0, 0)[128] < 128);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_cut_to_the_patch_paint_as_all_of_them_did() {
        use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/mp-ui/fonts/out/SF-Pro-Text-Regular.otf")).expect("SF Pro: run crates/mp-ui/fonts/fetch.sh"));
        let mut fs = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut buffer = Buffer::new(&mut fs, Metrics::new(16.0, 20.0));
        buffer.set_size(&mut fs, Some(180.0), None);
        let text = "Pages slide side by side; a patch at the edge repaints only the letters it reaches, and every dot stays.";
        buffer.set_text(&mut fs, text, &Attrs::new().family(Family::Name("SF Pro Text")), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fs, false);
        let r = |x, y, width, height| Rectangle { x, y, width, height };
        let all = r(-1e4, -1e4, 2e4, 2e4);
        let colour = Color::from_rgba(0.9, 0.8, 0.7, 0.9);
        let mut blank = tiny_skia::Pixmap::new(200, 120).unwrap();
        blank.fill(tiny_skia::Color::from_rgba8(40, 50, 60, 255));
        // The scroll bar's strip, a part-dot patch across lines, all, a part of one dot.
        for patch in [r(172.0, 0.0, 8.0, 120.0), r(10.3, 21.6, 40.2, 9.1), r(0.0, 0.0, 200.0, 120.0), r(90.4, 50.2, 0.5, 0.5)] {
            let mut mask = tiny_skia::Mask::new(200, 120).unwrap();
            crate::engine::adjust_clip_mask(&mut mask, patch);
            let (mut old, mut new) = (blank.clone(), blank.clone());
            draw(&mut fs, &mut GlyphCache::new(), &buffer, Point::new(3.0, 2.0), colour, &mut old.as_mut(), Some((&mask, all)), Transformation::IDENTITY);
            draw(&mut fs, &mut GlyphCache::new(), &buffer, Point::new(3.0, 2.0), colour, &mut new.as_mut(), Some((&mask, patch)), Transformation::IDENTITY);
            assert_eq!(old.data(), new.data(), "{patch:?}");
            if patch.width >= 200.0 {
                assert_ne!(old.data(), blank.data(), "the letters were drawn");
            }
        }
    }
}
