//! How solid windows are (See-Through Windows plan, his asks 2026-12-03): one niri rule in
//! `~/.config/mp-ui/windows.kdl`, which niri's config includes (`~/Code/dots` install.sh
//! makes it solid) and Settings' Appearance page writes whole. Other programs fade whole
//! by it, words too (niri can only fade a whole window); our own apps fade only their
//! grounds (`window`), words and pictures whole, and niri leaves them solid (a rule of
//! their own after the include). They read it on mp-theme's tap, as colours.

use std::path::PathBuf;

use crate::colours::Colours;

pub fn file() -> PathBuf {
    crate::colours::config_dir().join("mp-ui/windows.kdl")
}

/// The rule for `solid`, a whole percent.
pub fn rule(solid: u8) -> String {
    format!("// Written by Settings (mp-settings) from its Appearance page: change it there.\nwindow-rule {{\n    opacity {:.2}\n}}\n", f32::from(solid) / 100.0)
}

/// A rule's opacity as a whole percent; none = 100, niri's own: solid.
pub fn read(rule: &str) -> u8 {
    let opacity = rule.lines().find_map(|l| l.trim().strip_prefix("opacity ")?.trim().parse::<f32>().ok());
    opacity.map_or(100, |o| (o.clamp(0.0, 1.0) * 100.0).round() as u8)
}

/// How solid windows are now, a whole percent.
pub fn solid() -> u8 {
    read(&std::fs::read_to_string(file()).unwrap_or_default())
}

/// How solid the terminals' background is, a whole percent (See-Through Windows plan step
/// 2): Settings' Terminal slider writes it, mp-theme reads it into foot's colours and M&P
/// Terminal into its ground. None = 100, foot's own: solid.
pub fn terminal_file() -> PathBuf {
    crate::colours::config_dir().join("mp-ui/terminal-opacity")
}

pub fn terminal_solid() -> u8 {
    std::fs::read_to_string(terminal_file()).ok().and_then(|s| s.trim().parse().ok()).map_or(100, |n: u8| n.min(100))
}

/// `c` with its grounds (Material's `surface` roles) as solid as windows are now: an app
/// window's colours, so its words, pictures and buttons stay whole. A card on the window's
/// ground shows a little more solid than it (two see-through layers).
pub fn window(mut c: Colours) -> Colours {
    let a = f32::from(solid()) / 100.0;
    for ground in [&mut c.surface, &mut c.surface_dim, &mut c.surface_bright, &mut c.surface_container_lowest, &mut c.surface_container_low, &mut c.surface_container, &mut c.surface_container_high, &mut c.surface_container_highest] {
        *ground = ground.scale_alpha(a);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_reads_back_as_saved() {
        for solid in 0..=100 {
            assert_eq!(read(&rule(solid)), solid);
        }
        assert_eq!(read(""), 100);
    }
}
