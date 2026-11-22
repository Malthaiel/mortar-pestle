//! The top bar's left box: Caelestia's workspaces (`modules/bar/components/workspaces`
//! @0e6da61; his ask 2026-11-21, "caelestia's workspaces (icons for each program)"),
//! laid along the bar as Caelestia's would be on a top bar: a box `BAR_BOX` tall,
//! `ground` (its `surfaceContainer`), fully round, its slots `PAD` in and apart, one
//! per niri workspace on the screen in niri's order. Each slot holds a mark `SLOT`
//! square, then a picture for each of its windows by what its program is (Caelestia's
//! `getAppCategoryIcon`, `category.rs`), up to `MAX_PICTURES`, `APART` (his ask
//! 2026-11-21; Caelestia packs them): a new one fades in, a closed one fades where it was,
//! the rest glide, and the slot grows or shrinks (`motion::SPATIAL`). No mark before
//! the pictures (his asks 2026-11-21: Caelestia's shapes, then leaves, then "just remove
//! the leaves"); an empty workspace shows Caelestia's small dot (`MARK_EMPTY`), fading
//! out as its first window comes and in as its last goes. The `accent` pill lies behind the
//! current slot and slides, its leading end first and its trailing end after (`activeTrail`,
//! `motion::SPATIAL_TRAIL`); what it covers turns `on_accent` (Caelestia's `Colouriser`).
//! The box turns `side_hover` while the pointer is over it (Search Look); a click on a
//! slot goes to its workspace.

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, border, window};
use mp_ui::icon;

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style;

/// The box: the bar's, Caelestia's `innerWidth`.
const TRACK: f32 = style::BAR_BOX;
/// Round the slots and between them (`padding.extraSmall`, `spacing.extraSmall`).
const PAD: f32 = style::GAP_1;
/// A slot's mark room, and the pill's thickness (`innerWidth - padding.small`).
const SLOT: f32 = TRACK - 2.0 * PAD;
/// A window's picture, the bar's.
const PICTURE: f32 = style::BAR_ICON as f32;
/// The pictures `BAR_PAD` apart, as in the bar's other boxes (his ask 2026-11-21: "i
/// dont like how cramped the workspaces icons are"; Caelestia packs them), and `INSIDE`
/// in from the slot's ends, as far as they are apart (his ask, the chat picture on the
/// smaller screen: "the space to the right of it isnt the same as to the left of it. make
/// it even").
const APART: f32 = style::BAR_PAD;
const INSIDE: f32 = APART;
/// Caelestia's `maxWindowIcons`.
const MAX_PICTURES: usize = 5;
/// An empty workspace's dot: Caelestia's `SLOT` x 1/4, on whole dots of `SLOT`'s
/// evenness so it sits centred in its room.
const MARK_EMPTY: f32 = 2.0 * ((SLOT / 8.0 + 0.5) as u32) as f32;

/// One slot: its workspace's id, whether it is the current one, and its windows (each
/// one's id and picture, plain and on the pill).
pub struct Slot<'a> {
    pub id: u64,
    pub current: bool,
    pub windows: Vec<(u64, &'a icon::Pair)>,
}

impl Slot<'_> {
    /// Its dot's strength: shown while it has no windows.
    fn dot(&self) -> f32 {
        self.windows.is_empty() as u8 as f32
    }
}

pub struct Workspaces<'a, Message> {
    pub slots: Vec<Slot<'a>>,
    pub colours: Colours,
    pub on_click: Box<dyn Fn(u64) -> Message + 'a>,
}

/// A window's picture as drawn: its place past the slot's `INSIDE`, its fade, and `gone`
/// once its window closed (it fades out where it was).
struct Picture {
    id: u64,
    pictures: [image::Handle; 2],
    x: Tween,
    fade: Tween,
    gone: bool,
}

/// A slot as drawn: its workspace, its gliding width, its dot's fade, its windows'
/// pictures.
struct Drawn {
    id: u64,
    width: Tween,
    dot: Tween,
    pictures: Vec<Picture>,
}

#[derive(Default)]
struct State {
    /// The pill's two ends, and where they go.
    pill: Option<(Tween, Tween, (f32, f32))>,
    slots: Vec<Drawn>,
    over: bool,
    now: Option<Instant>,
}

