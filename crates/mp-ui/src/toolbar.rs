//! Apple's toolbar (the Apple Sheet's `Bars/Toolbar`, Apple Look steps 5 and 6, his picks
//! 2026-12-09): a window's top row, `TALL`, its groups `GAP` apart and from its ends
//! (`Spacers`); its picture buttons faceless till pointed at (the side rows' pointer
//! patch, `rail::look`). Files' toolbar first, moved here when Notes took it too.

use iced::advanced::image::{self as img, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::widget::{container, image};
use iced::{Color, Element, Rectangle, Renderer, border};

use crate::colours::{Colours, apple};
use crate::icon::Pair;
use crate::press;
use crate::rail;

/// The bar's height (`Standard`: 52).
pub const TALL: f32 = 52.0;
/// Between groups and to the bar's ends (`Spacers - Regular`: 14).
pub const GAP: f32 = 14.0;
/// A picture button: 34 wide (`Symbol Button`), the HIG's 28 tall (macOS controls), the
/// picture 16 (the symbol's box).
pub const WIDE: f32 = 34.0;
/// A control's height in the bar (the HIG's macOS controls: 28): a button, a word piece.
pub const BUTTON: f32 = 28.0;
pub const PICTURE: u32 = 16;

/// A picture button (`Symbol Button - Enabled`): the picture in Apple's secondary grey;
/// with nowhere to go (`on` none), greyed.
pub fn button<'a, M: Clone + 'a>(pair: &Pair, on: Option<M>, c: &Colours) -> Element<'a, M> {
    let ink = if on.is_some() { c.secondary_label() } else { c.greyed().1 };
    let picture = image(pair.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32);
    press::button(container(picture).center_x(WIDE).center_y(BUTTON), rail::look(Color::TRANSPARENT, rail::CORNER, c), on).width(press::Width::Shrink).into()
}

/// `button` painted by hand at `b` (`WIDE` x `BUTTON`; the strip's notices list, which
/// draws itself): the pointer's patch while `over`, the pick's patch while `lit` (a
/// button that stays on: the list's pin), `picture` (`PICTURE` big, tinted
/// `secondary_label` by the caller) in its middle, all faded by `alpha`.
#[allow(clippy::too_many_arguments)]
pub fn paint(renderer: &mut Renderer, b: Rectangle, picture: &image::Handle, over: bool, lit: bool, alpha: f32, clip: Rectangle, c: &Colours) {
    let patch = |renderer: &mut Renderer, face: Color| {
        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(rail::CORNER), ..Default::default() }, face.scale_alpha(alpha));
    };
    if lit {
        patch(renderer, rail::patch(c));
    }
    if over {
        // `rail::look`'s pointer patch: Apple's tertiary fill.
        patch(renderer, c.grey(apple::FILL_TERTIARY));
    }
    let side = PICTURE as f32;
    let spot = Rectangle { x: b.x + ((b.width - side) / 2.0).round(), y: b.y + ((b.height - side) / 2.0).round(), width: side, height: side };
    renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(picture.clone()) }, spot, clip);
}
