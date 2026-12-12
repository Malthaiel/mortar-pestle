//! The rulebook: since 2026-12-09 Apple's flat macOS 15 (Apple Look, his picks; every
//! number in the vault's Apple Sheet, `Knowledge/Mortar & Pestle/Reference/Apple
//! Sheet.md`), moving over part by part: the font and the motion first, every app at once
//! (step 2; the font SF Pro since chat 25, his pick 2026-12-11: Apple's static Text and
//! Display faces at their own weights, Apple's tracking for each size). A part not yet redone keeps Material 3
//! Expressive's sizes (Material Look, 2026-11-30, the vault's Material Sheet). Before
//! it the Search browser's look (Search Look, 2026-11-20: its colours; the corners
//! Caelestia's since step 4); the sizes not yet moved still those
//! of hooxoo's Noctalia setup (Noctalia Look, his picks 2026-11-08), measured on its
//! picture (2560x1440 at 1:1) and Noctalia's own code numbers (`noctalia-dev/noctalia`
//! at `2f3e3c4f`, `lib/ui/style.h`), as the repo's CLAUDE.md § Native UI rulebook
//! lists them. More than three of a kind where Noctalia has more (his pick). Every
//! size, weight, gap and corner the apps draw comes from here; colours come from
//! mp-theme's `colours.toml` (`colours.rs`). A value not here gets asked for,
//! never invented.

use iced::Font;
use iced::font::Weight;

/// A text style: Apple's (`apple`, the Apple Sheet's Text styles) or one of Material's
/// type roles (the Material Sheet's Type scale, Compose's `TypeScaleTokens`): its size
/// and line height in pixels, and its weight. No letter spacing of its own: SF Pro's
/// tracking for the size, as a Mac spaces it (`patches/iced_graphics` `to_attributes`,
/// Apple Look chat 26). Each part takes Apple's
/// text style in its own Apple Look step; `font()` is what it draws with. Every Material
/// weight Regular since Apple Look step 2 (his pick 2026-12-09, "Regular as Apple names
/// it"; Material's Medium roles before).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Role {
    pub size: f32,
    pub line: f32,
    pub weight: Weight,
}

impl Role {
    const fn new(size: f32, line: f32, weight: Weight) -> Self {
        Self { size, line, weight }
    }

    /// The apps' font (`crate::FONT`) at the role's weight.
    pub const fn font(self) -> Font {
        Font { weight: self.weight, ..crate::FONT }
    }
}

pub const DISPLAY_LARGE: Role = Role::new(57.0, 64.0, Weight::Normal);
pub const DISPLAY_MEDIUM: Role = Role::new(45.0, 52.0, Weight::Normal);
pub const DISPLAY_SMALL: Role = Role::new(36.0, 44.0, Weight::Normal);
pub const HEADLINE_LARGE: Role = Role::new(32.0, 40.0, Weight::Normal);
pub const HEADLINE_MEDIUM: Role = Role::new(28.0, 36.0, Weight::Normal);
pub const HEADLINE_SMALL: Role = Role::new(24.0, 32.0, Weight::Normal);
pub const TITLE_LARGE: Role = Role::new(22.0, 28.0, Weight::Normal);
pub const TITLE_MEDIUM: Role = Role::new(16.0, 24.0, Weight::Normal);
pub const TITLE_SMALL: Role = Role::new(14.0, 20.0, Weight::Normal);
pub const BODY_LARGE: Role = Role::new(16.0, 24.0, Weight::Normal);
pub const BODY_MEDIUM: Role = Role::new(14.0, 20.0, Weight::Normal);
pub const BODY_SMALL: Role = Role::new(12.0, 16.0, Weight::Normal);
pub const LABEL_LARGE: Role = Role::new(14.0, 20.0, Weight::Normal);
pub const LABEL_MEDIUM: Role = Role::new(12.0, 16.0, Weight::Normal);
pub const LABEL_SMALL: Role = Role::new(11.0, 16.0, Weight::Normal);

