//! The top box, holding any widgets (Music Tab Redesign step 1): the music box, in the
//! middle of its surface under the top bar, as tall and wide as its content and the
//! menu's padding round it, its corners the windows' (niri's). Opening, it slides in
//! whole from behind the bar (`motion::SPATIAL`), its content riding with it, and back
//! up behind it on Noctalia's close ease-in (`motion::CLOSE`): the shell's side panel's
//! slide (`menu.rs` `Edge::Side`), his ask 2026-11-19 ("the same slide out/in animation
//! that the right notifications panel has", his pick "Down from the bar"; it was a drop
//! with a fade). Asked to close, it waits the hover menus' grace first.
//!
//! The surface should be as big as the largest box; the box tells where it is (`Event::Hit`) so the program can let the pointer through
//! everywhere else.
//!
//! `.titled(name, focused, colours)`: a window's wall and title strip round the box
//! (`title_strip`, Pop-up Title Strips 2026-11-12), the box grown round its content by
//! them (his pick: "keep the insides the same size - just make the overall panel
//! larger"); its close square sends `Event::Close`.
//!
//! `.hung(gap)`: the box `gap` under the surface's top (the bar's edge), the gap
//! counting as the box for the pointer (his ask 2026-11-12: hovering the gap between the
//! music box and the top bar "act as though im hovering over the music player").
//!
//! `.over(layer)`: a layer from the content's top left to the surface's far corner,
//! drawn over the content and never cut to the box, for menus taller than the box
//! (the music box's main page is about 300 tall; a song's menu with your playlists
//! runs longer). Placed by the content's corner, so a menu set at a place in the
//! content stays there when the surface changes size.

use std::time::Duration;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event as IcedEvent, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style::MENU_PAD;
use crate::title_strip;

/// How long a box waits to close once the pointer leaves (Windows' `useHoverIntent`
/// grace, his pick 2026-10-29), so the pointer can cross the frame to it.
pub const GRACE: Duration = Duration::from_millis(200);
/// A box that shrank is let go of the pointer once its size has held this long, so a
/// glide sends a few region changes, not one a frame.
const SETTLE: Duration = Duration::from_millis(100);

/// The music box's content width (Music Tab Redesign step 2): the shell's music box
/// lays its pages out this wide, and the shell's hover zone in the top band is the box's
/// width (Windows' `.dash-zone` took the box's). Even, so the box sits on the same pixel
/// in a surface the compositor centres and in one spanning the screen (`layout`).
pub const MUSIC: f32 = 1440.0;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    /// The pointer on the box or off it.
    Hover(bool),
    /// The part of the surface that should take the pointer.
    Hit(Rectangle),
    /// Shut and drawn away: the surface can go.
    Closed,
    /// The title strip's close square pressed and let go on.
    Close,
}

pub struct Drawer<'a, Message> {
    content: Element<'a, Message>,
    /// Always there (a blank by default), so a menu coming or going never starts the
    /// content afresh (iced's `Tree::diff` by children).
    over: Element<'a, Message>,
    open: bool,
    r: f32,
    frame: Color,
    /// The title strip: its name, whether the box holds the keyboard, the colours.
    strip: Option<(&'a str, bool, Colours)>,
    /// The gap over the box, the box's for the pointer.
    hang: f32,
    on_event: Box<dyn Fn(Event) -> Message + 'a>,
}

/// `content` in the top box, `open` or closing; `r` the windows' corner (niri's),
/// `frame` the frame's colour.
pub fn drawer<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, open: bool, r: f32, frame: Color, on_event: impl Fn(Event) -> Message + 'a) -> Drawer<'a, Message> {
    // A whole-pixel corner keeps every edge on the pixel grid.
    Drawer { content: content.into(), over: iced::widget::space().into(), open, r: r.round(), frame, strip: None, hang: 0.0, on_event: Box::new(on_event) }
}

