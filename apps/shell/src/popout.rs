//! The top bar's menu (Caelestia Menus step 1 piece 6, his picks 2026-11-21): one per
//! screen, Caelestia's bar pop-out (caelestia-dots/shell @0e6da61,
//! `modules/bar/popouts/{Wrapper,ClipWrapper,Content}.qml`, `bar/Bar.qml` `checkPopout`,
//! `drawers/ContentWindow.qml` `popoutBg`) turned to our bar along the top: it grows
//! down out of the bar while the pointer rests on the clock, power, Bluetooth or the
//! speaker, glides along the bar from button to button, its old insides fading out as the
//! new fade in, and slides back into the bar once the pointer leaves bar and menu
//! (`main.rs` decides; Esc too). Its body is the frame's colour melted into the bar
//! (`mp_ui::blob`), its insides on a `ground` card `MENU_PAD` in (his pick 7), the jelly
//! on both.
//!
//! Caelestia's numbers, its left bar turned to our top one (its x is our y):
//! - `out` (1 - its `offsetScale`) slides it out on DefaultSpatial and back on the same;
//!   the insides ride with it from behind the bar, `(-h - 5) x offsetScale` (ClipWrapper),
//!   cut at the bar's edge.
//! - Its size is the shown page's: the height (out from the bar) always glides, the width
//!   and the place along the bar only while some of it shows (Wrapper's and ClipWrapper's
//!   `Behavior`s, `enabled: offsetScale < 1`), so a menu opening starts at its button.
//! - Its place: centred on the button, kept inside the frame's room (ClipWrapper `y`).
//! - The melting body reaches a fifth of its height more up into the bar (`extraWidth`
//!   0.2), so the jelly never lifts it off.
//! - The insides fade in on DefaultEffects as it opens and out as it closes (Wrapper's
//!   `Comp`), a page in on SlowEffects and out on DefaultEffects (Content's `Popout`);
//!   faded out on closing they are gone, so the next open fades its page in anew.
//! - The jelly: `deformAmount` 0.15 open, 0.1 closing, fed the body's centre; the insides
//!   take the same matrix about the point half the body's size from their top left
//!   (Caelestia's centred `deformMatrix`, made for the body, laid on the Wrapper).
//!
//! Ours: the sheet it is drawn on runs from the menu to the screen's right edge (his pick
//! 2026-11-21, "Pinned right"), so it only ever grows or shrinks and the menu reads where
//! the sheet starts off its size every picture: no picture lands in the wrong spot. A new
//! place or size waits for the sheet to hold it, room for any jelly included, before the
//! menu moves (a picture or two); the sheet shrinks back once all is still. Each open
//! starts at its page's size (Caelestia's grows from the size its last menu closed at, or
//! from nothing on its first open).

use std::any::Any;
use std::sync::Arc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::menu::{MenuEvent, Page, Reply};
use crate::motion::{self, Tween};
use crate::style;
use mp_ui::blob::{self, Frame, Jelly, Panel, Shadow};

/// A page's content sits this far in from the body: the card's gap, then its padding.
const INSET: f32 = style::MENU_PAD + style::PANEL_PAD;
/// The body reaches this share of its height more up into the bar (`extraWidth`).
const EXTRA: f32 = 0.2;
/// How far behind the bar's edge it hides when shut (ClipWrapper's `- 5`).
const TUCK: f32 = 5.0;
/// Caelestia's `deformAmount` for the bar's menu, open and closing.
const JELLY_OPEN: f32 = 0.15;
const JELLY_CLOSING: f32 = 0.1;