/// Apple's macOS text styles (Apple Look step 2b; the Apple Sheet's Text styles: the
/// kit's rows and the HIG's macOS table give the same sizes and line heights), each with
/// its emphasized twin (`_EMPHASIZED`, what `.bold()` gives the style on a Mac). Sizes
/// and lines in pixels, as Apple's points at 1x. Their own module while Material's
/// roles hold `BODY` / `TITLE`: a part takes these at its own Apple step, then
/// Material's go. The weights name Apple's, drawn as the font's own (`WEIGHT`); the
/// letter spacing the font's own. The two captions take the HIG's weights (changed
/// 2025-12-16; the kit has Caption 1's twin Semibold and Caption 2 Regular).
pub mod apple {
    use super::{Role, Weight};

    pub const LARGE_TITLE: Role = Role::new(26.0, 32.0, Weight::Normal);
    pub const LARGE_TITLE_EMPHASIZED: Role = Role::new(26.0, 32.0, Weight::Bold);
    pub const TITLE_1: Role = Role::new(22.0, 26.0, Weight::Normal);
    pub const TITLE_1_EMPHASIZED: Role = Role::new(22.0, 26.0, Weight::Bold);
    pub const TITLE_2: Role = Role::new(17.0, 22.0, Weight::Normal);
    pub const TITLE_2_EMPHASIZED: Role = Role::new(17.0, 22.0, Weight::Bold);
    pub const TITLE_3: Role = Role::new(15.0, 20.0, Weight::Normal);
    pub const TITLE_3_EMPHASIZED: Role = Role::new(15.0, 20.0, Weight::Semibold);
    pub const HEADLINE: Role = Role::new(13.0, 16.0, Weight::Bold);
    /// Apple's Heavy is 800, iced's `ExtraBold`.
    pub const HEADLINE_EMPHASIZED: Role = Role::new(13.0, 16.0, Weight::ExtraBold);
    /// The Mac's default text size (the HIG: 13, at least 10).
    pub const BODY: Role = Role::new(13.0, 16.0, Weight::Normal);
    pub const BODY_EMPHASIZED: Role = Role::new(13.0, 16.0, Weight::Semibold);
    pub const CALLOUT: Role = Role::new(12.0, 15.0, Weight::Normal);
    pub const CALLOUT_EMPHASIZED: Role = Role::new(12.0, 15.0, Weight::Semibold);
    pub const SUBHEADLINE: Role = Role::new(11.0, 14.0, Weight::Normal);
    pub const SUBHEADLINE_EMPHASIZED: Role = Role::new(11.0, 14.0, Weight::Semibold);
    pub const FOOTNOTE: Role = Role::new(10.0, 13.0, Weight::Normal);
    pub const FOOTNOTE_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Semibold);
    pub const CAPTION_1: Role = Role::new(10.0, 13.0, Weight::Normal);
    pub const CAPTION_1_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Medium);
    pub const CAPTION_2: Role = Role::new(10.0, 13.0, Weight::Medium);
    pub const CAPTION_2_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Semibold);
    /// The macOS 27 kit's side list `Section Header` words: Bold 11 on 14 (`rail::title`).
    pub const SECTION_HEADER: Role = Role::new(11.0, 14.0, Weight::Bold);

    /// Apple's shared size list (Apple Look step 15, his pick 2026-12-11): the kit's
    /// variables every control reads by name (the Apple Sheet's "Sizes (the kit)"
    /// table), at the Medium step, for every app. A part's own numbers (a row's height,
    /// a box's corner) stay beside the part. Each `kit:` line names the variable:
    /// `apple_sheet.py` fails its run when a number here differs from the sheet.
    pub mod size {
        /// kit: Global/Height
        pub const HEIGHT: f32 = 24.0;
        /// kit: Global/Radius
        pub const RADIUS: f32 = 6.0;
        /// kit: Button/Padding - Horizontal
        pub const BUTTON_PAD: f32 = 16.0;
        /// kit: Fields/Inset - Left
        pub const FIELD_INSET: f32 = 8.0;
        /// kit: Menu/Height
        pub const MENU_HEIGHT: f32 = 24.0;
        /// kit: Menu/Width - Symbol
        pub const MENU_SYMBOL: f32 = 12.0;
        /// kit: Segmented Control/Margins
        pub const SEGMENT_PAD: f32 = 10.0;
        /// kit: Segmented Control/Height - Separator
        pub const SEGMENT_LINE: f32 = 14.0;
        /// kit: Checkboxes/Width
        pub const CHECK: f32 = 16.0;
        /// kit: Checkboxes/Radius
        pub const CHECK_RADIUS: f32 = 5.5;
        /// kit: Slider/Knob - Non-ticked Slider/Width
        pub const SLIDER_KNOB_WIDE: f32 = 20.0;
        /// kit: Slider/Knob - Non-ticked Slider/Height
        pub const SLIDER_KNOB_TALL: f32 = 16.0;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Each style and its twin, largest first.
        const ALL: [(Role, Role); 11] = [
            (LARGE_TITLE, LARGE_TITLE_EMPHASIZED),
            (TITLE_1, TITLE_1_EMPHASIZED),
            (TITLE_2, TITLE_2_EMPHASIZED),
            (TITLE_3, TITLE_3_EMPHASIZED),
            (HEADLINE, HEADLINE_EMPHASIZED),
            (BODY, BODY_EMPHASIZED),
            (CALLOUT, CALLOUT_EMPHASIZED),
            (SUBHEADLINE, SUBHEADLINE_EMPHASIZED),
            (FOOTNOTE, FOOTNOTE_EMPHASIZED),
            (CAPTION_1, CAPTION_1_EMPHASIZED),
            (CAPTION_2, CAPTION_2_EMPHASIZED),
        ];

        /// iced's `Weight` has no order of its own: its CSS number.
        fn number(w: Weight) -> u16 {
            match w {
                Weight::Thin => 100,
                Weight::ExtraLight => 200,
                Weight::Light => 300,
                Weight::Normal => 400,
                Weight::Medium => 500,
                Weight::Semibold => 600,
                Weight::Bold => 700,
                Weight::ExtraBold => 800,
                Weight::Black => 900,
            }
        }

        #[test]
        fn styles_match_the_apple_sheet() {
            // The sheet's Text styles rows: size / line height.
            let rows = ALL.map(|(r, _)| (r.size, r.line));
            assert_eq!(rows[0], (26.0, 32.0), "Large Title");
            assert_eq!(rows[4], (13.0, 16.0), "Headline");
            assert_eq!(rows[5], (13.0, 16.0), "Body");
            assert_eq!(rows[10], (10.0, 13.0), "Caption 2");
            assert_eq!(HEADLINE.weight, Weight::Bold);
            for (i, (r, e)) in ALL.into_iter().enumerate() {
                assert_eq!((r.size, r.line), (e.size, e.line), "row {i}");
                assert!(number(e.weight) > number(r.weight), "row {i}: the twin is heavier");
                // Whole lines, so faces and lines land on whole pixels (CLAUDE.md Gotchas).
                assert_eq!(r.line.fract(), 0.0, "row {i}");
                // The HIG's macOS least size.
                assert!(r.size >= 10.0, "row {i}");
                if let Some((next, _)) = ALL.get(i + 1) {
                    assert!(next.size <= r.size, "row {i}: largest first");
                }
            }
        }
    }
}

