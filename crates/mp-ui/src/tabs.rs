//! Tabs: Material's primary tabs since Material Look step 15 (his pick 2026-12-03, off a
//! compare page: "02 Google, no band"; Caelestia's dashboard tabs before, his ask
//! 2026-11-22). Numbers from `PrimaryNavigationTabTokens` and Compose's `Tab.kt` /
//! `TabRow.kt` at the Material Sheet's pinned commit:
//! - equal slots across, each a picture (24) over its name (title small), the two 2 apart
//!   (Google's own web tabs, material-web's stacked tab) and centred in a row 64 tall (the
//!   tokens' `LargeContainerHeight`; Compose's code still draws 72, the tokens win);
//! - the picked tab `primary`, the rest `on_surface_variant` (`on_surface` pointed at),
//!   the colour fading in on default-effects and out on fast-effects (Compose's
//!   `TabTransition`);
//! - Material's state layer over the whole slot, square (`ContainerShape` none):
//!   `primary` on the picked tab, `on_surface` on the rest, `HOVER` / `PRESS`; a tab is
//!   picked on a release over it after a press on it;
//! - a line 3 tall, round ended (`ActiveIndicatorShape`), as wide as the tab's picture and
//!   name (at least 24, Compose's `TabRow`), sliding and resizing on default-spatial, over
//!   a 1 `outline_variant` line along the row's foot (`HorizontalDivider`);
//! - no band behind it (his pick: Google's `surface` band shows as a stripe on a card).
//!
//! The wheel steps along the tabs. It draws itself: iced can't fade the colour of words
//! a plain `text` holds.
use iced::advanced::image::{self as picture, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::{Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, window};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::paint::{mix, quad};
use crate::scroll;
use crate::style::{HOVER, PRESS, Role, STROKE, TITLE_SMALL};
use crate::words;

/// The row's height (`LargeContainerHeight`: a picture over words).
const HEIGHT: f32 = 64.0;
/// The picture (`IconSize`).
const PICTURE: u32 = 24;
/// Between the picture and the name (material-web's stacked tab).
const GAP: f32 = 2.0;
/// The names (`LabelTextFont`).
const NAME: Role = TITLE_SMALL;
/// The line under the picked tab (`ActiveIndicatorHeight`), and its least width.
const LINE: f32 = 3.0;
const LEAST: f32 = 24.0;

/// The tabs' height as drawn, for a parent sizing round them.
pub fn height() -> f32 {
    HEIGHT
}

/// The tabs: each a picture and a name; `picked` the one shown, `pick(i)` sent by a
/// click on tab `i` or the wheel stepping to it. As wide as what holds it.
pub fn tabs<'a, M: Clone + 'a>(tabs: Vec<(&'a Pair, &'a str)>, picked: usize, pick: impl Fn(usize) -> M, c: &Colours) -> Element<'a, M> {
    let tabs = tabs.into_iter().enumerate().map(|(i, (pair, name))| Tab { pictures: [c.on_surface_variant, c.on_surface, c.primary].map(|colour| pair.tinted(PICTURE, colour)), name, pick: pick(i) }).collect();
    Element::new(Tabs { tabs, picked, colours: *c })
}

struct Tab<'a, M> {
    /// Plain, pointed at, picked.
    pictures: [picture::Handle; 3],
    name: &'a str,
    pick: M,
}

struct Tabs<'a, M> {
    tabs: Vec<Tab<'a, M>>,
    picked: usize,
    colours: Colours,
}

struct State {
    /// The pick the fades and the line head for.
    picked: Option<usize>,
    /// Each tab's share of the picked look, 0 to 1.
    fades: Vec<Tween>,
    /// The line's start (from the widget's) and width.
    line: Option<(Tween, Tween)>,
    /// Each name's width, read at layout (the fonts are in by then).
    widths: Vec<f32>,
    over: Option<usize>,
    held: Option<usize>,
    /// The wheel's part notches (`scroll::steps`).
    carry: f32,
    now: Instant,
}