fn slot_width(windows: usize) -> f32 {
    match windows.min(MAX_PICTURES) {
        0 => SLOT,
        n => 2.0 * INSIDE + n as f32 * (PICTURE + APART) - APART,
    }
}

/// Each slot's left edge and width inside the box, from their widths.
fn stack(widths: impl Iterator<Item = f32>) -> Vec<(f32, f32)> {
    let mut x = PAD;
    widths
        .map(|w| {
            x += w + PAD;
            (x - w - PAD, w)
        })
        .collect()
}

impl<Message> Workspaces<'_, Message> {
    /// Where each slot is going.
    fn slots(&self) -> Vec<(f32, f32)> {
        stack(self.slots.iter().map(|s| slot_width(s.windows.len())))
    }

    /// Where each slot is now, mid-glide; a slot not yet drawn where it goes.
    fn drawn(&self, s: &State) -> Vec<(f32, f32)> {
        stack(self.slots.iter().map(|slot| match (s.slots.iter().find(|d| d.id == slot.id), s.now) {
            (Some(d), Some(now)) => d.width.value(now),
            _ => slot_width(slot.windows.len()),
        }))
    }

    fn width(&self, s: &State) -> f32 {
        self.drawn(s).last().map_or(2.0 * PAD, |(x, w)| x + w + PAD)
    }

    /// The marks and window pictures, plain or in the pill's colours.
    fn draw_marks(&self, renderer: &mut Renderer, s: &State, now: Instant, b: Rectangle, lit: bool) {
        let c = &self.colours;
        for ((x, _), slot) in self.drawn(s).into_iter().zip(&self.slots) {
            let Some(d) = s.slots.iter().find(|d| d.id == slot.id) else { continue };
            let opacity = d.dot.value(now).clamp(0.0, 1.0);
            if opacity > 0.0 {
                let spot = Rectangle { x: b.x + x + (SLOT - MARK_EMPTY) / 2.0, y: b.y + (TRACK - MARK_EMPTY) / 2.0, width: MARK_EMPTY, height: MARK_EMPTY };
                let colour = if lit { c.on_accent } else { c.hairline };
                renderer.fill_quad(renderer::Quad { bounds: spot, border: border::rounded(MARK_EMPTY / 2.0), ..Default::default() }, Color { a: colour.a * opacity, ..colour });
            }
            for p in &d.pictures {
                let opacity = p.fade.value(now).clamp(0.0, 1.0);
                if opacity > 0.0 {
                    let spot = Rectangle { x: (b.x + x + INSIDE + p.x.value(now)).round(), y: b.y + (TRACK - PICTURE) / 2.0, width: PICTURE, height: PICTURE };
                    renderer.draw_image(image::Image { opacity, ..image::Image::new(p.pictures[lit as usize].clone()) }, spot, b);
                }
            }
        }
    }
}

