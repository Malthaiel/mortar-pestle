//! The windows' corner (niri's `geometry-corner-radius`), which the shell's boxes share
//! (moved out of the shell's `menu.rs` once a second program drew one, the music box).
//! The box grown out of a frame edge and the inward curves joining it there
//! (Caelestia's, @b51fdb3) went 2026-11-19, when the music box took the side panel's
//! slide.

/// The first `geometry-corner-radius` in niri's config (its window rule): the
/// windows' corner, which the frame's boxes share. 0 when unset, niri's own default.
/// Moved out of the shell once the music box drew one too.
pub fn corner_radius() -> f32 {
    std::fs::read_to_string(crate::colours::config_dir().join("niri/config.kdl")).ok().and_then(|file| file.lines().find_map(|l| l.trim().strip_prefix("geometry-corner-radius ")?.trim().parse().ok())).unwrap_or(0.0)
}
