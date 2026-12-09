//! Motion as the Search browser draws Apple's (Apple Look step 2, his pick 2026-12-09;
//! the vault's Apple Sheet § Motion, from Search's `Design.swift`; Apple's kit has none):
//! two SwiftUI springs, glide and settle, each a mass of 1 on a spring of some stiffness
//! slowed by a damping ratio, for moves, growth, slides and panels (they overshoot a
//! little and settle back); and quick, a 140 ms ease-out, for fades and colours (never
//! past its end, so a fade stays in 0..1). A move sent somewhere new on its way keeps
//! its speed, so it glides on from wherever it is however it was moving; a fade starts
//! its 140 ms again from where it is. Before it (Material Look, 2026-11-30) Material 3
//! Expressive's six springs; before that (Caelestia Menus, 2026-11-21) Caelestia's six
//! cubic-bezier stand-ins for them, on set times.

use std::time::Duration;

use iced::time::Instant;

/// How a value moves to where it is sent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    /// A spring: mass 1, `stiffness`, and `damping` as a ratio (1 = no overshoot; none
    /// over 1).
    Spring { stiffness: f32, damping: f32 },
    /// A set time on a cubic-bezier: Search's quick ease-out (the fades), and a reference
    /// app's own where its look is copied (M&P Notes' folds: Obsidian's 100 ms).
    Curve { ms: u64, curve: [f32; 4] },
}

impl Motion {
    pub const fn new(ms: u64, curve: [f32; 4]) -> Self {
        Self::Curve { ms, curve }
    }

    /// SwiftUI's `.spring(response:dampingFraction:)`: mass 1, stiffness (2 pi /
    /// response) squared, the fraction as the damping ratio (the Apple Sheet's Motion
    /// row: glide 341.51, settle 438.65).
    const fn swift(response: f32, damping: f32) -> Self {
        let w = std::f32::consts::TAU / response;
        Self::Spring { stiffness: w * w, damping }
    }
}

/// Search's glide, `.spring(response: 0.34, dampingFraction: 0.82)`.
const GLIDE: Motion = Motion::swift(0.34, 0.82);
/// Search's settle, `.spring(response: 0.3, dampingFraction: 0.86)`.
const SETTLE: Motion = Motion::swift(0.3, 0.86);
/// Search's quick, `.easeOut(duration: 0.14)`: Core Animation's ease-out curve.
const QUICK: Motion = Motion::new(140, [0.0, 0.0, 0.58, 1.0]);

/// Moves, growth, slides, panels: glide. The names are Material's, kept so no app
/// changed (his pick 2026-12-09: every app at once, same names).
pub const SPATIAL: Motion = GLIDE;
/// The hover pill and other quick follows: settle.
pub const SPATIAL_FAST: Motion = SETTLE;
/// The long one: glide too (Search has two springs). Also the workspace pill's trailing
/// end, so the end going away catches up behind the end leading (Caelestia's
/// `activeTrail` idea: his pick 2026-11-30), now as fast as its lead.
pub const SLOW: Motion = GLIDE;
/// Fades: quick.
pub const EFFECTS: Motion = QUICK;
/// A quick fade: quick.
pub const EFFECTS_FAST: Motion = QUICK;
/// A slow fade (a bar menu's new insides coming in): quick.
pub const EFFECTS_SLOW: Motion = QUICK;

impl Motion {
    /// How long a move from rest takes: what a part that moves by its own rule (a slowing
    /// to a stop) borrows so it keeps the rulebook's time.
    pub fn duration(self) -> Duration {
        match self {
            Self::Curve { ms, .. } => Duration::from_millis(ms),
            Self::Spring { .. } => Duration::from_secs_f32(self.rest(1.0, 0.0)),
        }
    }

