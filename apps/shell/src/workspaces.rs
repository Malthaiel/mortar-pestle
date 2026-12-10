//! The top bar's left end: Caelestia's workspaces (`modules/bar/components/workspaces`
//! @0e6da61; his ask 2026-11-21, "caelestia's workspaces (icons for each program)"),
//! split into a pill per workspace since 2026-11-22 (his asks: "one per workspace - no
//! longer a pill inside of a pill", then the gap between them "the same as top and
//! bottom"): each pill `BAR_BOX` tall, `ground` (Caelestia's `surfaceContainer`), fully
//! round, as far apart as the bar's height leaves above and below them, one per niri
//! workspace on the screen in niri's order. Each pill holds a picture for each of its
//! windows by what its program is (Caelestia's `getAppCategoryIcon`, `category.rs`), up
//! to `MAX_PICTURES`, `BAR_PAD` apart as in the bar's other boxes and as far from its
//! ends as from its top and bottom (`INSIDE`); with one window it is a circle, the
//! picture centred (his ask 2026-11-22: "a perfect circle rather than a pill"). A new picture fades in, a closed one fades where
//! it was, the rest glide, and the pill grows or shrinks (`motion::SPATIAL`). No mark
//! before the pictures (his asks 2026-11-21: Caelestia's shapes, then leaves, then "just
//! remove the leaves"); an empty workspace is a circle holding Caelestia's small dot
//! (`MARK_EMPTY`), fading out as its first window comes and in as its last goes. The current workspace's whole pill is
//! `accent` (his ask 2026-11-22), what it covers `on_accent` (Caelestia's `Colouriser`),
//! and under the pointer Material's hover layer of `on_primary` (Material Look app step
//! 2, his pick 2026-12-03, as every other pill answers the pointer);
//! the accent slides to the next current pill across the gaps (his pick "Slides over"
//! 2026-11-22), its leading end on `motion::SPATIAL` and its trailing end on
//! `motion::SLOW` (`activeTrail`); both Search's glide since Apple Look step 2, so it
//! slides whole without stretching (his pick 2026-12-09, "plain slide"). The pill under the pointer turns Material's hover layer of `on_surface`
//! (`style::HOVER`); each pill takes the room half way across the gaps to its
//! neighbours, for hover and click alike; a press goes to its workspace (on press, not
//! on release as Material's buttons: his pick 2026-12-03, the quickest jump).

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, border, window};
use mp_ui::icon;
use mp_ui::paint::mix;

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style;

/// A pill, the bar's box: as tall as the accent on it.
const TRACK: f32 = style::BAR_BOX;
/// Between pills: what the bar leaves above and below them (his ask 2026-11-22); the
/// middle's bare pictures keep it from the clock's box, and the end boxes from the
/// screen's sides, too (`main.rs`).
pub const GAP: f32 = (style::BAR - style::BAR_BOX) / 2.0;
/// A window's picture, the bar's.
const PICTURE: f32 = style::BAR_ICON as f32;
/// The pictures as in the bar's other boxes: `BAR_PAD` apart (his ask 2026-11-21: "i
/// dont like how cramped the workspaces icons are"; Caelestia packs them), and as far
/// from the pill's ends as from its top and bottom, so a pill of one is the circle
/// (Material Look app step 2, his pick 2026-12-03, the right box's rule since app step
/// 1; 12 before).
const APART: f32 = style::BAR_PAD;
const INSIDE: f32 = (TRACK - PICTURE) / 2.0;
/// Caelestia's `maxWindowIcons`.
const MAX_PICTURES: usize = 5;
/// An empty workspace's dot: a quarter of Caelestia's mark room (`innerWidth -
/// padding.small`), on whole dots of its evenness so it sits centred in its round pill.
const MARK_ROOM: f32 = TRACK - 2.0 * style::SPACE_50;
const MARK_EMPTY: f32 = 2.0 * ((MARK_ROOM / 8.0 + 0.5) as u32) as f32;

/// One pill: its workspace's id, whether it is the current one, and its windows (each
/// one's id and picture, plain and on the accent).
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

/// A window's picture as drawn: its place from the pill's left end, its fade, and `gone`
/// once its window closed (it fades out where it was).
struct Picture {
    id: u64,
    pictures: [image::Handle; 2],
    x: Tween,
    fade: Tween,
    gone: bool,
}