pub struct Popout<'a, Message> {
    /// Each button's page: its button's middle across the screen, and what it holds.
    pages: Vec<(f32, Box<dyn Page + 'a>)>,
    /// The page shown, or shown last while it closes.
    current: usize,
    open: bool,
    /// The screen's size: the frame round it, and the sheet's right edge.
    screen: Size,
    colours: Colours,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

impl<'a, Message> Popout<'a, Message> {
    pub fn new(pages: Vec<(f32, Box<dyn Page + 'a>)>, current: usize, open: bool, screen: Size, colours: Colours, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { pages, current, open, screen, colours, on_event: Box::new(on_event) }
    }

    /// Where a menu `w` wide rests: centred on its button, kept inside the frame's room
    /// (ClipWrapper's `y`).
    fn place(&self, frame: &Frame, w: f32) -> f32 {
        let room = frame.room;
        let off = self.pages[self.current].0 - room.x - w / 2.0;
        let diff = room.width - (off + w).floor();
        room.x + if diff < 0.0 { off + diff } else { off.max(0.0) }
    }

    /// The screen under the bar: all a sheet can hold.
    fn below(&self) -> Rectangle {
        Rectangle { x: 0.0, y: style::BAR, width: self.screen.width, height: (self.screen.height - style::BAR).max(0.0) }
    }

    /// The part of the screen a body changes, its jelly as it is or, while it moves, any.
    fn need(&self, body: Rectangle, jelly: [f32; 3], any: bool, shadow: &Shadow) -> Option<Rectangle> {
        let panel = Panel { bounds: body, radius: style::ROUND_XL, jelly };
        let reach = if any { panel.reach_any(shadow) } else { panel.reach(shadow) };
        reach.intersection(&self.below())
    }

    /// The sheet holding `r`: from its left to the screen's right edge, from the bar down.
    fn sheet(&self, r: Rectangle) -> Size {
        Size::new((self.screen.width - r.x.floor()).max(1.0), (r.y + r.height - style::BAR).ceil().max(1.0))
    }
}

/// The insides' box and the body's, a menu `w` by `h` at `x`, `out` of the bar.
fn boxes(x: f32, w: f32, h: f32, out: f32) -> (Rectangle, Rectangle) {
    let content = Rectangle { x, y: style::BAR + (-h - TUCK) * (1.0 - out), width: w, height: h };
    (content, Rectangle { y: content.y - EXTRA * h, height: (1.0 + EXTRA) * h, ..content })
}

/// Out to whole dots.
fn whole(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.floor(), r.y.floor());
    Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
}

/// A page's content inside the card, centred, on whole dots.
fn page_at(card: Rectangle, size: Size) -> Rectangle {
    let (w, h) = (size.width - 2.0 * INSET, size.height - 2.0 * INSET);
    Rectangle { x: (card.center_x() - w / 2.0).round(), y: (card.center_y() - h / 2.0).round(), width: w, height: h }
}

/// Where everything is this picture, on the screen.
#[derive(Clone, Copy)]
struct Look {
    /// The card, its part shown (from the bar's edge down), the insides' jelly pivot.
    card: Rectangle,
    shown: Rectangle,
    pivot: Point,
    matrix: [f32; 3],
}

/// The body's dot picture and what it was painted for.
struct Picture {
    panel: Panel,
    area: Rectangle,
    colour: Color,
    shadow: Shadow,
    dots: Arc<[u32]>,
}

struct State {
    now: Instant,
    pages: Vec<Box<dyn Any>>,
    /// Each page's whole body (content, padding, card gap), whole dots.
    sizes: Vec<Size>,
    frame: Frame,
    /// The targets last set: place, size, open, page.
    target: Option<(f32, Size, bool, usize)>,
    /// 0 in the bar .. 1 out (1 - `offsetScale`).
    out: Tween,
    x: Tween,
    w: Tween,
    h: Tween,
    /// The insides as a whole (Wrapper's `Comp`), and each page (Content's `Popout`).
    alpha: Tween,
    fades: Vec<Tween>,
    /// The page faded to; whether the insides are there at all (faded out on closing,
    /// they go); nothing placed yet.
    current: usize,
    alive: bool,
    fresh: bool,
    jelly: Jelly,
    /// Where the sheet starts on the screen (its right edge is the screen's), and the
    /// size asked for.
    left: f32,
    asked: Option<Size>,
    hit: Option<Rectangle>,
    over: bool,
    closed: bool,
    look: Option<Look>,
    picture: Option<Picture>,
}

impl<Message> Popout<'_, Message> {
    /// One picture: the sheet sized, the targets set once it holds them, the jelly fed,
    /// the body painted.
    fn step(&self, s: &mut State, room: Size, now: Instant, shell: &mut Shell<'_, Message>) {
        if s.sizes.len() != self.pages.len() {
            return;
        }
        let shadow = Shadow::of(&self.colours);
        s.left = self.screen.width - room.width;
        let size = s.sizes[self.current];
        let wanted = (self.place(&s.frame, size.width), size, self.open, self.current);
        let pending = s.target != Some(wanted);
        let moving = |s: &State| [s.out, s.x, s.w, s.h, s.alpha].iter().chain(&s.fades).any(|t| t.moving(now)) || s.jelly.moving();
        let hidden = s.fresh || (s.out.value(now) <= 0.0 && !s.out.moving(now));

        // The sheet: what the body needs now (where it would start, while hidden) and,
        // with a target waiting, there too, room for any jelly while anything moves.
        let still = !pending && !moving(s);
        let (x, w) = if hidden { (wanted.0, size.width) } else { (s.x.value(now), s.w.value(now)) };
        let (_, body) = boxes(x, w, s.h.value(now), s.out.value(now));
        let now_need = self.need(body, s.jelly.matrix(), !still, &shadow);
        let goal = pending.then(|| self.need(boxes(wanted.0, size.width, size.height, if self.open { 1.0 } else { 0.0 }).1, blob::REST, true, &shadow)).flatten();
        let full = match (now_need, goal) {
            (Some(a), Some(b)) => a.union(&b),
            (a, b) => a.or(b).unwrap_or(Rectangle { x: self.screen.width - 1.0, y: style::BAR, width: 1.0, height: 1.0 }),
        };
        let want = self.sheet(full);
        let ask = match s.asked {
            Some(a) if !still => Size::new(a.width.max(want.width), a.height.max(want.height)),
            _ => want,
        };
        if s.asked != Some(ask) {
            s.asked = Some(ask);
            shell.publish((self.on_event)(MenuEvent::Size(ask)));
        }

        // The targets, once the sheet holds them: placed at once while hidden.
        if pending && room.width + 0.5 >= want.width && room.height + 0.5 >= want.height {
            let (place, size, open, page) = wanted;
            if hidden {
                s.x.set(place);
                s.w.set(size.width);
                s.jelly = Jelly::default();
            } else {
                s.x.go(place, now);
                s.w.go(size.width, now);
            }
            if s.fresh {
                s.h.set(size.height);
                s.fresh = false;
            } else {
                s.h.go(size.height, now);
            }
            let to = if open { 1.0 } else { 0.0 };
            s.out.go(to, now);
            s.alpha.go(to, now);
            if open && !s.alive {
                s.alive = true;
                s.fades[page].go_with(1.0, now, motion::EFFECTS_SLOW);
            } else if s.alive && page != s.current {
                s.fades[s.current].go_with(0.0, now, motion::EFFECTS);
                s.fades[page].go_with(1.0, now, motion::EFFECTS_SLOW);
            }
            s.current = page;
            s.target = Some(wanted);
        }
        // Faded out on closing: the insides go.
        if s.alive && !self.open && s.alpha.value(now) <= 0.0 && !s.alpha.moving(now) {
            s.alive = false;
            s.fades.iter_mut().for_each(|f| f.set(0.0));
        }

        let (x, w, h, out) = (s.x.value(now), s.w.value(now), s.h.value(now), s.out.value(now));
        let (content, body) = boxes(x, w, h, out);
        s.jelly.step(body.center(), now, if self.open { JELLY_OPEN } else { JELLY_CLOSING });
        let matrix = s.jelly.matrix();
        let shown = Rectangle { x, y: style::BAR, width: w, height: (h * out).max(0.0) };
        s.look = Some(Look {
            card: content.shrink(style::MENU_PAD),
            shown,
            // Half the body's size from the insides' top left: their middle across, 0.6 of
            // their height down.
            pivot: Point::new(content.x + w / 2.0, content.y + (1.0 + EXTRA) / 2.0 * h),
            matrix,
        });

        // The body's picture: painted again only when something in it changed.
        let panel = Panel { bounds: body, radius: style::ROUND_XL, jelly: matrix };
        let on_sheet = Rectangle { x: s.left, y: style::BAR, width: room.width, height: room.height };
        let area = whole(panel.reach(&shadow)).intersection(&on_sheet).filter(|_| out > 0.0 || moving(s));
        s.picture = area.map(|area| match s.picture.take() {
            Some(p) if p.panel == panel && p.area == area && p.colour == self.colours.frame && p.shadow == shadow => p,
            _ => Picture { panel, area, colour: self.colours.frame, shadow, dots: blob::paint(&s.frame, &[panel], area, self.colours.frame, &shadow) },
        });

        // The part that takes the pointer: what shows, while open (Caelestia's mask).
        let zone = if self.open { whole(shown) + Vector::new(-s.left, -style::BAR) } else { Rectangle::default() };
        if s.hit != Some(zone) {
            s.hit = Some(zone);
            shell.publish((self.on_event)(MenuEvent::Hit(zone)));
        }

        s.closed &= self.open;
        if !self.open && !s.alive && out <= 0.0 && !s.out.moving(now) && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(MenuEvent::Closed));
        }
        let pages = self.pages.iter().zip(&s.pages).any(|((_, page), state)| page.moving(&**state, now));
        if pending || moving(s) || pages {
            shell.request_redraw();
        } else if let Some(at) = self.pages[s.current].1.wake(&*s.pages[s.current], now).filter(|_| self.open) {
            shell.request_redraw_at(at);
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Popout<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let tween = |m| Tween::new(0.0, m);
        tree::State::new(State {
            now: Instant::now(),
            pages: self.pages.iter().map(|(_, page)| page.new_state()).collect(),
            sizes: Vec::new(),
            frame: Frame::read(self.screen),
            target: None,
            out: tween(motion::SPATIAL),
            x: tween(motion::SPATIAL),
            w: tween(motion::SPATIAL),
            h: tween(motion::SPATIAL),
            alpha: tween(motion::EFFECTS),
            fades: vec![tween(motion::EFFECTS); self.pages.len()],
            current: self.current,
            alive: false,
            fresh: true,
            jelly: Jelly::default(),
            left: self.screen.width,
            asked: None,
            hit: None,
            over: false,
            closed: false,
            look: None,
            picture: None,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        s.sizes = self
            .pages
            .iter()
            .zip(&mut s.pages)
            .map(|((_, page), state)| {
                let inner = page.size(&mut **state);
                Size::new((inner.width + 2.0 * INSET).ceil(), (inner.height + 2.0 * INSET).ceil())
            })
            .collect();
        layout::Node::new(limits.max())
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                self.step(s, layout.bounds().size(), *now, shell);
                *now
            }
            _ => Instant::now(),
        };
        s.now = now;
        let Some(look) = s.look else { return };
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        let on = |r: Rectangle| cursor.is_over(r + o);
        let page = s.current;
        let busy = s.alive && self.pages[page].1.busy(&*s.pages[page]);
        let over = busy || (self.open && on(look.shown));
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(MenuEvent::Hover(over)));
        }
        // The page shown hears the pointer on the card (or held, wherever it is).
        let inside = busy || (self.open && look.card.intersection(&look.shown).is_some_and(on));
        let content = page_at(look.card, s.sizes[page]) + o;
        let at = cursor.position().filter(|_| inside).map(|p| Point::new(p.x - content.x, p.y - content.y));
        match self.pages[page].1.update(&mut *s.pages[page], event, at, now) {
            Reply::None => {}
            Reply::Used => {
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
            Reply::Pick(i) => {
                shell.publish((self.on_event)(MenuEvent::Pick(i)));
                shell.capture_event();
            }
            Reply::Close => {
                shell.publish((self.on_event)(MenuEvent::Dismiss));
                shell.capture_event();
            }
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let Some(look) = s.look else { return };
        let now = s.now;
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        if let Some(p) = &s.picture {
            renderer.draw_pixels(p.area + o, p.area.width as u32, p.dots.clone());
        }
        let alpha = s.alpha.value(now).clamp(0.0, 1.0);
        if alpha <= 0.0 || look.shown.height <= 0.0 {
            return;
        }
        let shown = look.shown + o;
        let card = Rectangle { x: look.card.x.round(), y: look.card.y.round(), width: look.card.width.round(), height: look.card.height.round() } + o;
        let ground = self.colours.ground;
        renderer.with_stretch(shown, look.pivot + o, look.matrix, 1.0, |r| {
            r.fill_quad(renderer::Quad { bounds: card, border: border::rounded(style::ROUND_NESTED), ..Default::default() }, Color { a: ground.a * alpha, ..ground });
            let Some(clip) = shown.intersection(&card) else { return };
            for (i, ((_, page), state)) in self.pages.iter().zip(&s.pages).enumerate() {
                let a = alpha * s.fades[i].value(now).clamp(0.0, 1.0);
                if a > 0.0 {
                    let content = page_at(look.card, s.sizes[i]) + o;
                    r.with_layer(clip, |r| page.draw_in(&**state, r, content, clip, a, now));
                }
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, _layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        if s.alive && self.pages[s.current].1.clickable(&*s.pages[s.current]) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<'a, Message: 'a> From<Popout<'a, Message>> for Element<'a, Message> {
    fn from(p: Popout<'a, Message>) -> Self {
        Element::new(p)
    }
}
