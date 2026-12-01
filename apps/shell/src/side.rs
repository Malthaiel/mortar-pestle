//! The right side's sizes (M&P Shell plan, step 6; Caelestia's sidebar since Caelestia
//! Menus step 3): every part on the right of the bar menu's sheet (`popout.rs`) is this
//! wide, the bell's notices list (`notices_list.rs`, Right Panel Split step 1), the pop-ups
//! and the tools from the bottom-right corner (`recorder.rs`, step 2), its boxes 16 from
//! its edge (`drawer::PAD`). Step 3 brings the right panel back here (Notes | Browser).
//! The hand-drawn side panel (the recorder over the switches, its strip pills) went in
//! step 2: the tools are ordinary iced parts now.

use iced::widget::image;

use crate::colours::Colours;
use crate::{icon, style};

/// The panel's width: Caelestia's `sizes.sidebar.width` (its notices' too).
pub const WIDTH: f32 = crate::popups::WIDTH;

/// The panel's insides: `WIDTH` less its padding (the music box's, `drawer::PAD`).
pub fn inside() -> f32 {
    WIDTH - 2.0 * mp_ui::drawer::PAD
}

/// A picture plain and lit (both `ink`), at the button size.
pub fn pair(svg: &[u8], c: &Colours) -> [image::Handle; 2] {
    [icon::svg(svg, style::ICON, c.on_surface), icon::svg(svg, style::ICON, c.on_surface)]
}