/// A pill as drawn: its workspace, its gliding width, its dot's fade, its windows'
/// pictures.
struct Drawn {
    id: u64,
    width: Tween,
    dot: Tween,
    pictures: Vec<Picture>,
}

#[derive(Default)]
struct State {
    /// The accent's two ends, and where they go.
    pill: Option<(Tween, Tween, (f32, f32))>,
    slots: Vec<Drawn>,
    /// The workspace whose pill is under the pointer.
    over: Option<u64>,
    now: Option<Instant>,
}

/// A pill's width: its pictures and `INSIDE` at each end (one: the circle), a circle
/// when empty.
fn slot_width(windows: usize) -> f32 {
    match windows.min(MAX_PICTURES) {
        0 => TRACK,
        n => 2.0 * INSIDE + n as f32 * (PICTURE + APART) - APART,
    }
}

/// Each pill's left edge and width, from their widths, `GAP` apart.
fn stack(widths: impl Iterator<Item = f32>) -> Vec<(f32, f32)> {
    let mut x = 0.0;
    widths
        .map(|w| {
            x += w + GAP;
            (x - w - GAP, w)
        })
        .collect()
}

/// The pill whose room holds `x`: each reaches half way across the gaps, the ends to the
/// widget's edges.
fn hit(spots: &[(f32, f32)], width: f32, x: f32) -> Option<usize> {
    let last = spots.len().saturating_sub(1);
    spots.iter().enumerate().position(|(i, &(at, w))| {
        let from = if i == 0 { 0.0 } else { at - GAP / 2.0 };
        let to = if i == last { width } else { at + w + GAP / 2.0 };
        (from..to).contains(&x)
    })
}

impl<Message> Workspaces<'_, Message> {
    /// Where each pill is going.
    fn slots(&self) -> Vec<(f32, f32)> {
        stack(self.slots.iter().map(|s| slot_width(s.windows.len())))
    }

    /// Where each pill is now, mid-glide; a pill not yet drawn where it goes.
    fn drawn(&self, s: &State) -> Vec<(f32, f32)> {
        stack(self.slots.iter().map(|slot| match (s.slots.iter().find(|d| d.id == slot.id), s.now) {
            (Some(d), Some(now)) => d.width.value(now),
            _ => slot_width(slot.windows.len()),
        }))
    }

    fn width(&self, s: &State) -> f32 {
        self.drawn(s).last().map_or(0.0, |(x, w)| x + w)
    }

    /// The dots and window pictures, plain or in the accent's colours.
    fn draw_marks(&self, renderer: &mut Renderer, s: &State, now: Instant, b: Rectangle, lit: bool) {
        let c = &self.colours;
        for ((x, _), slot) in self.drawn(s).into_iter().zip(&self.slots) {
            let Some(d) = s.slots.iter().find(|d| d.id == slot.id) else { continue };
            let opacity = d.dot.value(now).clamp(0.0, 1.0);
            if opacity > 0.0 {
                let spot = Rectangle { x: b.x + x + (TRACK - MARK_EMPTY) / 2.0, y: b.y + (TRACK - MARK_EMPTY) / 2.0, width: MARK_EMPTY, height: MARK_EMPTY };
                let colour = if lit { c.on_primary } else { c.outline_variant };
                renderer.fill_quad(renderer::Quad { bounds: spot, border: border::rounded(MARK_EMPTY / 2.0), ..Default::default() }, Color { a: colour.a * opacity, ..colour });
            }
            for p in &d.pictures {
                let opacity = p.fade.value(now).clamp(0.0, 1.0);
                if opacity > 0.0 {
                    let spot = Rectangle { x: (b.x + x + p.x.value(now)).round(), y: b.y + (TRACK - PICTURE) / 2.0, width: PICTURE, height: PICTURE };
                    renderer.draw_image(image::Image { opacity, ..image::Image::new(p.pictures[lit as usize].clone()) }, spot, b);
                }
            }
        }
    }
}