    /// A move `gap` from its end (where it is less where it goes) at `speed` a second:
    /// its gap and speed `t` seconds on.
    fn after(self, gap: f32, speed: f32, t: f32) -> (f32, f32) {
        match self {
            Self::Spring { stiffness, damping } => {
                let w = stiffness.sqrt();
                if damping < 1.0 {
                    // A swing round the end, shrinking.
                    let (a, wd) = (damping * w, w * (1.0 - damping * damping).sqrt());
                    let b = (speed + a * gap) / wd;
                    let (sin, cos) = (wd * t).sin_cos();
                    let e = (-a * t).exp();
                    (e * (gap * cos + b * sin), e * (speed * cos - (a * b + wd * gap) * sin))
                } else {
                    // Critically damped: in, never past.
                    let c = speed + w * gap;
                    let e = (-w * t).exp();
                    ((gap + c * t) * e, (c - w * (gap + c * t)) * e)
                }
            }
            Self::Curve { ms, curve } => {
                let secs = ms as f32 / 1000.0;
                let p = (t / secs).min(1.0);
                (gap * (1.0 - bezier(curve, p)), -gap * slope(curve, p) / secs)
            }
        }
    }

    /// Seconds till that move is at rest: from then on it stays within a thousandth of its
    /// size of its end, and within half a dot on a long move (Compose's
    /// `PxVisibilityThreshold`), so the last step onto the end never shows: glide rests
    /// after 492 ms, settle 420 (the Apple Sheet's Motion row, worked out by this rule).
    fn rest(self, gap: f32, speed: f32) -> f32 {
        match self {
            _ if gap == 0.0 && speed == 0.0 => 0.0,
            Self::Curve { ms, .. } => ms as f32 / 1000.0,
            Self::Spring { stiffness, damping } => {
                let w = stiffness.sqrt();
                let near = ((gap.abs() + speed.abs() / w) * 1e-3).min(0.5);
                if damping < 1.0 {
                    // The swing's reach shrinks as e^(-a t).
                    let (a, wd) = (damping * w, w * (1.0 - damping * damping).sqrt());
                    (gap.hypot((speed + a * gap) / wd) / near).ln().max(0.0) / a
                } else {
                    // Its reach, (|gap| + |c| t) e^(-w t), shrinks past its top: halve the
                    // time between the top and 10 s till it is near.
                    let c = (speed + w * gap).abs();
                    let reach = |t: f32| (gap.abs() + c * t) * (-w * t).exp();
                    let (mut lo, mut hi) = (if c > 0.0 { (1.0 / w - gap.abs() / c).max(0.0) } else { 0.0 }, 10.0);
                    for _ in 0..40 {
                        let t = (lo + hi) / 2.0;
                        if reach(t) > near { lo = t } else { hi = t }
                    }
                    hi
                }
            }
        }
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

/// A value that moves to each new target from wherever it is now, at the speed it has.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    /// Its speed at `start`, a second.
    speed: f32,
    start: Instant,
    /// Seconds from `start` till it rests at `to`.
    rest: f32,
    motion: Motion,
}

impl Tween {
    pub fn new(value: f32, motion: Motion) -> Self {
        Self { from: value, to: value, speed: 0.0, start: Instant::now(), rest: 0.0, motion }
    }

    /// Its gap from `to` and its speed at `now`.
    fn state(&self, now: Instant) -> (f32, f32) {
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if t >= self.rest { (0.0, 0.0) } else { self.motion.after(self.from - self.to, self.speed, t) }
    }

    pub fn value(&self, now: Instant) -> f32 {
        self.to + self.state(now).0
    }

    pub fn go(&mut self, to: f32, now: Instant) {
        if to != self.to {
            self.go_with(to, now, self.motion);
        }
    }

    /// `go` on another motion: the calendar's month leaves fast and arrives slower.
    pub fn go_with(&mut self, to: f32, now: Instant, motion: Motion) {
        let (gap, speed) = self.state(now);
        let from = self.to + gap;
        *self = Self { from, to, speed, start: now, rest: motion.rest(from - to, speed), motion };
    }

    /// Both ends moved so the glide ends at `to`, how far along it is kept: one going to
    /// a place that itself moves (a cover gliding to a slot as the covers resize).
    pub fn follow(&mut self, to: f32) {
        (self.from, self.to) = (self.from + to - self.to, to);
    }

    /// Jump there and stop, no glide.
    pub fn set(&mut self, to: f32) {
        *self = Self { from: to, to, speed: 0.0, rest: 0.0, ..*self };
    }

    pub fn moving(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start).as_secs_f32() < self.rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Motion; 6] = [SPATIAL, SPATIAL_FAST, SLOW, EFFECTS, EFFECTS_FAST, EFFECTS_SLOW];
    const MS: Duration = Duration::from_millis(1);

