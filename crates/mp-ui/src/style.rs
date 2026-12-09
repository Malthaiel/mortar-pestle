//! The rulebook: since 2026-12-09 Apple's flat macOS 15 (Apple Look, his picks; every
//! number in the vault's Apple Sheet, `Knowledge/Mortar & Pestle/Reference/Apple
//! Sheet.md`), moving over part by part: the font (Onest, at least Medium, 583) and the motion
//! first, every app at once (step 2). A part not yet redone keeps Material 3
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
/// type roles (the Material Sheet's Type scale, Compose's `TypeScaleTokens`): its size,
/// line height and letter spacing in pixels, and its weight. Each part takes Apple's
/// text style in its own Apple Look step; `font()` is what it draws with. Every Material
/// weight Regular since Apple Look step 2 (his pick 2026-12-09, "Regular as Apple names
/// it"; Material's Medium roles before).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Role {
    pub size: f32,
    pub line: f32,
    pub weight: Weight,
    pub tracking: f32,
}

impl Role {
    const fn new(size: f32, line: f32, weight: Weight, tracking: f32) -> Self {
        Self { size, line, weight, tracking }
    }

    /// Onest (Apple Look step 2) at the role's weight and letter spacing.
    pub const fn font(self) -> Font {
        Font { weight: self.weight, letter_spacing: self.tracking, ..crate::FONT }
    }
}

pub const DISPLAY_LARGE: Role = Role::new(57.0, 64.0, Weight::Normal, -0.25);
pub const DISPLAY_MEDIUM: Role = Role::new(45.0, 52.0, Weight::Normal, 0.0);
pub const DISPLAY_SMALL: Role = Role::new(36.0, 44.0, Weight::Normal, 0.0);
pub const HEADLINE_LARGE: Role = Role::new(32.0, 40.0, Weight::Normal, 0.0);
pub const HEADLINE_MEDIUM: Role = Role::new(28.0, 36.0, Weight::Normal, 0.0);
pub const HEADLINE_SMALL: Role = Role::new(24.0, 32.0, Weight::Normal, 0.0);
pub const TITLE_LARGE: Role = Role::new(22.0, 28.0, Weight::Normal, 0.0);
pub const TITLE_MEDIUM: Role = Role::new(16.0, 24.0, Weight::Normal, 0.15);
pub const TITLE_SMALL: Role = Role::new(14.0, 20.0, Weight::Normal, 0.1);
pub const BODY_LARGE: Role = Role::new(16.0, 24.0, Weight::Normal, 0.5);
pub const BODY_MEDIUM: Role = Role::new(14.0, 20.0, Weight::Normal, 0.25);
pub const BODY_SMALL: Role = Role::new(12.0, 16.0, Weight::Normal, 0.4);
pub const LABEL_LARGE: Role = Role::new(14.0, 20.0, Weight::Normal, 0.1);
pub const LABEL_MEDIUM: Role = Role::new(12.0, 16.0, Weight::Normal, 0.5);
pub const LABEL_SMALL: Role = Role::new(11.0, 16.0, Weight::Normal, 0.5);

/// Apple's macOS text styles (Apple Look step 2b; the Apple Sheet's Text styles: the
/// kit's rows and the HIG's macOS table give the same sizes and line heights), each with
/// its emphasized twin (`_EMPHASIZED`, what `.bold()` gives the style on a Mac). Sizes
/// and lines in pixels, as Apple's points at 1x. Their own module while Material's
/// roles hold `BODY` / `TITLE`: a part takes these at its own Apple step, then
/// Material's go. The weights name Apple's; `patches/iced_graphics` `to_weight` draws
/// each at the Onest weight whose strokes match it (`WEIGHT`). Letter spacing SF Pro's,
/// by size (the sheet's Tracking, in points; his pick 2026-12-09 over Onest's own, on
/// a page of the two side by side). The two captions take the HIG's weights (changed
/// 2025-12-16; the kit has Caption 1's twin Semibold and Caption 2 Regular).
pub mod apple {
    use super::{Role, Weight};

