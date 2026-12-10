//! What niri's config says about the screen's shape, which the shell's boxes share:
//! the frame round the screen (niri's `struts`, which mp-wallpaper draws the frame in;
//! Search Look step 2), the room inside it the windows and the strip's cards line up
//! with (`Frame`), and its inside corner (`corner`). The melting menus that grew out of
//! the frame (`blob`) went at Apple Look step 11 (2026-12-09); their two distance
//! helpers stay here for `paint` and `scroll`.

use iced::{Rectangle, Size};

/// The frame round the screen and the room inside it, where the windows sit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub room: Rectangle,
    /// The screen it lies round: its outer edge.
    pub screen: Size,
}

impl Frame {
    /// The frame as mp-wallpaper and the bar draw it on a screen this big, read live:
    /// niri's struts left, right and bottom, the top bar (`style::BAR`) on top.
    pub fn read(screen: Size) -> Self {
        let s = struts();
        let room = Rectangle { x: s.left, y: crate::style::BAR, width: screen.width - s.left - s.right, height: screen.height - crate::style::BAR - s.bottom };
        Self { room, screen }
    }
}

/// How far a point lies out of a box with round corners, given from the box's centre
/// (`hw`, `hh` its half sizes): below 0 inside. Radii top right, bottom right, bottom
/// left, top left (down the screen is +y). `paint::on`'s hit test, `scroll`'s corner.
pub(crate) fn sd_rounded_box4(x: f32, y: f32, hw: f32, hh: f32, radii: [f32; 4]) -> f32 {
    let (top, bottom) = if x > 0.0 { (radii[0], radii[1]) } else { (radii[3], radii[2]) };
    let r = if y > 0.0 { bottom } else { top };
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}

/// The circular smooth min: the fillet is a true circle `k` round, touching both
/// shapes; it differs from the plain min only where both are nearer than `k`.
pub(crate) fn smin(a: f32, b: f32, k: f32) -> f32 {
    k.max(a.min(b)) - (k - a).max(0.0).hypot((k - b).max(0.0))
}

/// The window manager's config: mp-canvas, niri's format (M&P Canvas step 3).
fn niri_config() -> String {
    std::fs::read_to_string(crate::colours::config_dir().join("mp-canvas/config.kdl")).unwrap_or_default()
}

/// niri's `struts`: the room it keeps windows out of at each screen edge, where
/// mp-wallpaper draws the frame round the screen (as thick as these). 0 where unset.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Struts {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// The frame's inside corner as mp-wallpaper draws it (its `read_niri`): niri's first
/// `geometry-corner-radius` (the windows' corner) plus its first `gaps`, so the gap
/// runs evenly round each screen corner. 0 for one unset.
pub fn corner() -> f32 {
    let file = niri_config();
    first(&file, "geometry-corner-radius").unwrap_or(0.0) + first(&file, "gaps").unwrap_or(0.0)
}

/// niri's first `geometry-corner-radius`: the windows' corner (18 since Search Look
/// step 5). 0 when unset. The browser's page card is this less its gap.
pub fn window_corner() -> f32 {
    first(&niri_config(), "geometry-corner-radius").unwrap_or(0.0)
}

/// The number after the first line starting `key ` in niri's config.
fn first(file: &str, key: &str) -> Option<f32> {
    let rest = file.lines().find_map(|l| l.trim_start().strip_prefix(key)?.strip_prefix(' '))?;
    rest.split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty())?.parse::<f32>().ok()
}

/// The first `struts { left N; right N; ... }` block in niri's config, on one line or
/// several.
pub fn struts() -> Struts {
    let file = niri_config();
    let mut s = Struts::default();
    let Some(at) = file.lines().position(|l| l.trim_start().strip_prefix("struts").is_some_and(|r| r.starts_with([' ', '{']))) else { return s };
    let block = file.lines().skip(at).map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join(" ");
    let block = block.trim_start().trim_start_matches("struts").split('}').next().unwrap_or("");
    let words: Vec<&str> = block.split(|c: char| c.is_whitespace() || c == ';' || c == '{').filter(|w| !w.is_empty()).collect();
    for pair in words.chunks(2) {
        let v = pair.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        match pair[0] {
            "left" => s.left = v,
            "right" => s.right = v,
            "top" => s.top = v,
            "bottom" => s.bottom = v,
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smin_is_a_round_fillet() {
        // At a == b it sinks (sqrt 2 - 1) k below both.
        assert!((smin(0.0, 0.0, 20.0) + 20.0 * (std::f32::consts::SQRT_2 - 1.0)).abs() < 1e-4);
        // k or more from either: the plain min.
        assert_eq!(smin(25.0, 3.0, 20.0), 3.0);
    }
}