/// A slot's pictures brought up to its windows: new ones fade in, closed ones fade out
/// where they were, the rest glide to their places.
fn follow(d: &mut Drawn, windows: &[(u64, &icon::Pair)], now: Instant) {
    for p in d.pictures.iter_mut().filter(|p| !p.gone && !windows.iter().any(|(id, _)| *id == p.id)) {
        p.gone = true;
        p.fade.go(0.0, now);
    }
    d.pictures.retain(|p| !p.gone || p.fade.moving(now));
    for (i, (id, pair)) in windows.iter().enumerate() {
        let x = i as f32 * (PICTURE + APART);
        let pictures = [pair.get(false), pair.get(true)];
        match d.pictures.iter_mut().find(|p| !p.gone && p.id == *id) {
            Some(p) => {
                p.x.go(x, now);
                p.pictures = pictures;
            }
            None => {
                let mut fade = Tween::new(0.0, motion::EFFECTS);
                fade.go(1.0, now);
                d.pictures.push(Picture { id: *id, pictures, x: Tween::new(x, motion::SPATIAL), fade, gone: false });
            }
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Workspaces<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(TRACK))
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.width(tree.state.downcast_ref::<State>()), TRACK))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = Some(now);
        // Each slot's width, mark and pictures follow its workspace; a slot seen for the
        // first time shows as it is.
        let mut old = std::mem::take(&mut s.slots);
        s.slots = self
            .slots
            .iter()
            .map(|slot| {
                let windows = &slot.windows[..slot.windows.len().min(MAX_PICTURES)];
                let width = slot_width(windows.len());
                match old.iter().position(|d| d.id == slot.id).map(|i| old.swap_remove(i)) {
                    Some(mut d) => {
                        d.width.go(width, now);
                        d.dot.go(slot.dot(), now);
                        follow(&mut d, windows, now);
                        d
                    }
                    None => {
                        let mut d = Drawn { id: slot.id, width: Tween::new(width, motion::SPATIAL), dot: Tween::new(slot.dot(), motion::EFFECTS), pictures: Vec::new() };
                        follow(&mut d, windows, now);
                        d.pictures.iter_mut().for_each(|p| p.fade.set(1.0));
                        d
                    }
                }
            })
            .collect();
        // The pill to the current slot: the end leading the way on DefaultSpatial, the
        // other trailing (`runAnim`). No workspace yet (a screen just plugged in): none.
        if let Some(&(x, w)) = self.slots.iter().position(|slot| slot.current).and_then(|i| self.slots().get(i).copied()).as_ref() {
            let to = (x, x + w);
            let (start, end, aim) = s.pill.get_or_insert_with(|| (Tween::new(to.0, motion::SPATIAL), Tween::new(to.1, motion::SPATIAL), to));
            if *aim != to {
                let back = to.0 < start.value(now);
                let (lead, trail) = (motion::SPATIAL, motion::SPATIAL_TRAIL);
                start.go_with(to.0, now, if back { lead } else { trail });
                end.go_with(to.1, now, if back { trail } else { lead });
                *aim = to;
            }
        }
        let pill = s.pill.as_ref().is_some_and(|(a, b, _)| a.moving(now) || b.moving(now));
        // A slot growing or shrinking moves what is right of the box.
        let growing = s.slots.iter().any(|d| d.width.moving(now));
        if growing {
            shell.invalidate_layout();
        }
        let marks = s.slots.iter().any(|d| d.dot.moving(now) || d.pictures.iter().any(|p| p.x.moving(now) || p.fade.moving(now)));
        if pill || growing || marks {
            shell.request_redraw();
        }
        let b = layout.bounds();
        let over = cursor.is_over(b);
        if over != s.over {
            s.over = over;
            shell.request_redraw();
        }
        if let (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(p)) = (event, cursor.position_in(b)) {
            // Each slot takes the room to half way to the next, the ends to the box's edges.
            let spots = self.drawn(s);
            let last = spots.len().saturating_sub(1);
            let hit = spots.iter().enumerate().position(|(i, &(x, w))| {
                let from = if i == 0 { 0.0 } else { x - PAD / 2.0 };
                let to = if i == last { b.width } else { x + w + PAD / 2.0 };
                (from..to).contains(&p.x)
            });
            if let Some(i) = hit {
                shell.publish((self.on_click)(self.slots[i].id));
                shell.capture_event();
            }
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let c = &self.colours;
        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(style::ROUND_FULL), ..Default::default() }, if s.over { c.side_hover } else { c.ground });
        let Some(now) = s.now else { return };
        self.draw_marks(renderer, s, now, b, false);
        let Some((start, end, _)) = &s.pill else { return };
        // Whole pixels: the CPU renderer redraws a shape's exact bounds.
        let (x0, x1) = ((b.x + start.value(now)).round(), (b.x + end.value(now)).round());
        let pill = Rectangle { x: x0, y: b.y + PAD, width: (x1 - x0).max(0.0), height: SLOT };
        renderer.with_layer(pill, |renderer| {
            renderer.fill_quad(renderer::Quad { bounds: pill, border: border::rounded(style::ROUND_FULL), ..Default::default() }, c.accent);
            self.draw_marks(renderer, s, now, b, true);
        });
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<'a, Message: 'a> From<Workspaces<'a, Message>> for Element<'a, Message> {
    fn from(w: Workspaces<'a, Message>) -> Self {
        Element::new(w)
    }
}