/// Text sizes, each its nearest Material role's (Material Look step 2's map: Noctalia's
/// 11 / 13 / 14 / 16 / 20 before); a part drops these for its exact role in its own step.
pub const MINI: f32 = LABEL_SMALL.size;
pub const SMALL: f32 = BODY_SMALL.size;
pub const BODY: f32 = BODY_MEDIUM.size;
pub const TITLE: f32 = TITLE_MEDIUM.size;
pub const HEADER: f32 = TITLE_LARGE.size;
/// The top bar's words (the date and time, the weather): macOS 27's menu bar words,
/// Semibold 13 on a 16 line (the Apple Sheet's `Menu Bar` `Menu Label`s; the clock's are
/// 13.1, the menus' 13: Apple Look step 18, his pick 2026-12-11; Medium 13.5 from the
/// macOS 15 kit at step 13, Material's title medium 16 before).
pub const BAR_TEXT: Role = Role::new(13.0, 16.0, Weight::Semibold);
/// Regular everywhere (Apple Look step 2, his pick 2026-12-09), each weight the font's
/// own (SF Pro's static faces: Regular 400, Medium 500, Semibold 600, Bold 700, Heavy
/// 800, as iced names them), nothing thickened (his pick 2026-12-11, Apple Look chat 25:
/// SF Pro the KDE Tahoe project's way; Lexend, Onest's stroke-matched weights and the
/// Mac's thickening of small words before, in git). Bold in the strip's menus (his calls
/// 2026-10-29).
pub const WEIGHT: Weight = Weight::Normal;
pub const MENU_WEIGHT: Weight = Weight::Bold;
/// Line heights: running text (`body`), and rows + the strip clock (`row`, `.strip-clock`).
pub const LINE: f32 = 1.45;
pub const LINE_TIGHT: f32 = 1.2;
/// Gaps and padding, named as Material's spacing scale (`MeasurementTokens` `Space50`..,
/// the Material Sheet's Spacing; Material Look step 2): the same 4 / 8 / 12 / 16 as
/// Noctalia's `spaceXs` / `Sm` / `Md` / `Lg` before.
pub const SPACE_50: f32 = 4.0;
pub const SPACE_100: f32 = 8.0;

