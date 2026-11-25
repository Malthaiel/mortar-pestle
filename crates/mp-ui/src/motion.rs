//! Motion as Caelestia has it (his pick 2026-11-21, Caelestia Menus: "Everywhere"): its
//! six expressive curves and times (`caelestia-dots/shell` @0e6da61,
//! `plugin/src/Caelestia/Config/tokens.hpp` `expressive*`; `components/Anim.qml`, whose
//! default is DefaultSpatial). The spatial ones overshoot a little and settle back (their
//! y passes 1); the effects ones never pass their end, so a fade stays in 0..1. Opening
//! and closing take the same curve. A move glides from wherever it is, like a CSS
//! transition.

use std::time::Duration;

use iced::time::Instant;

/// A cubic-bezier curve and how long it takes.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    ms: u64,
    curve: [f32; 4],
}

impl Motion {
    /// A reference app's own time and curve where its look is copied (M&P Notes' folds:
    /// Obsidian's 100 ms).
    pub const fn new(ms: u64, curve: [f32; 4]) -> Self {
        Self { ms, curve }
    }
}

/// Moves, growth, slides, panels: DefaultSpatial, what a plain Caelestia `Anim` takes.
pub const SPATIAL: Motion = Motion { ms: 500, curve: [0.38, 1.21, 0.22, 1.0] };
/// The hover pill and other quick follows: FastSpatial (Caelestia's switch thumb).
pub const SPATIAL_FAST: Motion = Motion { ms: 350, curve: [0.42, 1.67, 0.21, 0.9] };
/// The long one: SlowSpatial.
pub const SLOW: Motion = Motion { ms: 650, curve: [0.39, 1.29, 0.35, 0.98] };
/// Fades: DefaultEffects, Caelestia's most used (191 of its 527 `Anim`s).
pub const EFFECTS: Motion = Motion { ms: 200, curve: [0.34, 0.8, 0.34, 1.0] };
/// A quick fade: FastEffects.
pub const EFFECTS_FAST: Motion = Motion { ms: 150, curve: [0.31, 0.94, 0.34, 1.0] };
/// A slow fade: SlowEffects (a bar menu's new insides coming in).
pub const EFFECTS_SLOW: Motion = Motion { ms: 300, curve: [0.34, 0.88, 0.34, 1.0] };
/// The workspace pill's trailing end: DefaultSpatial over 1.5 times as long, so the end
/// going away catches up behind the end leading (Caelestia's `activeTrail`,
/// `modules/bar/components/workspaces/ActiveIndicator.qml`).
pub const SPATIAL_TRAIL: Motion = Motion { ms: SPATIAL.ms * 3 / 2, curve: SPATIAL.curve };

impl Motion {
    /// How long it takes: what a part that moves by its own rule (a slowing to a stop)
    /// borrows so it keeps the rulebook's time.
    pub fn duration(self) -> Duration {
        Duration::from_millis(self.ms)
    }
}

/// One coordinate of a cubic-bezier from 0 to 1 at `t`, and its rate of change.
fn at(a: f32, b: f32, t: f32) -> f32 {
    3.0 * a * t * (1.0 - t).powi(2) + 3.0 * b * t * t * (1.0 - t) + t.powi(3)
}

fn rate(a: f32, b: f32, t: f32) -> f32 {
    3.0 * a * (1.0 - t).powi(2) + 6.0 * (b - a) * t * (1.0 - t) + 3.0 * (1.0 - b) * t * t
}

/// The t where x(t) = p.
fn solve(x1: f32, x2: f32, p: f32) -> f32 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let t = (lo + hi) / 2.0;
        if at(x1, x2, t) < p { lo = t } else { hi = t }
    }
    (lo + hi) / 2.0
}

/// CSS-style cubic-bezier: find t where x(t) = p, return y(t).
pub fn bezier([x1, y1, x2, y2]: [f32; 4], p: f32) -> f32 {
    at(y1, y2, solve(x1, x2, p))
}

