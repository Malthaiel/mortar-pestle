//! A box's inside sliding open and shut (M&P Notes plan, step 1 piece C; his pick
//! 2026-11-24, "Slide like Obsidian"): the inside laid out at its whole height, the box
//! as tall as `open` of it (0 shut, 1 open), the rest cut off, as Obsidian grows a
//! callout's content from nothing (`min-height` 0 to its height, `overflow-y: clip`).
//! Its times and curves are Obsidian's (`sge` / `lge` in its 1.15.1 `app.js`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme};
use crate::motion::Motion;

/// Obsidian's open (100 ms, `cubic-bezier(.3, .2, .5, 1)`) and shut (its `z$` 100 ms,
/// `cubic-bezier(.02, .01, .47, 1)`).
pub const OPEN: Motion = Motion::new(100, [0.3, 0.2, 0.5, 1.0]);
pub const SHUT: Motion = Motion::new(100, [0.02, 0.01, 0.47, 1.0]);

pub struct Reveal<'a, Message> {
    content: Element<'a, Message>,
    open: f32,
}

pub fn reveal<'a, Message>(content: impl Into<Element<'a, Message>>, open: f32) -> Reveal<'a, Message> {
    Reveal { content: content.into(), open: open.clamp(0.0, 1.0) }
}

impl<Message> Widget<Message, Theme, Renderer> for Reveal<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.content.as_widget().size().width, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // The inside at its whole height, whatever room the box has.
        let whole = layout::Limits::new(Size::new(limits.min().width, 0.0), Size::new(limits.max().width, f32::INFINITY));
        let inside = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &whole);
        let size = inside.size();
        layout::Node::with_children(Size::new(size.width, (size.height * self.open).round()), vec![inside])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        // Nothing half shown takes a press.
        if self.open >= 1.0
            && let Some(inside) = layout.children().next()
        {
            self.content.as_widget_mut().update(&mut tree.children[0], event, inside, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let (Some(inside), bounds) = (layout.children().next(), layout.bounds()) else { return };
        if bounds.height <= 0.0 {
            return;
        }
        let Some(seen) = bounds.intersection(viewport) else { return };
        renderer.with_layer(seen, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, inside, cursor, &seen));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        match layout.children().next() {
            Some(inside) if self.open >= 1.0 => self.content.as_widget().mouse_interaction(&tree.children[0], inside, cursor, viewport, renderer),
            _ => mouse::Interaction::None,
        }
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(inside) = layout.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], inside, renderer, operation);
        }
    }
}

impl<'a, Message: 'a> From<Reveal<'a, Message>> for Element<'a, Message> {
    fn from(r: Reveal<'a, Message>) -> Self {
        Element::new(r)
    }
}
