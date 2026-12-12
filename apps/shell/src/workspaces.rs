//! The top bar's left end: a cell per niri workspace on the screen, in niri's order, as a
//! Mac's menu bar items (Apple Look step 13, his picks 2026-12-09): no boxes, the cells
//! touching, each `BAR_IN` past what it holds (macOS 27's items, 9, step 18). A cell holds a picture
//! for each of its windows by what its program is (Caelestia's `getAppCategoryIcon`,
//! `category.rs`; his ask 2026-11-21), up to `MAX_PICTURES`, `BAR_PAD` apart; an empty
//! workspace holds Caelestia's small dot (`MARK_EMPTY`), fading out as its first window
//! comes and in as its last goes. A new picture fades in, a closed one fades where it
//! was, the rest glide, and the cell grows or shrinks (`motion::SPATIAL`). Pictures and
//! dot in the bar's ink and Apple's tertiary grey. The current workspace sits on the same
//! patch as an open menu bar item (`patch`: `style::BAR_PATCH_OUT` past its cell, round
//! ends, Apple's measured strength; step 18, his pick 2026-12-11; the side lists'
//! `rail::patch` at step 13, the whole accent pill of 2026-11-22 before), which slides
//! to the next current cell, both ends on Search's glide (his pick "plain slide"
//! 2026-12-09). No hover look (a Mac's bar has none, his pick). Each cell is its own
//! click room; a press goes to its workspace (on press, his pick 2026-12-03, the
//! quickest jump). The widget leaves `BAR_PATCH_OUT` past the cells at both ends, so the
//! patch stays inside it. Before step 13: Caelestia's pills, one per workspace, round
//! grey boxes 8 apart, the current one whole `accent`.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, border, window};
use mp_ui::colours::apple;

use crate::motion::{self, Tween};
use crate::style;

/// A cell: the bar's height.
const TRACK: f32 = style::BAR;
/// The patch past a cell's sides, and the room the widget leaves past its cells.
const OUT: f32 = style::BAR_PATCH_OUT;
/// A window's picture, the bar's.
const PICTURE: f32 = style::BAR_ICON as f32;
/// The pictures `BAR_PAD` apart (his ask 2026-11-21: "i dont like how cramped the
/// workspaces icons are"; Caelestia packs them), `BAR_IN` from the cell's ends (Apple's
/// item).
const APART: f32 = style::BAR_PAD;
const INSIDE: f32 = style::BAR_IN;
/// Caelestia's `maxWindowIcons`.
const MAX_PICTURES: usize = 5;
/// An empty workspace's dot: 6, the size it had in the 32 pills (ours, Apple has no
/// workspaces); even, so it sits centred on whole dots in the 34 cell and 24 bar.
const MARK_EMPTY: f32 = 6.0;

/// The patch behind the current workspace and an open menu bar item (`main.rs`): the
/// bar's ink at Apple's measured strength (`style::BAR_PATCH_DARK` / `_LIGHT`), `dark`
/// the wallpaper under the bar (`main.rs` `dark_ground`).
pub fn patch(ink: Color, dark: bool) -> Color {
    Color { a: if dark { style::BAR_PATCH_DARK } else { style::BAR_PATCH_LIGHT }, ..ink }
}

/// One cell: its workspace's id, whether it is the current one, and its windows (each
/// one's id and picture).
pub struct Slot {
    pub id: u64,
    pub current: bool,
    pub windows: Vec<(u64, char)>,
}

impl Slot {
    /// Its dot's strength: shown while it has no windows.
    fn dot(&self) -> f32 {
        self.windows.is_empty() as u8 as f32
    }
}

pub struct Workspaces<'a, Message> {
    pub slots: Vec<Slot>,
    /// The bar's ink and whether the wallpaper under it is dark (`main.rs` `bar_ink`).
    pub ink: Color,
    pub dark: bool,
    pub on_click: Box<dyn Fn(u64) -> Message + 'a>,
}

/// A window's picture as drawn: its place from the pill's left end, its fade, and `gone`
/// once its window closed (it fades out where it was).
struct Picture {
    id: u64,
    picture: char,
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
    /// The patch's two ends, and where they go.
    pill: Option<(Tween, Tween, (f32, f32))>,
    slots: Vec<Drawn>,
    now: Option<Instant>,
}

/// A cell's width: its pictures and `INSIDE` at each end; empty, as wide as one picture's
/// (macOS 27's 34 item).
fn slot_width(windows: usize) -> f32 {
    match windows.min(MAX_PICTURES) {
        0 => PICTURE + 2.0 * INSIDE,
        n => 2.0 * INSIDE + n as f32 * (PICTURE + APART) - APART,
    }
}

/// Each cell's left edge and width, touching, from `OUT` in.
fn stack(widths: impl Iterator<Item = f32>) -> Vec<(f32, f32)> {
    let mut x = OUT;
    widths
        .map(|w| {
            x += w;
            (x - w, w)
        })
        .collect()
}