/// A pill's pictures brought up to its windows: new ones fade in, closed ones fade out
/// where they were, the rest glide to their places.
fn follow(d: &mut Drawn, windows: &[(u64, &icon::Pair)], now: Instant) {
    for p in d.pictures.iter_mut().filter(|p| !p.gone && !windows.iter().any(|(id, _)| *id == p.id)) {
        p.gone = true;
        p.fade.go(0.0, now);
    }
    d.pictures.retain(|p| !p.gone || p.fade.moving(now));
    for (i, (id, pair)) in windows.iter().enumerate() {
        let x = INSIDE + i as f32 * (PICTURE + APART);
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
        // Each pill's width, dot and pictures follow its workspace; a pill seen for the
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
        // The accent to the current pill: the end leading the way on default-spatial, the
        // other trailing (`runAnim`). No workspace yet (a screen just plugged in): none.
        if let Some(&(x, w)) = self.slots.iter().position(|slot| slot.current).and_then(|i| self.slots().get(i).copied()).as_ref() {
            let to = (x, x + w);
            let (start, end, aim) = s.pill.get_or_insert_with(|| (Tween::new(to.0, motion::SPATIAL), Tween::new(to.1, motion::SPATIAL), to));
            if *aim != to {
                let back = to.0 < start.value(now);
                let (lead, trail) = (motion::SPATIAL, motion::SLOW);
                start.go_with(to.0, now, if back { lead } else { trail });
                end.go_with(to.1, now, if back { trail } else { lead });
                *aim = to;
            }
        }
        let pill = s.pill.as_ref().is_some_and(|(a, b, _)| a.moving(now) || b.moving(now));
        // A pill growing or shrinking moves what is right of them.
        let growing = s.slots.iter().any(|d| d.width.moving(now));
        if growing {
            shell.invalidate_layout();
        }
        let marks = s.slots.iter().any(|d| d.dot.moving(now) || d.pictures.iter().any(|p| p.x.moving(now) || p.fade.moving(now)));
        if pill || growing || marks {
            shell.request_redraw();
        }
        let b = layout.bounds();
        let spots = self.drawn(s);
        let under = cursor.position_in(b).and_then(|p| hit(&spots, b.width, p.x));
        let over = under.map(|i| self.slots[i].id);
        if over != s.over {
            s.over = over;
            shell.request_redraw();
        }
        if let (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(i)) = (event, under) {
            shell.publish((self.on_click)(self.slots[i].id));
            shell.capture_event();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let c = &self.colours;
        for ((x, w), slot) in self.drawn(s).into_iter().zip(&self.slots) {
            let bounds = Rectangle { x: b.x + x, width: w, ..b };
            let fill = if s.over == Some(slot.id) { mix(c.surface_container, c.on_surface, style::HOVER) } else { c.surface_container };
            renderer.fill_quad(renderer::Quad { bounds, border: border::rounded(style::CORNER_FULL), ..Default::default() }, fill);
        }
        let Some(now) = s.now else { return };
        self.draw_marks(renderer, s, now, b, false);
        let Some((start, end, _)) = &s.pill else { return };
        // Whole pixels: the CPU renderer redraws a shape's exact bounds.
        let (x0, x1) = ((b.x + start.value(now)).round(), (b.x + end.value(now)).round());
        let pill = Rectangle { x: x0, y: b.y, width: (x1 - x0).max(0.0), height: TRACK };
        renderer.with_layer(pill, |renderer| {
            let on = self.slots.iter().find(|slot| slot.current).is_some_and(|slot| s.over == Some(slot.id));
            let face = if on { mix(c.primary, c.on_primary, style::HOVER) } else { c.primary };
            renderer.fill_quad(renderer::Quad { bounds: pill, border: border::rounded(style::CORNER_FULL), ..Default::default() }, face);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pills_sit_apart_and_rooms_meet_half_way() {
        // Empty or one window: a circle, the picture centred; two: `INSIDE` each side, as
        // far as over and under the pictures.
        assert_eq!((slot_width(0), slot_width(1)), (TRACK, TRACK));
        assert_eq!(2.0 * INSIDE + PICTURE, TRACK);
        assert_eq!(slot_width(2), 2.0 * INSIDE + 2.0 * PICTURE + APART);
        let spots = stack([slot_width(2), slot_width(0)].into_iter());
        assert_eq!(spots, vec![(0.0, slot_width(2)), (slot_width(2) + GAP, TRACK)]);
        let width = spots[1].0 + spots[1].1;
        // The gap's left half goes to the first pill, its right half to the second.
        assert_eq!(hit(&spots, width, slot_width(2) + GAP / 2.0 - 0.5), Some(0));
        assert_eq!(hit(&spots, width, slot_width(2) + GAP / 2.0 + 0.5), Some(1));
        assert_eq!(hit(&spots, width, width), None);
    }
}