/// The curve's slope at `p` (its speed there, as a share of the whole move per the
/// whole time): Chromium's `TimingFunction::Velocity`.
pub(crate) fn slope([x1, y1, x2, y2]: [f32; 4], p: f32) -> f32 {
    let t = solve(x1, x2, p);
    let dx = rate(x1, x2, t);
    if dx.abs() < 1e-6 { 0.0 } else { rate(y1, y2, t) / dx }
}

/// A value that glides to each new target from wherever it is now.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    motion: Motion,
}

impl Tween {
    pub fn new(value: f32, motion: Motion) -> Self {
        Self { from: value, to: value, start: Instant::now(), motion }
    }

    pub fn value(&self, now: Instant) -> f32 {
        let p = (now.saturating_duration_since(self.start).as_secs_f32() * 1000.0 / self.motion.ms as f32).min(1.0);
        self.from + (self.to - self.from) * bezier(self.motion.curve, p)
    }

    pub fn go(&mut self, to: f32, now: Instant) {
        if to != self.to {
            *self = Self { from: self.value(now), to, start: now, motion: self.motion };
        }
    }

    /// `go` on another motion: the calendar's month leaves fast and arrives slower.
    pub fn go_with(&mut self, to: f32, now: Instant, motion: Motion) {
        *self = Self { from: self.value(now), to, start: now, motion };
    }

    /// Both ends moved so the glide ends at `to`, how far along it is kept: one going to
    /// a place that itself moves (a cover gliding to a slot as the covers resize).
    pub fn follow(&mut self, to: f32) {
        (self.from, self.to) = (self.from + to - self.to, to);
    }

    /// Jump there, no glide.
    pub fn set(&mut self, to: f32) {
        (self.from, self.to) = (to, to);
    }

    pub fn moving(&self, now: Instant) -> bool {
        now < self.start + Duration::from_millis(self.motion.ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Motion; 6] = [SPATIAL, SPATIAL_FAST, SLOW, EFFECTS, EFFECTS_FAST, EFFECTS_SLOW];

    /// The highest point of a curve, sampled every 1/1000 of its time.
    fn peak(m: Motion) -> f32 {
        (0..=1000).map(|i| bezier(m.curve, i as f32 / 1000.0)).fold(f32::MIN, f32::max)
    }

    #[test]
    fn every_curve_starts_at_0_and_ends_at_1() {
        for m in ALL {
            assert!(bezier(m.curve, 0.0).abs() < 1e-3);
            assert!((bezier(m.curve, 1.0) - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn spatial_overshoots_as_caelestia_effects_never() {
        // Worked from Caelestia's control points (40-step bisection, 1001 samples):
        // DefaultSpatial tops at 1.0139, FastSpatial 1.0921, SlowSpatial 1.0190.
        for (m, top) in [(SPATIAL, 1.0139), (SPATIAL_FAST, 1.0921), (SLOW, 1.0190)] {
            assert!((peak(m) - top).abs() < 1e-3, "{m:?} peaks at {}", peak(m));
        }
        for m in [EFFECTS, EFFECTS_FAST, EFFECTS_SLOW] {
            assert!(peak(m) <= 1.0 + 1e-4, "{m:?} passes its end");
        }
    }

    #[test]
    fn tween_glides_from_where_it_is_and_settles() {
        let t0 = Instant::now();
        let mut t = Tween::new(10.0, SPATIAL);
        t.go(20.0, t0);
        let mid = t.value(t0 + SPATIAL.duration() / 4);
        assert!(mid > 15.0);
        assert!(t.moving(t0 + SPATIAL.duration() / 4));
        assert!(!t.moving(t0 + SPATIAL.duration()));
        assert!((t.value(t0 + SPATIAL.duration()) - 20.0).abs() < 1e-2);
        // A new target mid-glide starts from the value shown, no jump.
        let now = t0 + SPATIAL.duration() / 4;
        t.go(0.0, now);
        assert!((t.value(now) - mid).abs() < 1e-3);
        // `follow` keeps how far along it is; `set` jumps.
        t.follow(5.0);
        assert!((t.value(now) - (mid + 5.0)).abs() < 1e-3);
        t.set(3.0);
        assert_eq!(t.value(now), 3.0);
    }
}