/// The cell whose room holds `x`: its own, the ends reaching to the widget's edges.
fn hit(spots: &[(f32, f32)], width: f32, x: f32) -> Option<usize> {
    let last = spots.len().saturating_sub(1);
    spots.iter().enumerate().position(|(i, &(at, w))| {
        let from = if i == 0 { 0.0 } else { at };
        let to = if i == last { width } else { at + w };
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
        self.drawn(s).last().map_or(0.0, |(x, w)| x + w + OUT)
    }

    /// The dots and window pictures.
    fn draw_marks(&self, renderer: &mut Renderer, s: &State, now: Instant, b: Rectangle) {
        for ((x, _), slot) in self.drawn(s).into_iter().zip(&self.slots) {
            let Some(d) = s.slots.iter().find(|d| d.id == slot.id) else { continue };
            let opacity = d.dot.value(now).clamp(0.0, 1.0);
            if opacity > 0.0 {
                let spot = Rectangle { x: b.x + x + (slot_width(0) - MARK_EMPTY) / 2.0, y: b.y + (TRACK - MARK_EMPTY) / 2.0, width: MARK_EMPTY, height: MARK_EMPTY };
                let colour = Color { a: apple::TERTIARY_LABEL, ..self.ink };
                renderer.fill_quad(renderer::Quad { bounds: spot, border: border::rounded(MARK_EMPTY / 2.0), ..Default::default() }, Color { a: colour.a * opacity, ..colour });
            }
            for p in &d.pictures {
                let opacity = p.fade.value(now).clamp(0.0, 1.0);
                if opacity > 0.0 {
                    // Apple's symbol on the bar's words' line (`main.rs`' items, centred).
                    let at = Point::new((b.x + x + p.x.value(now)).round(), b.y + (TRACK - style::BAR_TEXT.line) / 2.0);
                    mp_ui::symbol::paint(renderer, p.picture, style::BAR_TEXT, PICTURE, at, self.ink.scale_alpha(opacity), b);
                }
            }
        }
    }
}

/// A pill's pictures brought up to its windows: new ones fade in, closed ones fade out
/// where they were, the rest glide to their places.
fn follow(d: &mut Drawn, windows: &[(u64, char)], now: Instant) {
    for p in d.pictures.iter_mut().filter(|p| !p.gone && !windows.iter().any(|(id, _)| *id == p.id)) {
        p.gone = true;
        p.fade.go(0.0, now);
    }
    d.pictures.retain(|p| !p.gone || p.fade.moving(now));
    for (i, (id, picture)) in windows.iter().enumerate() {
        let x = INSIDE + i as f32 * (PICTURE + APART);
        let picture = *picture;
        match d.pictures.iter_mut().find(|p| !p.gone && p.id == *id) {
            Some(p) => {
                p.x.go(x, now);
                p.picture = picture;
            }
            None => {
                let mut fade = Tween::new(0.0, motion::EFFECTS);
                fade.go(1.0, now);
                d.pictures.push(Picture { id: *id, picture, x: Tween::new(x, motion::SPATIAL), fade, gone: false });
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
        // The patch to the current cell, `OUT` past its sides, both ends on the glide. No
        // workspace yet (a screen just plugged in): none.
        if let Some(&(x, w)) = self.slots.iter().position(|slot| slot.current).and_then(|i| self.slots().get(i).copied()).as_ref() {
            let to = (x - OUT, x + w + OUT);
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
        if let (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(i)) = (event, under) {
            shell.publish((self.on_click)(self.slots[i].id));
            shell.capture_event();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let Some(now) = s.now else { return };
        // The patch under the pictures, on whole pixels (the CPU renderer redraws a
        // shape's exact bounds).
        if let Some((start, end, _)) = &s.pill {
            let (x0, x1) = ((b.x + start.value(now)).round(), (b.x + end.value(now)).round());
            let patch = Rectangle { x: x0, y: b.y, width: (x1 - x0).max(0.0), height: TRACK };
            renderer.fill_quad(renderer::Quad { bounds: patch, border: border::rounded(style::BAR_CORNER), ..Default::default() }, self::patch(self.ink, self.dark));
        }
        self.draw_marks(renderer, s, now, b);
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
    fn cells_touch_and_rooms_are_their_own() {
        // Empty or one window: macOS 27's 34 item, the picture or dot centred.
        assert_eq!((slot_width(0), slot_width(1)), (34.0, 34.0));
        assert_eq!(slot_width(2), 2.0 * INSIDE + 2.0 * PICTURE + APART);
        let spots = stack([slot_width(2), slot_width(0)].into_iter());
        assert_eq!(spots, vec![(OUT, slot_width(2)), (OUT + slot_width(2), slot_width(0))]);
        let width = spots[1].0 + spots[1].1 + OUT;
        // Touching cells: the line between them belongs to the second; the ends reach the
        // widget's edges, where the patch's room is.
        assert_eq!(hit(&spots, width, OUT + slot_width(2) - 0.5), Some(0));
        assert_eq!(hit(&spots, width, OUT + slot_width(2)), Some(1));
        assert_eq!(hit(&spots, width, 0.0), Some(0));
        assert_eq!(hit(&spots, width, width), None);
        // The dot and picture leave even room in the cell and bar, so both sit on whole dots.
        for room in [slot_width(0) - MARK_EMPTY, TRACK - MARK_EMPTY, slot_width(1) - PICTURE, TRACK - PICTURE] {
            assert_eq!(room % 2.0, 0.0);
        }
    }
}
