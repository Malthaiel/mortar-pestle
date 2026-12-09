//! Apple's toolbar (the Apple Sheet's `Bars/Toolbar`, Apple Look steps 5 and 6, his picks
//! 2026-12-09): a window's top row, `TALL`, its groups `GAP` apart and from its ends
//! (`Spacers`); its picture buttons faceless till pointed at (the side rows' pointer
//! patch, `rail::look`). Files' toolbar first, moved here when Notes took it too.

use iced::widget::{container, image};
use iced::{Color, Element};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::press;
use crate::rail;

/// The bar's height (`Standard`: 52).
pub const TALL: f32 = 52.0;
/// Between groups and to the bar's ends (`Spacers - Regular`: 14).
pub const GAP: f32 = 14.0;
/// A picture button: 34 wide (`Symbol Button`), the HIG's 28 tall (macOS controls), the
/// picture 16 (the symbol's box).
const WIDE: f32 = 34.0;
/// A control's height in the bar (the HIG's macOS controls: 28): a button, a word piece.
pub const BUTTON: f32 = 28.0;
const PICTURE: u32 = 16;

/// A picture button (`Symbol Button - Enabled`): the picture in Apple's secondary grey;
/// with nowhere to go (`on` none), greyed.
pub fn button<'a, M: Clone + 'a>(pair: &Pair, on: Option<M>, c: &Colours) -> Element<'a, M> {
    let ink = if on.is_some() { c.secondary_label() } else { c.greyed().1 };
    let picture = image(pair.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32);
    press::button(container(picture).center_x(WIDE).center_y(BUTTON), rail::look(Color::TRANSPARENT, rail::CORNER, c), on).width(press::Width::Shrink).into()
}
