//! Material's elevation (the Material Sheet's Elevation; Material Look step 2, item 8):
//! a raised card casts two black shadows, a key one at 0.3 and a softer ambient one at
//! 0.15 that is also spread wider (material-web `elevation/internal/_elevation.scss`).
//! A dialog sits at `DIALOG` (`DialogTokens.ContainerElevation`). A menu casts Apple's
//! two shadows instead (`MENU`, Apple Look menus step, 2026-12-09: the Apple Sheet's
//! `Menu/x/Menu Backing`), each at its own strength.
//!
//! iced draws one shadow a box and none spread, so the ambient one is cast by a
//! see-through box `spread` larger all round, its corners grown as much: a spread
//! shadow is the shadow of the grown box (CSS `box-shadow`). Our `iced_tiny_skia` lays
//! that box's hidden middle flat, so it costs about what the card's own shadow does
//! (his pick 2026-11-30: exact, with the spread). `raised` for a laid-out card (the `ask`
//! cards, the drop menus), `draw` for one painted by hand (a lifted drag row).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::{Background, Color, Element, Event, Length, Padding, Rectangle, Renderer, Shadow, Size, Theme, Vector, border};

/// One level: the key shadow (down, blur) and the ambient one (down, blur, spread), each
/// black at its `alpha` (key, ambient).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    key: [f32; 2],
    ambient: [f32; 3],
    alpha: [f32; 2],
}

const KEY_ALPHA: f32 = 0.3;
const AMBIENT_ALPHA: f32 = 0.15;
const MATERIAL: [f32; 2] = [KEY_ALPHA, AMBIENT_ALPHA];

pub const LEVEL_0: Level = Level { key: [0.0, 0.0], ambient: [0.0, 0.0, 0.0], alpha: MATERIAL };
pub const LEVEL_1: Level = Level { key: [1.0, 2.0], ambient: [1.0, 3.0, 1.0], alpha: MATERIAL };
pub const LEVEL_2: Level = Level { key: [1.0, 2.0], ambient: [2.0, 6.0, 2.0], alpha: MATERIAL };
pub const LEVEL_3: Level = Level { key: [1.0, 3.0], ambient: [4.0, 8.0, 3.0], alpha: MATERIAL };
pub const LEVEL_4: Level = Level { key: [2.0, 3.0], ambient: [6.0, 10.0, 4.0], alpha: MATERIAL };
pub const LEVEL_5: Level = Level { key: [4.0, 4.0], ambient: [8.0, 12.0, 6.0], alpha: MATERIAL };
/// Apple's menu (`Menu/x/Menu Backing` `Shadows`): 2 down 4 soft at 15%, and 8 down 15
/// soft 6 wider at 18%.
pub const MENU: Level = Level { key: [2.0, 4.0], ambient: [8.0, 15.0, 6.0], alpha: [0.15, 0.18] };
pub const DIALOG: Level = LEVEL_3;

impl Level {
    /// How far its shadows reach past the card on each side, as tiny-skia draws one
    /// (`blur` round its box, moved `down`): the room a surface leaves round its card.
    pub fn reach(self) -> Padding {
        let ([kd, kb], [ad, ab, s]) = (self.key, self.ambient);
        let side = kb.max(ab + s);
        Padding { top: (kb - kd).max(ab + s - ad), right: side, bottom: (kb + kd).max(ab + s + ad), left: side }
    }
}

/// A card at `bounds`, corners `radius` (one for all, or each its own), filled `face`,
/// with `level`'s two shadows.
pub fn draw(renderer: &mut Renderer, bounds: Rectangle, radius: impl Into<border::Radius>, face: impl Into<Background>, level: Level) {
    let radius: border::Radius = radius.into();
    let ([kd, kb], [ad, ab, s]) = (level.key, level.ambient);
    let black = |a: f32| Color { a, ..Color::BLACK };
    let [key_alpha, ambient_alpha] = level.alpha;
    let ambient = Shadow { color: black(ambient_alpha), offset: Vector::new(0.0, ad), blur_radius: ab };
    let key = Shadow { color: black(key_alpha), offset: Vector::new(0.0, kd), blur_radius: kb };
    // CSS grows the corner by the spread too (each of ours is rounder than its spread).
    let spread = border::Radius { top_left: radius.top_left + s, top_right: radius.top_right + s, bottom_right: radius.bottom_right + s, bottom_left: radius.bottom_left + s };
    renderer.fill_quad(renderer::Quad { bounds: bounds.expand(s), border: border::rounded(spread), shadow: ambient, ..Default::default() }, Color::TRANSPARENT);
    renderer.fill_quad(renderer::Quad { bounds, border: border::rounded(radius), shadow: key, ..Default::default() }, face);
}

/// `inside` (laid out as it is, its own padding) on a card of `face`, corners `radius`,
/// raised to `level`.
pub fn raised<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, face: Color, radius: impl Into<border::Radius>, level: Level) -> Element<'a, Message> {
    Element::new(Raised { inside: inside.into(), face, radius: radius.into(), level })
}

struct Raised<'a, Message> {
    inside: Element<'a, Message>,
    face: Color,
    radius: border::Radius,
    level: Level,
}

impl<Message> Widget<Message, Theme, Renderer> for Raised<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inside)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inside));
    }

    fn size(&self) -> Size<Length> {
        self.inside.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.inside.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        self.inside.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        draw(renderer, layout.bounds(), self.radius, self.face, self.level);
        self.inside.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.inside.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.inside.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.inside.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_holds_both_shadows() {
        // Level 3: key 1 down, 3 soft; ambient 4 down, 8 soft, 3 wider.
        assert_eq!(DIALOG.reach(), Padding { top: 7.0, right: 11.0, bottom: 15.0, left: 11.0 });
        assert_eq!(LEVEL_0.reach(), Padding::ZERO);
    }
}
