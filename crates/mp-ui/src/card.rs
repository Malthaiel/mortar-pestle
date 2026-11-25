//! A panel's section (the music box's album, songs, playing bar, wall and artist's page;
//! the calendar's boxes): a flat `ground` card on the panel's `frame`, no line, no
//! shadow (Search Look step 4, his pick 10: Search's page on its frame), corner
//! `style::SECTION_CORNER`, `style::SECTION_GAP` apart.

use iced::border;
use iced::widget::{Container, container};

use crate::colours::Colours;
use crate::style::SECTION_CORNER;

/// `inside` (sized and padded by the caller) on the section's card.
pub fn section<'a, Message: 'a>(inside: Container<'a, Message>, c: &Colours) -> Container<'a, Message> {
    let ground = c.ground;
    inside.style(move |_| container::Style { background: Some(ground.into()), border: border::rounded(SECTION_CORNER), ..Default::default() })
}