    /// A move from 0 to 1 started at `t0`.
    fn unit(m: Motion, t0: Instant) -> Tween {
        let mut t = Tween::new(0.0, m);
        t.go(1.0, t0);
        t
    }

    /// The highest point of a move from 0 to 1, sampled every millisecond.
    fn peak(m: Motion) -> f32 {
        let t0 = Instant::now();
        let t = unit(m, t0);
        (0..1000).map(|i| t.value(t0 + MS * i)).fold(f32::MIN, f32::max)
    }

    #[test]
    fn every_spring_settles_on_its_end_in_its_time() {
        let t0 = Instant::now();
        for m in ALL {
            let t = unit(m, t0);
            assert!(t.value(t0).abs() < 1e-6, "{m:?} starts where it was");
            let end = t0 + m.duration();
            assert!(t.moving(end - MS) && !t.moving(end + MS), "{m:?} rests at its duration");
            assert!((t.value(end - MS) - 1.0).abs() < 2e-3, "{m:?} is near its end by then");
            assert_eq!(t.value(end + MS), 1.0);
        }
        // The Apple Sheet's Motion row: glide 492, settle 420; quick 140.
        let ms = ALL.map(|m| m.duration().as_millis());
        assert_eq!(ms, [492, 420, 492, 140, 140, 140], "{ms:?}");
        assert!(matches!(GLIDE, Motion::Spring { stiffness, .. } if (stiffness - 341.51).abs() < 0.01));
        assert!(matches!(SETTLE, Motion::Spring { stiffness, .. } if (stiffness - 438.65).abs() < 0.01));
    }

    #[test]
    fn spatial_overshoots_by_its_damping_effects_never() {
        // A spring of damping ratio z first swings past its end by e^(-z pi / sqrt(1 - z^2)).
        for (m, z) in [(SPATIAL, 0.82_f32), (SPATIAL_FAST, 0.86), (SLOW, 0.82)] {
            let top = 1.0 + (-z * std::f32::consts::PI / (1.0 - z * z).sqrt()).exp();
            assert!((peak(m) - top).abs() < 1e-4, "{m:?} peaks at {} not {top}", peak(m));
        }
        for m in [EFFECTS, EFFECTS_FAST, EFFECTS_SLOW] {
            assert!(peak(m) <= 1.0, "{m:?} passes its end");
        }
    }

    #[test]
    fn a_new_target_keeps_the_value_and_the_speed() {
        let t0 = Instant::now();
        let mut t = Tween::new(0.0, SPATIAL);
        t.go(100.0, t0);
        let now = t0 + MS * 50;
        let (gap, speed) = t.state(now);
        assert!(speed > 100.0, "on its way: {speed}");
        t.go(-50.0, now);
        let (gap2, speed2) = t.state(now);
        assert!((100.0 + gap - (-50.0 + gap2)).abs() < 1e-3 && (speed - speed2).abs() < 1e-3);
        // Still heading on the old way a moment later, turning.
        assert!(t.value(now + MS) > t.value(now));
        // Another spring keeps them too.
        t.go_with(0.0, now, SPATIAL_FAST);
        assert!((t.state(now).1 - speed).abs() < 1e-3);
    }

    #[test]
    fn follow_keeps_how_far_along_set_jumps() {
        let t0 = Instant::now();
        let mut t = Tween::new(10.0, SPATIAL);
        t.go(20.0, t0);
        let now = t0 + SPATIAL.duration() / 4;
        let mid = t.value(now);
        assert!(mid > 15.0 && t.moving(now));
        t.follow(25.0);
        assert!((t.value(now) - (mid + 5.0)).abs() < 1e-3);
        t.set(3.0);
        assert_eq!(t.value(now), 3.0);
        assert!(!t.moving(now));
    }

    #[test]
    fn a_curve_runs_its_set_time() {
        let fold = Motion::new(100, [0.3, 0.2, 0.5, 1.0]);
        let t0 = Instant::now();
        let t = unit(fold, t0);
        assert_eq!(fold.duration(), Duration::from_millis(100));
        assert!(t.moving(t0 + MS * 99) && !t.moving(t0 + MS * 100));
        assert!((t.value(t0 + MS * 50) - bezier([0.3, 0.2, 0.5, 1.0], 0.5)).abs() < 1e-3);
    }
}
