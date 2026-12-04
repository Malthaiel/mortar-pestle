//! A box that glides its height to what it holds, cut to it on the way: Caelestia's
//! `Behavior on implicitHeight` with `clip: true` (caelestia-dots/shell @0e6da61
//! `modules/utilities/cards/RecordingList.qml`, its `Anim {}`: DefaultSpatial,
//! `motion::SPATIAL`). The recorder's lists glide open and shut so (Right Panel Split
//! step 2, his OK 2026-11-26: "Add the new part"), and the boxes under them move with
//! them. `open` false glides it to nothing, what it holds still drawn, cut, on the way.
//! Its first layout lands at once: a panel opened with a list shown shows it. Only the
//! part shown hears the pointer.
//!
//! Material (Material Look step 17, checked 2026-12-03): `motion::SPATIAL` is the spring
//! Material sizes its own panes on (Compose `PaneMotionDefaults.SizeAnimationSpec`, 0.8 /
//! 380, androidx @4c92ebf). Compose's bare `animateContentSize` takes a no-bounce 400
//! instead: a foundation default, not Material's; not copied.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, window};

use crate::motion::{self, Tween};

pub struct Grow<'a, M> {
    content: Element<'a, M>,
    open: bool,
}

/// `content`, as tall as it is while `open`, gliding there and back.
pub fn grow<'a, M>(content: impl Into<Element<'a, M>>, open: bool) -> Grow<'a, M> {
    Grow { content: content.into(), open }
}

/// The height shown now, aimed at `to`: there at once the first time, gliding after.
fn aim(h: &mut Option<Tween>, to: f32, now: Instant) -> f32 {
    let t = h.get_or_insert_with(|| Tween::new(to, motion::SPATIAL));
    t.go(to, now);
    t.value(now).max(0.0)
}

impl<M> Widget<M, Theme, Renderer> for Grow<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Option<Tween>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(None::<Tween>)
    }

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
        let room = Size::new(limits.max().width, f32::INFINITY);
        let child = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, room));
        let full = child.size();
        let h = aim(tree.state.downcast_mut::<Option<Tween>>(), if self.open { full.height } else { 0.0 }, Instant::now());
        layout::Node::with_children(Size::new(full.width, h.round()), vec![child])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let shown = if cursor.is_over(layout.bounds()) { cursor } else { mouse::Cursor::Unavailable };
        let child = layout.children().next().expect("content");
        self.content.as_widget_mut().update(&mut tree.children[0], event, child, shown, renderer, clipboard, shell, viewport);
        if let Event::Window(window::Event::RedrawRequested(now)) = event
            && tree.state.downcast_ref::<Option<Tween>>().is_some_and(|t| t.moving(*now))
        {
            shell.request_redraw();
            shell.invalidate_layout();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        let child = layout.children().next().expect("content");
        renderer.with_layer(clip, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, child, cursor, &clip));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().expect("content"), cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().expect("content"), renderer, operation);
    }
}

impl<'a, M: 'a> From<Grow<'a, M>> for Element<'a, M> {
    fn from(g: Grow<'a, M>) -> Self {
        Element::new(g)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn lands_at_once_then_glides() {
        let now = Instant::now();
        let mut h = None;
        assert_eq!(aim(&mut h, 120.0, now), 120.0, "the first layout lands at once");
        assert!((aim(&mut h, 0.0, now) - 120.0).abs() < 0.01, "a change starts from where it is");
        // DefaultSpatial is quick and overshoots past half way: an eighth in it is between.
        let early = aim(&mut h, 0.0, now + motion::SPATIAL.duration() / 8);
        assert!(early > 0.0 && early < 120.0, "on its way it is between: {early}");
        assert_eq!(aim(&mut h, 0.0, now + motion::SPATIAL.duration() + Duration::from_millis(1)), 0.0);
    }
}
