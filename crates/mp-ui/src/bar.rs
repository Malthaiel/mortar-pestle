//! The default button bar, used wherever buttons sit in a pill (his call
//! 2026-10-31: one component copied everywhere, the strip's size): a track 40 thick
//! (`STRIP_PILL`), fully round (Caelestia's tabs, `style::CORNER_FULL`), its items a gap-1 apart and a
//! gap-1 in from each end, the accent pill 32 thick (`SLOT`: the track less a gap-1 each
//! side) resting on one item or none, the hovered one under Noctalia's patch
//! (`pill::Highlight`). Down a column (the strip) or across a row (the music
//! box). The track `wash` and the pick on it `ground`, as Search's segmented control
//! (Search Look); `.on(c.ground)` for a track the card's own colour (the music box's
//! bars), the pick then `wash`. A `.lead` sits in the track before
//! the items, out of the pill's reach (the music box's search boxes); with no items
//! it is the whole bar, a gap-1 in from each end. A `.tail` the same, after them (the
//! internet's search box, Home before it: Windows' `LibrarySearchBar`).
//!
//! ```ignore
//! Bar::new(plain, lit, Some(0), held, &colours).across().on(colours.frame)
//! ```
//! `plain` and `lit` are the same items drawn plain (taking the pointer) and picked
//! (`ink`); each item `SLOT` thick across the bar (`icon` makes one).

use iced::widget::{column, container, image, row, text};
use iced::{Alignment, Color, Element, Padding, border};

use crate::colours::Colours;
use crate::pill::Highlight;
use crate::style::{BODY, DISABLED, SPACE_50, SPACE_100, ICON, LINE_TIGHT, CORNER_FULL, STRIP_PILL};

/// The track's thickness.
pub const THICK: f32 = STRIP_PILL;
/// An item's thickness, and the accent pill's.
pub const SLOT: f32 = THICK - 2.0 * SPACE_50;

pub struct Bar<'a, Message> {
    plain: Vec<Element<'a, Message>>,
    lit: Vec<Element<'a, Message>>,
    rest: Option<usize>,
    held: Option<usize>,
    colours: Colours,
    track: Color,
    across: bool,
    lead: Option<Element<'a, Message>>,
    tail: Option<Element<'a, Message>>,
    skip: Vec<usize>,
}

impl<'a, Message: 'a> Bar<'a, Message> {
    /// `rest`: the item the accent pill rests on (none: no pill);
    /// `held`: the item whose menu shows.
    pub fn new(plain: Vec<Element<'a, Message>>, lit: Vec<Element<'a, Message>>, rest: Option<usize>, held: Option<usize>, c: &Colours) -> Self {
        Self { plain, lit, rest, held, colours: *c, track: c.secondary_container, across: false, lead: None, tail: None, skip: Vec::new() }
    }

    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }

    pub fn on(mut self, track: Color) -> Self {
        self.track = track;
        self
    }

    pub fn lead(mut self, lead: impl Into<Element<'a, Message>>) -> Self {
        self.lead = Some(lead.into());
        self
    }

    pub fn tail(mut self, tail: impl Into<Element<'a, Message>>) -> Self {
        self.tail = Some(tail.into());
        self
    }

    /// Items greyed out: no hover patch on them (draw them `faded`, with no
    /// press).
    pub fn skip(mut self, skip: Vec<usize>) -> Self {
        self.skip = skip;
        self
    }
}

/// An icon item: the picture centred in a `SLOT` square.
pub fn icon<'a, Message: 'a>(picture: image::Handle) -> Element<'a, Message> {
    container(image(picture).width(ICON as f32).height(ICON as f32)).center(SLOT).into()
}

/// An icon item out of reach: its plain picture at Material's `DISABLED`, the same in
/// both copies.
pub fn faded<'a, Message: 'a>(picture: image::Handle) -> Element<'a, Message> {
    container(image(picture).width(ICON as f32).height(ICON as f32).opacity(DISABLED)).center(SLOT).into()
}

/// A word item: `words` in `colour`, 8 each side, `SLOT` thick, on one line (the File
/// Explorer's Undo and path pieces, Settings' choices); out of reach, `colour` at `DISABLED`.
pub fn word<'a, Message: 'a>(words: impl text::IntoFragment<'a>, colour: Color) -> Element<'a, Message> {
    container(text(words).size(BODY).line_height(LINE_TIGHT).color(colour).wrapping(text::Wrapping::None)).padding([0.0, SPACE_100]).height(SLOT).align_y(Alignment::Center).into()
}

impl<'a, Message: 'a> From<Bar<'a, Message>> for Element<'a, Message> {
    fn from(b: Bar<'a, Message>) -> Self {
        let across = b.across;
        let alone = b.plain.is_empty();
        let line = |items: Vec<Element<'a, Message>>| -> Element<'a, Message> {
            if across { row(items).spacing(SPACE_50).padding([0.0, SPACE_50]).align_y(Alignment::Center).into() } else { column(items).spacing(SPACE_50).padding([SPACE_50, 0.0]).align_x(Alignment::Center).into() }
        };
        // The pick stands off its track: `ground` on Search's `wash` track, `wash` on the card.
        let c = b.colours;
        let pick = if b.track == c.surface_container { c.secondary_container } else { c.surface_container };
        let mut pill = Highlight::new(line(b.plain), line(b.lit), b.rest, b.held, &c).accent(pick).thick(SLOT).skip(b.skip);
        if across {
            pill = pill.across();
        }
        let content: Element<'a, Message> = match b.lead {
            Some(lead) if alone => container(lead).padding(if across { [0.0, SPACE_50] } else { [SPACE_50, 0.0] }).into(),
            Some(lead) if across => row![container(lead).padding(Padding { left: SPACE_50, ..Padding::ZERO }), pill].align_y(Alignment::Center).into(),
            Some(lead) => column![container(lead).padding(Padding { top: SPACE_50, ..Padding::ZERO }), pill].align_x(Alignment::Center).into(),
            None => pill.into(),
        };
        let content: Element<'a, Message> = match b.tail {
            Some(tail) if across => row![content, container(tail).padding(Padding { right: SPACE_50, ..Padding::ZERO })].align_y(Alignment::Center).into(),
            Some(tail) => column![content, container(tail).padding(Padding { bottom: SPACE_50, ..Padding::ZERO })].align_x(Alignment::Center).into(),
            None => content,
        };
        let track = b.track;
        let bar = container(content).style(move |_| container::Style { background: Some(track.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
        if across { bar.height(THICK).align_y(Alignment::Center).into() } else { bar.width(THICK).align_x(Alignment::Center).into() }
    }
}
