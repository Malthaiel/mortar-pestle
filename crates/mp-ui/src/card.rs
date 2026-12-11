//! A box (every app's groups, the strip's panels' sections: the music box's album, songs,
//! playing bar, wall and artist's page; the calendar's boxes): Apple's Group Box since
//! Apple Look (his picks 2026-12-09: Apple's look, its corner, its line, every box; the
//! Apple Sheet's `Views/Boxes/Group Box/Default`): the words' colour at Apple's quaternary
//! fill (3%) so it takes the tint of what it sits on, a 1 line inside at the same 3%,
//! corner `style::SECTION_CORNER` (Apple's 6), no shadow, `style::SECTION_GAP` apart.
//! Before: Search's flat `surface_container` card, corner 12, no line (Search Look step 4,
//! kept at Material Look step 13). Parts that paint by hand take it from `quad`; a part
//! that must match its colour solid, from `seen`.
//!
//! `notched`: a section with Caelestia's settings-window corner button (Left Panel Full
//! Size step 2, his pick 2026-11-26, frame 01 of the drawing page; `modules/nexus/Nexus.qml`
//! `windowBtnRect`): the panel's `frame` bites a notch out of the card's top right, a
//! button in it. Caelestia melts a blob into its border; ours is drawn the plain way (his
//! "plain own drawing over a reference's maths"): the notch in one path over the card, so
//! the card's edge meets it without a seam. Its sizes are Caelestia's own rule (2026-11-30,
//! his "smaller" and "not the same shape" twice; measured dot for dot beside its settings
//! window on one screen: notch 42 x 34, button 34, curves 12): its button rect is the
//! button with `padding.small` each side and `padding.small` down, `padding.extraSmall`
//! from the window's corner, whose border (`padding.medium`) is where its pages start; the
//! notch is that rect where it reaches into the card; its corner and both curves joining
//! the card `rounding.medium` (the blob group's `smoothing`: a circular smooth-min of two
//! square edges is a quarter circle that wide). Callers draw the picture `NOTCH_ICON`, Caelestia's icon box (the calendar:
//! Caelestia's own Material Symbols pictures, his ask 2026-11-30, the one spot not Boxicons).

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::border;
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Container, Stack, container};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

use iced::widget::canvas::Stroke;

use crate::colours::{Colours, apple};
use crate::style::{CORNER_MEDIUM, SECTION_CORNER, SPACE_50, SPACE_100, SPACE_150, STROKE};

/// `inside` (sized and padded by the caller) on the box.
/// The macOS 27 kit's `Group Box`: Fills - Opaque/Quaternary at 50% opacity, corner 12, no
/// line (Apple Look step 15, his pick 2026-12-11; macOS 15's 3% fill + 3% line, corner 6, before).
const BOX_OPACITY: f32 = 0.5;

pub fn section<'a, Message: 'a>(inside: Container<'a, Message>, c: &Colours) -> Container<'a, Message> {
    let (q, face) = quad(Rectangle::default(), 1.0, c);
    inside.style(move |_| container::Style { background: Some(face.into()), border: q.border, ..Default::default() })
}

/// The box at `bounds` as a painted quad and its face, both faded by `alpha`: for parts
/// that paint by hand (the strip's pop-up notices, the bar menu's card).
pub fn quad(bounds: Rectangle, alpha: f32, c: &Colours) -> (renderer::Quad, Color) {
    let grey = c.grey(apple::FILL_QUATERNARY * BOX_OPACITY).scale_alpha(alpha);
    (renderer::Quad { bounds, border: border::rounded(SECTION_CORNER), ..Default::default() }, grey)
}

/// The box's face as it shows on the frame (`surface`), solid: for a part that must match
/// it exactly over the box (a fade over a list's ends, a text box's label gap). Only true
/// for a box on the frame.
pub fn seen(c: &Colours) -> Color {
    crate::paint::mix(c.surface, c.on_surface, apple::FILL_QUATERNARY * BOX_OPACITY)
}

/// A window's page card (Search's settings panel, Apple Look step 4, his OK 2026-12-09:
/// the one shared page box, so no app draws its own shadow): Search's solid
/// `surface_container` face (the boxes' face till they took Apple's), corners
/// `PAGE_CORNER`, a 1 line of the words at `PAGE_EDGE` (Search's `CardEdge`) and Search's
/// soft shadow, black at `PAGE_SHADOW`, `PAGE_BLUR` soft, 1 down. Settings' page first;
/// Files', Notes' and the browser's page cards at their steps.
pub const PAGE_CORNER: f32 = 16.0;
pub const PAGE_EDGE: f32 = 0.08;
const PAGE_SHADOW: f32 = 0.07;
const PAGE_BLUR: f32 = 6.0;

/// `inside` (sized and padded by the caller) on the page card.
pub fn page<'a, Message: 'a>(inside: Container<'a, Message>, c: &Colours) -> Container<'a, Message> {
    let (ground, edge) = (c.surface_container, c.grey(PAGE_EDGE));
    let shadow = iced::Shadow { color: Color::BLACK.scale_alpha(PAGE_SHADOW), offset: Vector::new(0.0, 1.0), blur_radius: PAGE_BLUR };
    inside.style(move |_| container::Style { background: Some(ground.into()), border: border::rounded(PAGE_CORNER).width(1.0).color(edge), shadow, ..Default::default() })
}

/// The curves where the card's top and right sides turn into the notch, and its own.
const ROUND: f32 = CORNER_MEDIUM;
/// The picture in the notch: Caelestia's `font.icon.medium` (its glyph box, measured 24 on
/// its settings window, 2026-11-30).
pub const NOTCH_ICON: u32 = 24;
/// Caelestia's window border (`padding.medium`): where its card would start in from the
/// window's corner, which its button rect sits `SPACE_50` in from.
const BORDER: f32 = SPACE_150;

/// Caelestia's button rect round a button of `size` (from the card's top right corner):
/// the button with `SPACE_100` each side and `SPACE_100` down, `SPACE_50` in from the corner a
/// `BORDER` out from the card's.
fn rect(size: Size) -> Rectangle {
    let (w, h) = (size.width + 2.0 * SPACE_100, size.height + SPACE_100);
    Rectangle::new(Point::new(BORDER - SPACE_50 - w, SPACE_50 - BORDER), Size::new(w, h))
}

/// `inside` on the section's card (as `section`), `corner` in a notch at its top right
/// (a `press::picture`). What `inside` draws under the notch is hidden by it.
pub fn notched<'a, M: 'a>(inside: Container<'a, M>, corner: impl Into<Element<'a, M>>, c: &Colours) -> Element<'a, M> {
    let edge = quad(Rectangle::default(), 1.0, c).1;
    Stack::with_children([section(inside, c).into(), Element::new(Notch { corner: corner.into(), frame: c.surface, edge })]).into()
}

struct Notch<'a, M> {
    corner: Element<'a, M>,
    frame: Color,
    /// The box's line, carried round the notch.
    edge: Color,
}