    pub const LARGE_TITLE: Role = Role::new(26.0, 32.0, Weight::Normal, 0.22);
    pub const LARGE_TITLE_EMPHASIZED: Role = Role::new(26.0, 32.0, Weight::Bold, 0.22);
    pub const TITLE_1: Role = Role::new(22.0, 26.0, Weight::Normal, -0.26);
    pub const TITLE_1_EMPHASIZED: Role = Role::new(22.0, 26.0, Weight::Bold, -0.26);
    pub const TITLE_2: Role = Role::new(17.0, 22.0, Weight::Normal, -0.43);
    pub const TITLE_2_EMPHASIZED: Role = Role::new(17.0, 22.0, Weight::Bold, -0.43);
    pub const TITLE_3: Role = Role::new(15.0, 20.0, Weight::Normal, -0.23);
    pub const TITLE_3_EMPHASIZED: Role = Role::new(15.0, 20.0, Weight::Semibold, -0.23);
    pub const HEADLINE: Role = Role::new(13.0, 16.0, Weight::Bold, -0.08);
    /// Apple's Heavy is 800, iced's `ExtraBold`.
    pub const HEADLINE_EMPHASIZED: Role = Role::new(13.0, 16.0, Weight::ExtraBold, -0.08);
    /// The Mac's default text size (the HIG: 13, at least 10).
    pub const BODY: Role = Role::new(13.0, 16.0, Weight::Normal, -0.08);
    pub const BODY_EMPHASIZED: Role = Role::new(13.0, 16.0, Weight::Semibold, -0.08);
    pub const CALLOUT: Role = Role::new(12.0, 15.0, Weight::Normal, 0.0);
    pub const CALLOUT_EMPHASIZED: Role = Role::new(12.0, 15.0, Weight::Semibold, 0.0);
    pub const SUBHEADLINE: Role = Role::new(11.0, 14.0, Weight::Normal, 0.06);
    pub const SUBHEADLINE_EMPHASIZED: Role = Role::new(11.0, 14.0, Weight::Semibold, 0.06);
    pub const FOOTNOTE: Role = Role::new(10.0, 13.0, Weight::Normal, 0.12);
    pub const FOOTNOTE_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Semibold, 0.12);
    pub const CAPTION_1: Role = Role::new(10.0, 13.0, Weight::Normal, 0.12);
    pub const CAPTION_1_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Medium, 0.12);
    pub const CAPTION_2: Role = Role::new(10.0, 13.0, Weight::Medium, 0.12);
    pub const CAPTION_2_EMPHASIZED: Role = Role::new(10.0, 13.0, Weight::Semibold, 0.12);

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
            // The sheet's Tracking (points) at each style's size.
            let tracking = [LARGE_TITLE, TITLE_2, BODY, CALLOUT, FOOTNOTE].map(|r| r.tracking);
            assert_eq!(tracking, [0.22, -0.43, -0.08, 0.0, 0.12]);
            for (i, (r, e)) in ALL.into_iter().enumerate() {
                assert_eq!((r.size, r.line, r.tracking), (e.size, e.line, e.tracking), "row {i}");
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
/// The top bar's words (the clock, the weather): Material's title medium, 16
/// (Material Look app step 1, 2026-12-03: label large, the words of Material's 32-tall
/// button, first, then his call "time and weather numbers look small compared to the
/// icons"; 15 off the Noctalia picture before).
pub const BAR_TEXT: Role = TITLE_MEDIUM;
/// Regular everywhere (Apple Look step 2, his pick 2026-12-09), drawn at 583, Medium (his
/// call 2026-12-09, "the text is too thin": no word thinner than Medium; 454 before, the
/// weight whose strokes match Apple's Regular: Apple's 9.7% of the letter size, Onest's 400
/// 8.68%, 500 10.59%; the Apple Sheet's Type row). iced's weights are named steps, so
/// `patches/iced_graphics` `to_weight` draws its `Normal` at 583; 400 and 454 are never drawn.
/// Apple's heavier weights the same way (Apple Look step 2b, his pick 2026-12-09, every
/// app at once): each Onest weight as much thicker than 454 as Apple's is than its
/// Regular, measured on the upright of the T in the HIG's own picture of SF Pro's
/// weights (`font-weight-sf-pro@2x.png`: Medium 1.249, Semibold 1.430, Bold 1.678,
/// Heavy 2.037) against Onest's outlines: Medium 583, Semibold 676, Bold 804; Heavy
/// past Onest's 900 (1.863), so drawn at 900. Bold in the strip's menus (his calls
/// 2026-10-29), so at 804 since (700 before).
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
/// How far a menu melts into the frame it grows out of: the radius of the round fillet
/// joining them (`blob`), Caelestia's `border.smoothing` (caelestia-dots/shell
/// `plugin/src/Caelestia/Config/borderconfig.hpp` at 0e6da61; Caelestia Menus, his
/// picks 2026-11-21).
pub const MELT: f32 = 20.0;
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
/// The top bar at Caelestia's sizes (his ask 2026-11-21: "the top strip, the pills
/// inside it, and icons inside it the same size as caelestia"; caelestia-dots/shell
/// `modules/bar/BarWrapper.qml` + `Config/tokens.hpp` at 0e6da61, measured 60 / 40 / 20
/// on its photo: 60 / 40 / 20): the bar its `innerWidth` 40 + its padding 10 each side,
/// its boxes `innerWidth` tall in its middle, fully round, pictures its `font.icon.small`
/// (15 pt = 20 px; its Material Symbols and our Boxicons both draw about 16 of 20). Then
/// "make it smaller than it is now (between the smaller and size its at now)" (his ask,
/// the same night): half way between those and the 38 / 24 / 16 before, on whole dots.
pub const BAR: f32 = 48.0;
pub const BAR_BOX: f32 = 32.0;
/// The bar's pictures 20: Material's smallest icon button's, 32 tall as the bar's boxes
/// (`IconButtonXSmallTokens`; Material Look app step 1, his pick 2026-12-03; 18 before).
pub const BAR_ICON: u32 = 20;
/// Where what grows out of the bar (its menus, the music box, the side panel) starts at
/// rest: under the bar's boxes, so the bar's grey below them is its own padding and its
/// cards sit `drawer::PAD` from what shows (his ask 2026-11-22: they read 8 more at the
/// top, as the frame's 8 did at the right and bottom).
pub const BAR_HANG: f32 = BAR - (BAR - BAR_BOX) / 2.0;
/// Inside a shared box: the pictures apart (`spacing.medium / 2`). Its ends: as far
/// past the pictures as over and under them (`BAR_INSET`; Material Look app steps 1-2,
/// his picks 2026-12-03; `BAR_END`, Caelestia's `padding.medium` 12, before).
pub const BAR_PAD: f32 = 6.0;
/// Between boxes and bare pictures, to what they draw (`spacing.medium`, between the
/// bar's entries).
pub const BAR_SPACE: f32 = 12.0;
/// From the frame's inner line to the bar's end boxes, and every pop-up from the bar
/// and the screen's edges: niri's `gaps`, so they line up with the windows (his picks
/// 2026-11-09 and 2026-11-20). It was also the blank over and under the bar's boxes
/// while the bar was 38 with 24 boxes.
pub const BAR_GAP: f32 = 7.0;
/// A hover patch over one picture in a shared box: the picture and half `BAR_PAD` each
/// side, as tall as it is wide (round), so it stops this short of the box's top and
/// bottom.
pub const BAR_INSET: f32 = (BAR_BOX - BAR_ICON as f32 - BAR_PAD) / 2.0;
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
pub const SECTION_CORNER: f32 = 6.0;
/// A line round a box or a menu: Noctalia's `borderWidth`.
pub const STROKE: f32 = 1.0;
/// A scroll bar: Material's (Compose's `InteractiveScrollbarDefaults` at the Material
/// Sheet's pinned commit, no token file; his pick 2026-12-01 over Noctalia's 6 with a
/// groove): the handle only, `SCROLL_BAR` thick (6, his ask 2026-12-01 "just slightly
/// smaller", everywhere; Compose's 8 before: a card list's room round it follows,
/// `scroll::margin`), `SCROLL_INSET` in from the list's edge
/// and from its ends, at least `SCROLL_MIN` long and at most `SCROLL_MOST` of the track
/// (`SCROLL_MIN` in a card's corner, `scroll::rails`),
/// in `primary` (his ask 2026-12-01, "accent colored"; Compose's `outline`) at `SCROLL_REST`, `SCROLL_HOVER` with the pointer on it, `SCROLL_HELD`
/// while held (switched at once, as Compose does).
pub const SCROLL_BAR: f32 = 6.0;
pub const SCROLL_INSET: f32 = 2.0;
pub const SCROLL_MIN: f32 = 24.0;
pub const SCROLL_MOST: f32 = 0.9;
pub const SCROLL_REST: f32 = 0.7;
pub const SCROLL_HOVER: f32 = 0.8;
pub const SCROLL_HELD: f32 = 0.95;