impl<'a, Message: 'a> Drawer<'a, Message> {
    /// A layer over the content, from its top left to the surface's far corner, not
    /// cut to the box: menus.
    pub fn over(mut self, layer: impl Into<Element<'a, Message>>) -> Self {
        self.over = layer.into();
        self
    }

    /// A window's wall and title strip round the box, named `name`, white while
    /// `focused` (it holds the keyboard).
    pub fn titled(mut self, name: &'a str, focused: bool, colours: &Colours) -> Self {
        self.strip = Some((name, focused, *colours));
        self
    }

    /// The box `gap` under the surface's top, the gap the box's for the pointer.
    pub fn hung(mut self, gap: f32) -> Self {
        self.hang = gap;
        self
    }

    /// The inset round the content: at its sides and foot, at its top.
    fn insets(&self) -> (f32, f32) {
        if self.strip.is_some() { (MENU_PAD + title_strip::wall(), MENU_PAD + title_strip::top()) } else { (MENU_PAD, MENU_PAD) }
    }
}

struct State {
    now: Instant,
    /// The whole box, padding included, in the surface; with the gap over it.
    boxed: Rectangle,
    zone: Rectangle,
    /// 0 shut .. 1 open: how far the box has slid in.
    reveal: Tween,
    open: bool,
    /// When it was asked to close: it closes `GRACE` later.
    left: Option<Instant>,
    over: bool,
    /// A press began on the close square.
    pressed: bool,
    /// The region last sent, the box's last size and since when it has held.
    hit: Option<Rectangle>,
    since: (Rectangle, Instant),
    closed: bool,
}

fn contains(outer: Rectangle, inner: Rectangle) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.width <= outer.x + outer.width && inner.y + inner.height <= outer.y + outer.height
}