impl<M> Tabs<'_, M> {
    /// Tab `i`'s slot, on whole pixels.
    fn slot(&self, b: Rectangle, i: usize) -> Rectangle {
        let w = b.width / self.tabs.len().max(1) as f32;
        let (x0, x1) = ((b.x + i as f32 * w).round(), (b.x + (i + 1) as f32 * w).round());
        Rectangle::new(Point::new(x0, b.y), Size::new(x1 - x0, HEIGHT))
    }

    fn under(&self, b: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let p = cursor.position_over(b)?;
        (0..self.tabs.len()).find(|&i| self.slot(b, i).contains(p))
    }

    /// The line's start (from the widget's left) and width under tab `i`.
    fn line(&self, s: &State, b: Rectangle, i: usize) -> (f32, f32) {
        let w = s.widths.get(i).copied().unwrap_or(0.0).max(PICTURE as f32).max(LEAST);
        (self.slot(b, i).center_x() - b.x - w / 2.0, w)
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Tabs<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { picked: None, fades: Vec::new(), line: None, widths: Vec::new(), over: None, held: None, carry: 0.0, now: Instant::now() })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(HEIGHT))
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        s.widths = self.tabs.iter().map(|t| words::width_in(t.name, NAME.size, NAME.font())).collect();
        layout::Node::new(limits.resolve(Length::Fill, Length::Fixed(HEIGHT), Size::ZERO))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _viewport: &Rectangle) {
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = now;
        let over = self.under(b, cursor);
        let was = (s.over, s.held);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over.is_some() => {
                s.held = over;
                shell.capture_event();
            }
            // The release is left to others (a taken one starves the widgets after).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held.is_some() => {
                if over == s.held
                    && let Some(tab) = over.and_then(|i| self.tabs.get(i))
                {
                    shell.publish(tab.pick.clone());
                }
                s.held = None;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if over.is_some() => {
                let step = scroll::steps(&mut s.carry, *delta);
                let to = (self.picked as i32 - step).clamp(0, self.tabs.len() as i32 - 1) as usize;
                if to != self.picked {
                    shell.publish(self.tabs[to].pick.clone());
                }
                shell.capture_event();
            }
            _ => {}
        }
        s.over = over;
        if (s.over, s.held) != was {
            shell.request_redraw();
        }

        // Heading for the pick: unseen, it is there at once; seen, it fades and slides.
        let (start, width) = self.line(s, b, self.picked);
        if s.fades.len() != self.tabs.len() || s.line.is_none() {
            s.fades = (0..self.tabs.len()).map(|i| Tween::new(if i == self.picked { 1.0 } else { 0.0 }, motion::EFFECTS)).collect();
            s.line = Some((Tween::new(start, motion::SPATIAL), Tween::new(width, motion::SPATIAL)));
            s.picked = Some(self.picked);
        }
        if s.picked != Some(self.picked) {
            s.picked = Some(self.picked);
            for (i, fade) in s.fades.iter_mut().enumerate() {
                if i == self.picked {
                    fade.go_with(1.0, now, motion::EFFECTS);
                } else {
                    fade.go_with(0.0, now, motion::EFFECTS_FAST);
                }
            }
        }
        let Some((x, w)) = &mut s.line else { return };
        // A new width (the window resized): it slides there too.
        x.go(start, now);
        w.go(width, now);
        if x.moving(now) || w.moving(now) || s.fades.iter().any(|f| f.moving(now)) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, viewport: &Rectangle) {
        let (b, c, s) = (layout.bounds(), &self.colours, tree.state.downcast_ref::<State>());
        let now = s.now;
        for (i, tab) in self.tabs.iter().enumerate() {
            let slot = self.slot(b, i);
            let on = i == self.picked;
            let layer = if s.held == Some(i) {
                PRESS
            } else if s.over == Some(i) {
                HOVER
            } else {
                0.0
            };
            if layer > 0.0 {
                renderer.fill_quad(quad(slot, 0.0), if on { c.primary } else { c.on_surface }.scale_alpha(layer));
            }
            let fade = s.fades.get(i).map_or(if on { 1.0 } else { 0.0 }, |f| f.value(now).clamp(0.0, 1.0));
            let pointed = s.over == Some(i);
            let (rest, rest_picture) = if pointed { (c.on_surface, 1) } else { (c.on_surface_variant, 0) };
            let top = (slot.center_y() - (PICTURE as f32 + GAP + NAME.line) / 2.0).round();
            let at = Rectangle::new(Point::new((slot.center_x() - PICTURE as f32 / 2.0).round(), top), Size::new(PICTURE as f32, PICTURE as f32));
            for (handle, alpha) in [(&tab.pictures[rest_picture], 1.0 - fade), (&tab.pictures[2], fade)] {
                if alpha > 0.0 {
                    renderer.draw_image(picture::Image { opacity: alpha, ..picture::Image::new(handle.clone()) }, at, *viewport);
                }
            }
            let name = text::Text {
                content: tab.name.to_string(),
                bounds: Size::new(slot.width, NAME.line),
                size: Pixels(NAME.size),
                line_height: text::LineHeight::Absolute(Pixels(NAME.line)),
                font: NAME.font(),
                align_x: text::Alignment::Center,
                align_y: Vertical::Top,
                shaping: text::Shaping::Basic,
                wrapping: text::Wrapping::None,
            };
            renderer.fill_text(name, Point::new(slot.center_x(), top + PICTURE as f32 + GAP), mix(rest, c.primary, fade), *viewport);
        }
        let foot = b.y + HEIGHT;
        renderer.fill_quad(quad(Rectangle::new(Point::new(b.x, foot - STROKE), Size::new(b.width, STROKE)), 0.0), c.outline_variant);
        if let Some((x, w)) = &s.line {
            let (x0, x1) = ((b.x + x.value(now)).round(), (b.x + x.value(now) + w.value(now)).round());
            renderer.fill_quad(quad(Rectangle::new(Point::new(x0, foot - LINE), Size::new(x1 - x0, LINE)), LINE / 2.0), c.primary);
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if self.under(layout.bounds(), cursor).is_some() { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slots_share_the_row_on_whole_pixels_and_the_line_is_at_least_24() {
        let tabs: Tabs<'_, ()> = Tabs { tabs: Vec::new(), picked: 0, colours: crate::colours::distinct() };
        let tab = |name| Tab { pictures: [picture::Handle::from_rgba(1, 1, vec![0; 4]), picture::Handle::from_rgba(1, 1, vec![0; 4]), picture::Handle::from_rgba(1, 1, vec![0; 4])], name, pick: () };
        let tabs = Tabs { tabs: vec![tab("A"), tab("B"), tab("C")], ..tabs };
        let b = Rectangle::new(Point::new(10.5, 0.0), Size::new(100.0, HEIGHT));
        let slots: Vec<_> = (0..3).map(|i| tabs.slot(b, i)).collect();
        assert_eq!(slots[0].x, 11.0);
        assert!(slots.windows(2).all(|w| w[0].x + w[0].width == w[1].x), "the slots meet: {slots:?}");
        assert_eq!(slots[2].x + slots[2].width, 111.0);
        let s = State { picked: None, fades: Vec::new(), line: None, widths: vec![10.0, 60.0, 0.0], over: None, held: None, carry: 0.0, now: Instant::now() };
        assert_eq!(tabs.line(&s, b, 0).1, LEAST);
        let (start, w) = tabs.line(&s, b, 1);
        assert_eq!(w, 60.0);
        assert!((b.x + start + w / 2.0 - slots[1].center_x()).abs() < 0.01, "centred under its slot");
    }
}