/// Material's touch target: every pressable part at least this square (Compose
/// `minimumInteractiveComponentSize`, the sheet's Touch target row). Files' place buttons
/// stand this tall (his ask 2026-12-08: "a bit larger to fill in the empty gaps").
pub const TOUCH: f32 = 48.0;
pub const SPACE_150: f32 = 12.0;
pub const SPACE_200: f32 = 16.0;
pub const SPACE_300: f32 = 24.0;
/// Joined rows apart (Caelestia's `spacing.extraSmall / 2`, its settings pages; the
/// day's hours; his OK 2026-11-22).
pub const SPACE_25: f32 = 2.0;
/// Icons: Noctalia's row glyph (body 14), its button and bar glyph (`baseGlyphSize`
/// 16, the picture's bar), its header glyph (20).
pub const ICON_SM: u32 = 14;
pub const ICON: u32 = 16;
pub const ICON_LG: u32 = 20;
/// The power menu's pictures: drawn 33 across as Caelestia's session pictures
/// (Material Symbols `large` x 1.3, measured on its photo 2026-11-21; Boxicons draw
/// 33 of 40).
pub const ICON_XL: u32 = 40;
/// Corners, named as Material's shape scale (`ShapeKeyTokens` `CornerExtraSmall`.., the
/// Material Sheet's Shapes; Material Look step 2), the same numbers as Caelestia's
/// ladder, which copies Material's. Before: Caelestia's ladder (caelestia-dots/shell `plugin/src/Caelestia/Config/
/// tokens.hpp` `RoundingTokens` at 0e6da61, read 2026-11-20; his pick "Everywhere, now
/// and later"), each part the step its Caelestia twin uses (the rulebook's Corner row
/// names them), drawn as plain circle arcs. The steps in use: `medium` 12 (a menu's
/// hovered row, an opened notice, the File Explorer's count badge, a button that is
/// on, the volume slider's ends: `StyledSlider`), `large` 16 (cards inside a pop-up,
/// list rows, buttons, a drop menu, text boxes), `extraLarge` 28 (every pop-up and the
/// music box's drawer: `PanelBg`), and `full`: our renderer cuts a corner to half the
/// box's shorter side (`iced_tiny_skia`), so `CORNER_FULL` is as round as each box
/// allows (Caelestia's `INT_MAX`): the top bar's boxes and patches, button bars and
/// their pills, a bar panel's rows, scroll bars, a calendar's days.
/// Caelestia's `extraSmall` and `small`: joined rows where they meet (`ConnectedRect`),
/// and a button while held (`ButtonBase` `pressedRadius`; `mp_ui::press`, his OK
/// 2026-11-22).
pub const CORNER_EXTRA_SMALL: f32 = 4.0;
pub const CORNER_SMALL: f32 = 8.0;
pub const CORNER_MEDIUM: f32 = 12.0;
pub const CORNER_LARGE: f32 = 16.0;
/// Caelestia's `largeIncreased`: the power menu's buttons at rest (`SessionButton`).
pub const CORNER_LARGE_INCREASED: f32 = 20.0;
pub const CORNER_EXTRA_LARGE: f32 = 28.0;
/// Caelestia's `extraLargeIncreased`: the picked row of Settings' side list
/// (`modules/nexus/navpane/NavLocations.qml`, his OK 2026-11-22).
pub const CORNER_EXTRA_LARGE_INCREASED: f32 = 32.0;
pub const CORNER_FULL: f32 = f32::MAX;
/// Buttons, rows, text boxes: Noctalia's `controlHeight`; its small and large too.
pub const CONTROL_SM: f32 = 32.0;
pub const CONTROL: f32 = 38.0;
pub const CONTROL_LG: f32 = 44.0;
/// Material's state layers (the Material Sheet's State layers, Material Look step 2 item
/// 7): a coat of the content's own colour over its face, this see-through, while it is
/// under the pointer, has the keys, is pressed or is dragged. Drawn over the face as a
/// patch (`words.scale_alpha(HOVER)`), or worked out as one colour where a part takes a
/// single fill: `paint::mix(face, words, HOVER)`.
pub const HOVER: f32 = 0.08;
pub const FOCUS: f32 = 0.1;
pub const PRESS: f32 = 0.1;
pub const DRAG: f32 = 0.16;
/// Material's disabled content: a part out of reach, at this opacity.
pub const DISABLED: f32 = 0.38;
/// A disabled button's face: `on_surface` at this (`BaselineButtonTokens.DisabledContainerOpacity`).
pub const DISABLED_FACE: f32 = 0.1;
/// Material's scrim behind a box: `scrim` at this (`ScrimTokens.ContainerOpacity`).
pub const SCRIM: f32 = 0.32;
/// Not a state: a hint in a field on a coloured face, a cut file, another month's day
/// (`opacity: 0.4`); each takes Material's own when its part is redone.
pub const FADED: f32 = 0.4;
/// Picked words in a typing field: the cursor's colour at this (Compose's
/// `TextSelectionBackgroundOpacity`, Material Look step 10).
pub const SELECTION: f32 = 0.4;
/// The top bar as his MacBook's menu bar: 30, measured on it over ssh (macOS 27.2.1,
/// 2026-12-12, "Mac decides": every menu bar item 30 tall at y 0, a window pushed up
/// stops at 30), the items' 24 row centred, so an open item's patch leaves 3 above and
/// under it. 34 before (a notched MacBook's, Apple developer forums thread 779268, his
/// ask 2026-12-11: "the hover patch is touching the top of the screen"); macOS 27's kit
/// draws 45: built first, "icons/text are way too low now" (his words, same day). 24
/// before (the macOS 15 kit and the HIG's non-notched bar, step 13); 48 with 32 round
/// boxes before that (Caelestia's sizes halved, his ask 2026-11-21).
pub const BAR: f32 = 30.0;
/// The items' row inside the bar: macOS 27's 24 (`Menu Bar` `Group - Leading`, 24 tall).
pub const BAR_ROW: f32 = 24.0;
/// The row's top from the bar's top: centred, 3 above and under (his MacBook's patch,
/// y 3 to 27; 5 in the 34 bar, the kit's 10 / 11 with its 45).
pub const BAR_TOP: f32 = (BAR - BAR_ROW) / 2.0;
/// The bar's words and symbols sit this much over the row's middle: on his MacBook
/// (macOS 27.2.1, 2026-12-12) the clock's letters stand on y 19 and the status symbols'
/// middles at 14 in the 30 bar, while its patch and the Apple logo are centred on 15.
pub const BAR_LIFT: f32 = 1.0;
/// The bar's pictures: macOS 27's symbol box, 16 (the Apple Sheet's `Menu Bar`
/// `Spotlight / Menu Label`, 16 x 16; Apple's symbols draw 12 to 15 of it on its picture,
/// HIG `menu-bar-extras~dark@2x`, macOS 26); Apple Look step 18, his pick 2026-12-11.
/// 18 from the macOS 15 kit at step 13, 20 before (Material's smallest icon button).
pub const BAR_ICON: u32 = 16;
/// An item's room past what it holds, each side: macOS 27's 9 (`Menu Bar` items' Layout
/// "in 9/9"), so a picture item is 34 wide. 7 from the macOS 15 kit at step 13.
pub const BAR_IN: f32 = 9.0;
/// Pictures inside one item (a workspace's windows, Bluetooth's devices) apart: ours (his
/// ask 2026-11-21, "cramped"; kept at step 18), Apple has no item of several pictures.
pub const BAR_PAD: f32 = 6.0;
/// The patch behind an open item (and the current workspace, his pick 2026-12-11):
/// his MacBook's open Apple menu (macOS 27.2.1, photographed 2026-12-12): 4 past each
/// side, the row exactly (24 tall, y 3 to 27), round ends. macOS 27's kit draws it 1
/// above the row (25 tall), built till then; 1 past each side and the bar's whole height
/// from Apple's macOS 26 picture at step 18; 2 past and corner 4 from the macOS 15
/// picture at step 13.
pub const BAR_PATCH_OUT: f32 = 4.0;
pub const BAR_PATCH_UP: f32 = 0.0;
pub const BAR_CORNER: f32 = (BAR_ROW + BAR_PATCH_UP) / 2.0;
/// The patch's strength, the words' colour over the bar: macOS 27's white 8% (plus
/// lighter) over dark, black 8% (plus darker) over light, under a background blur we
/// leave out with the glass; "mostly clear" on his MacBooks (his words 2026-12-11). 35%
/// / 30% before, measured on Apple's macOS 26 picture of a solid dark bar (step 18).
pub const BAR_PATCH: f32 = 0.08;
/// From the screen's left side to the first item's edge: macOS 27's 10 (`Menu Bar`'s
/// `Group - Leading` at x 10).
pub const BAR_END: f32 = 10.0;
/// From the screen's right side to the clock's words: macOS 27's 20 (`Menu Bar`'s Layout
/// "in 10/20", its `Date and Time` item has no room after its words); Apple Look step 18.
pub const BAR_END_RIGHT: f32 = 20.0;
/// From the frame's inner line to the bar's end boxes, and every pop-up from the bar
/// and the screen's edges: niri's `gaps`, so they line up with the windows (his picks
/// 2026-11-09 and 2026-11-20). It was also the blank over and under the bar's boxes
/// while the bar was 38 with 24 boxes.
pub const BAR_GAP: f32 = 7.0;
/// The old strip's pill, 40 (Caelestia's, his call 2026-10-30): now only a button
/// bar's track (`bar::Bar`), not yet redone (Noctalia Look step 7).
pub const STRIP_PILL: f32 = 40.0;
/// A menu's inset (`--menu-pad`).
pub const MENU_PAD: f32 = SPACE_100;
/// The inset round a floating bar panel's insides: Noctalia's `panelPadding` (Noctalia
/// Look step 7).
pub const PANEL_PAD: f32 = 14.0;
/// The gap between a panel's sections (the music box's, the side panel's, the calendar's
/// boxes, and the music box's pages as they slide): Caelestia's dashboard's
/// `Tokens.spacing.medium` (`modules/dashboard/Dash.qml` at `0e6da61`), his pick
/// 2026-11-21 (8 before). The big window's too (his pick).
pub const SECTION_GAP: f32 = SPACE_150;
/// A box's corner (`card::section`): Apple's Group Box's 6 (Apple Look, his pick
/// 2026-12-09, over his even-gap rule: inside the strip's 28 panels the gap round a box's
/// corner no longer runs even). Before: the panel's 28 less the gap from its edge
/// (`drawer::PAD`), 12.
pub const SECTION_CORNER: f32 = 12.0;
/// A line round a box or a menu: Noctalia's `borderWidth`.
pub const STROKE: f32 = 1.0;
