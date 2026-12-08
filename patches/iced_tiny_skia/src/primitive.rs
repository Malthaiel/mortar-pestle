use crate::core::Rectangle;

#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// A path filled with some paint.
    Fill {
        /// The path to fill.
        path: tiny_skia::Path,
        /// The paint to use.
        paint: tiny_skia::Paint<'static>,
        /// The fill rule to follow.
        rule: tiny_skia::FillRule,
    },
    /// A path stroked with some paint.
    Stroke {
        /// The path to stroke.
        path: tiny_skia::Path,
        /// The paint to use.
        paint: tiny_skia::Paint<'static>,
        /// The stroke settings.
        stroke: tiny_skia::Stroke,
    },
}

impl Primitive {
    /// Returns the visible bounds of the [`Primitive`].
    ///
    /// M&P: what it paints, not its path: a stroke reaches half its width past the path
    /// (a miter join further), and smoothing touches 1 more pixel round either. The
    /// path's bounds alone left the outer half of a moving thick line on screen as a
    /// trail where it had been (the File Explorer's watch face, filmed 2026-12-08).
    pub fn visible_bounds(&self) -> Rectangle {
        let (bounds, reach) = match self {
            Primitive::Fill { path, .. } => (path.bounds(), 1.0),
            Primitive::Stroke { path, stroke, .. } => {
                let join = if stroke.line_join == tiny_skia::LineJoin::Miter {
                    stroke.miter_limit.max(1.0)
                } else {
                    1.0
                };
                (path.bounds(), stroke.width / 2.0 * join + 1.0)
            }
        };

        Rectangle {
            x: bounds.x(),
            y: bounds.y(),
            width: bounds.width(),
            height: bounds.height(),
        }
        .expand(reach)
    }
}