/// The notch's own room (its curves aside) on a card at `b` round the button at `corner`:
/// the button's rect, cut at the card's top and right side.
fn bump(b: Rectangle, corner: Rectangle) -> Rectangle {
    let r = rect(corner.size());
    let (left, bottom) = (b.x + b.width + r.x, b.y + r.y + r.height);
    Rectangle::new(Point::new(left, b.y), Size::new(b.x + b.width - left, bottom - b.y))
}

impl<M> Widget<M, Theme, Renderer> for Notch<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.corner)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.corner));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        let corner = self.corner.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, size));
        // In the middle of its rect.
        let (c, r) = (corner.size(), rect(corner.size()));
        let at = Point::new((size.width + r.x + (r.width - c.width) / 2.0).round(), (r.y + (r.height - c.height) / 2.0).round());
        layout::Node::with_children(size, vec![corner.move_to(at)])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let corner = layout.children().next().expect("corner");
        self.corner.as_widget_mut().update(&mut tree.children[0], event, corner, cursor, renderer, clipboard, shell, viewport);
        // The notch is not the card's: a press on it reaches nothing under it.
        if matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_))) && !shell.is_event_captured() && cursor.is_over(bump(layout.bounds(), corner.bounds())) {
            shell.capture_event();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        let corner = layout.children().next().expect("corner");
        let notch = bump(b, corner.bounds());
        let (notch_w, notch_h) = (notch.width, notch.height);
        // In the frame's places: its left edge where the top's curve begins, 1 over the
        // card's top and past its right side (the frame's colour there already), so
        // nothing of the card's edge shows round the notch.
        let (w, h) = (notch_w + ROUND + 1.0, notch_h + ROUND + 1.0);
        let (right, top) = (w - 1.0, 1.0);
        let path = Path::new(|p| {
            p.move_to(Point::new(0.0, 0.0));
            p.line_to(Point::new(w, 0.0));
            p.line_to(Point::new(w, h));
            p.line_to(Point::new(right, h));
            // The card's right side curving in under the notch.
            p.arc_to(Point::new(right, top + notch_h), Point::new(right - notch_w, top + notch_h), ROUND);
            // The notch's own round corner (its button rect's `rounding.medium`).
            p.arc_to(Point::new(right - notch_w, top + notch_h), Point::new(right - notch_w, top), ROUND);
            // The card's top curving down into the notch.
            p.arc_to(Point::new(right - notch_w, top), Point::new(0.0, top), ROUND);
            p.close();
        });
        // The box's 1 line round the notch's curves, as its own runs inside its edge: the
        // same turns half a dot into the card (the card's curves 0.5 tighter, the notch's
        // own 0.5 wider), from where the right side leaves its straight line to where the
        // top's starts again, so it meets the box's line on the same dots.
        let line = Path::new(|p| {
            let (x, y) = (right - notch_w - 0.5, top + notch_h + 0.5);
            p.move_to(Point::new(right - 0.5, h));
            p.arc_to(Point::new(right - 0.5, y), Point::new(x, y), ROUND - 0.5);
            p.arc_to(Point::new(x, y), Point::new(x, top + 0.5), ROUND + 0.5);
            p.arc_to(Point::new(x, top + 0.5), Point::new(0.0, top + 0.5), ROUND - 0.5);
            p.line_to(Point::new(0.0, top + 0.5));
        });
        let mut frame = Frame::new(renderer, Size::new(w, h));
        frame.fill(&path, self.frame);
        frame.stroke(&line, Stroke::default().with_color(self.edge).with_width(STROKE));
        renderer.with_translation(Vector::new(b.x + b.width - right, b.y - top), |renderer| renderer.draw_geometry(frame.into_geometry()));
        self.corner.as_widget().draw(&tree.children[0], renderer, theme, style, corner, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let corner = layout.children().next().expect("corner");
        let on = self.corner.as_widget().mouse_interaction(&tree.children[0], corner, cursor, viewport, renderer);
        // Over the notch the card under it is not pointed at (iced's `Stack` lifts the
        // pointer off a lower layer when an upper one answers).
        if on == mouse::Interaction::None && cursor.is_over(bump(layout.bounds(), corner.bounds())) { mouse::Interaction::Idle } else { on }
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let corner = layout.children().next().expect("corner");
        self.corner.as_widget_mut().operate(&mut tree.children[0], corner, renderer, operation);
    }
}