impl<Message> Widget<Message, Theme, Renderer> for Drawer<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let now = Instant::now();
        tree::State::new(State {
            now,
            boxed: Rectangle::default(),
            zone: Rectangle::default(),
            reveal: Tween::new(0.0, motion::SPATIAL),
            open: false,
            left: None,
            over: false,
            pressed: false,
            hit: None,
            since: (Rectangle::default(), now),
            closed: true,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.over)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.content, &self.over]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let room = limits.max();
        let (side, top) = self.insets();
        let inner = Size::new((room.width - 2.0 * side).max(0.0), (room.height - self.hang - top - side).max(0.0));
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, inner));
        let c = content.size();
        let size = Size::new((c.width + 2.0 * side).ceil(), (c.height + top + side).ceil());
        // Floored as the compositor centres a surface (whole halves), so a box in a
        // surface its own size sits where it does in one spanning the
        // screen (the music box's while you type).
        let boxed = Rectangle::new(Point::new(((room.width - size.width) / 2.0).floor(), self.hang), size);
        let s = tree.state.downcast_mut::<State>();
        (s.boxed, s.zone) = (boxed, Rectangle { y: 0.0, height: boxed.y + boxed.height, ..boxed });
        let corner = Point::new(boxed.x + side, boxed.y + top);
        let rest = Size::new((room.width - corner.x).max(0.0), (room.height - corner.y).max(0.0));
        let over = self.over.as_widget_mut().layout(&mut tree.children[1], renderer, &layout::Limits::new(Size::ZERO, rest));
        layout::Node::with_children(room, vec![content.move_to(corner), over.move_to(corner)])
    }

    fn update(&mut self, tree: &mut Tree, event: &IcedEvent, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            IcedEvent::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = now;
        let o = layout.position();
        let target = s.boxed + Vector::new(o.x, o.y);
        let zone = s.zone + Vector::new(o.x, o.y);

        if self.open {
            s.left = None;
        } else if s.left.is_none() {
            s.left = Some(now);
        }
        let open = match s.left {
            Some(left) if now >= left + GRACE => false,
            Some(left) => {
                shell.request_redraw_at(left + GRACE);
                true
            }
            None => true,
        };
        if open != s.open {
            // The slide: in on the rulebook's move, out on Noctalia's close ease-in quad.
            s.reveal.go_with(if open { 1.0 } else { 0.0 }, now, if open { motion::SPATIAL } else { motion::CLOSE });
        }
        s.open = open;
        s.closed &= !open;

        // The region, the box and the gap over it: grown at once, shrunk once the size
        // holds.
        if s.since.0 != zone {
            s.since = (zone, now);
        }
        match s.hit {
            Some(hit) if hit == zone => {}
            Some(hit) if contains(hit, zone) => {
                if now >= s.since.1 + SETTLE {
                    s.hit = Some(zone);
                    shell.publish((self.on_event)(Event::Hit(zone)));
                } else {
                    shell.request_redraw_at(s.since.1 + SETTLE);
                }
            }
            hit => {
                let grown = hit.map_or(zone, |h| h.union(&zone));
                s.hit = Some(grown);
                shell.publish((self.on_event)(Event::Hit(grown)));
            }
        }

        let over = cursor.is_over(zone);
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(Event::Hover(over)));
        }
        // The close square, a window's: it acts on a let-go on it after a press on it, no
        // hover; the content never hears either.
        let square = self.strip.is_some() && open && cursor.is_over(title_strip::close_at(target));
        let pressed = matches!(event, IcedEvent::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)));
        let released = matches!(event, IcedEvent::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)));
        if (pressed && square) || (released && s.pressed) {
            if released && square {
                shell.publish((self.on_event)(Event::Close));
            }
            s.pressed = pressed;
            shell.capture_event();
            return;
        }

        if !open && !s.reveal.moving(now) && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(Event::Closed));
        }
        if s.reveal.moving(now) {
            shell.request_redraw();
        }

        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        // The layer over the content hears the pointer first, as a stack's top layer
        // does (iced's `Stack::update`): a press it takes stops there, and where it
        // shows something the content below is not under the pointer.
        self.over.as_widget_mut().update(&mut tree.children[1], event, over, cursor, renderer, clipboard, shell, viewport);
        if shell.is_event_captured() {
            return;
        }
        let cursor = match self.over.as_widget().mouse_interaction(&tree.children[1], over, cursor, viewport, renderer) {
            mouse::Interaction::None => cursor,
            _ => cursor.levitate(),
        };
        self.content.as_widget_mut().update(&mut tree.children[0], event, child, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let reveal = s.reveal.value(s.now);
        if reveal <= 0.0 {
            return;
        }
        // Whole pixels only: the CPU renderer redraws a drawn shape's exact bounds, so a
        // part-covered edge pixel would be left behind as a line. Out of sight above the
        // surface's top (the bar's edge) by its own height and the gap over it.
        let slide = Vector::new(0.0, -((1.0 - reveal) * (s.boxed.y + s.boxed.height)).round());
        let all = layout.bounds();
        let o = Vector::new(all.x, all.y);
        let card = s.boxed + slide + o;
        // The box, and round it the wall and strip, quads in one layer.
        renderer.with_layer(all, |renderer| {
            renderer.fill_quad(renderer::Quad { bounds: card, border: border::rounded(self.r), ..Default::default() }, self.frame);
            if let Some((name, focused, c)) = &self.strip {
                title_strip::draw(renderer, card, name, *focused, c);
            }
        });
        // The content at its place in the box, moving with the slide, cut to the box's
        // insides (in the wall, under the strip; the layer does the cutting: a text's own
        // clip only marks what to redraw) and to the surface.
        let inside = if self.strip.is_some() { title_strip::inner(card) } else { card };
        let Some(clip) = inside.intersection(&all) else { return };
        let child = layout.children().next().expect("content");
        renderer.with_layer(clip, |renderer| renderer.with_translation(slide, |renderer| self.content.as_widget().draw(&tree.children[0], renderer, theme, style, child, cursor, &(clip - slide))));
        let over = layout.children().nth(1).expect("over");
        renderer.with_layer(all, |renderer| renderer.with_translation(slide, |renderer| self.over.as_widget().draw(&tree.children[1], renderer, theme, style, over, cursor, &(all - slide))));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        let on_over = self.over.as_widget().mouse_interaction(&tree.children[1], over, cursor, viewport, renderer);
        if on_over != mouse::Interaction::None {
            return on_over;
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], child, cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        self.content.as_widget_mut().operate(&mut tree.children[0], child, renderer, operation);
        self.over.as_widget_mut().operate(&mut tree.children[1], over, renderer, operation);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let child = layout.children().next().expect("content");
        self.content.as_widget_mut().overlay(&mut tree.children[0], child, renderer, viewport, translation)
    }
}

impl<'a, Message: 'a> From<Drawer<'a, Message>> for Element<'a, Message> {
    fn from(d: Drawer<'a, Message>) -> Self {
        Element::new(d)
    }
}
