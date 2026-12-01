//! Tabs (his ask 2026-11-22: the share pop-up first, and more of the desktop after):
//! Caelestia's dashboard tabs copied (`modules/dashboard/Tabs.qml` @0e6da61). Equal slots
//! across, each tab a picture over its name in the middle of its slot, the picked one
//! `accent`, the rest `muted`; a 3-tall `accent` line under the picked tab, as wide as it,
//! sliding to a new pick (`pill::Highlight::under`); a `hairline` under the whole row; the
//! hover patch round a tab (`CORNER_MEDIUM`, Caelestia's state layer); the wheel steps along.
use iced::mouse::ScrollDelta;
use iced::widget::{Space, column, container, image, mouse_area, row, text};
use iced::{Alignment, Element, Length, Padding};

use crate::MEDIUM;
use crate::colours::Colours;
use crate::icon::Pair;
use crate::pill::Highlight;
use crate::style::{ICON_LG, LINE_TIGHT, CORNER_MEDIUM, SMALL, STROKE};

/// Caelestia's `tabIndicatorSpacing`: over the tabs, and between a tab and its line.
const SPACE: f32 = 5.0;
/// Caelestia's indicator: its height.
const LINE: f32 = 3.0;

/// The tabs' height as drawn: the space over them, a picture, a name, the space and line
/// under them, the hairline (for a parent sizing round them).
pub fn height() -> f32 {
    SPACE + ICON_LG as f32 + SMALL * LINE_TIGHT + SPACE + LINE + STROKE
}

/// The tabs: each a picture (plain `muted`, lit `accent`: `Pair`) and a name; `picked` the
/// one shown, `pick(i)` sent by a click on tab `i` or the wheel stepping to it. As wide as
/// what holds it.
pub fn tabs<'a, M: Clone + 'a>(tabs: Vec<(&'a Pair, &'a str)>, picked: usize, pick: impl Fn(usize) -> M, c: &Colours) -> Element<'a, M> {
    let picks: Vec<M> = (0..tabs.len()).map(pick).collect();
    let items = |c: Colours| {
        let mut slots: Vec<Element<'a, M>> = Vec::new();
        for (i, (picture, name)) in tabs.iter().enumerate() {
            let on = i == picked;
            let face = column![
                image(picture.get(on)).width(ICON_LG as f32).height(ICON_LG as f32),
                text(*name).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(if on { c.primary } else { c.on_surface_variant }),
            ]
            .align_x(Alignment::Center);
            let tab = container(face).padding(Padding { top: SPACE, bottom: SPACE + LINE, ..Padding::ZERO });
            slots.push(Space::new().width(Length::Fill).into());
            slots.push(mouse_area(tab).on_press(picks[i].clone()).interaction(iced::mouse::Interaction::Pointer).into());
            slots.push(Space::new().width(Length::Fill).into());
        }
        row(slots).width(Length::Fill)
    };
    // The spaces round each tab are no tab: no patch on them.
    let spaces = (0..tabs.len()).flat_map(|i| [3 * i, 3 * i + 2]).collect();
    let bar = Highlight::new(items(*c), items(*c), Some(3 * picked + 1), None, c).across().accent(c.primary).under(LINE).corner(CORNER_MEDIUM).skip(spaces);
    let (last, wheel) = (tabs.len().saturating_sub(1), picks.clone());
    let bar = mouse_area(bar).on_scroll(move |delta| {
        let y = match delta {
            ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y,
        };
        wheel[if y < 0.0 { (picked + 1).min(last) } else { picked.saturating_sub(1) }].clone()
    });
    let c = *c;
    let line = container(Space::new()).width(Length::Fill).height(STROKE).style(move |_| container::background(c.outline_variant));
    column![bar, line].padding(Padding { top: SPACE, ..Padding::ZERO }).into()
}
