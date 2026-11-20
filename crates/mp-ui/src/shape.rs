//! What niri's config says about the screen's shape, which the shell's boxes share:
//! the windows' corner (niri's `geometry-corner-radius`; moved out of the shell's
//! `menu.rs` once a second program drew one, the music box) and the frame round the
//! screen (niri's `struts`, which mp-wallpaper draws the frame in; Search Look step 2).
//! The box grown out of a frame edge and the inward curves joining it there
//! (Caelestia's, @b51fdb3) went 2026-11-19, when the music box took the side panel's
//! slide.

fn niri_config() -> String {
    std::fs::read_to_string(crate::colours::config_dir().join("niri/config.kdl")).unwrap_or_default()
}

/// The first `geometry-corner-radius` in niri's config (its window rule): the
/// windows' corner, which the frame's boxes share. 0 when unset, niri's own default.
/// Moved out of the shell once the music box drew one too.
pub fn corner_radius() -> f32 {
    niri_config().lines().find_map(|l| l.trim().strip_prefix("geometry-corner-radius ")?.trim().parse().ok()).unwrap_or(0.0)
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
