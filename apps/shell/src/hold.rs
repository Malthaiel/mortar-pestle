//! Why a panel grown out of the frame shows and holds the keys: ONE rule for the left
//! panel (`calendar::Panel`), the right panel (`main.rs` `Panel`) and the music box
//! (`music::Top`). They kept a copy each until 2026-11-24, and a fix to one never reached
//! the others (his ask: "they are just mirrored panels after all"). A change to when a
//! panel shows, shuts or takes the keys goes here, for all three.

/// Made with the panel on each open, dropped with it.
#[derive(Debug)]
pub struct Hold {
    /// The pointer on its edge strip (the right panel's: either of its two; the music
    /// box's: its stretch of the bar).
    edge: bool,
    /// The pointer on the panel.
    over: bool,
    /// Opened by its shortcut (Super+C, a clock day, the music key): held till
    /// the pointer has come in and left.
    key: bool,
    entered: bool,
    /// Shut on purpose (Esc, its shortcut, the other one opening over it), though held.
    pub shut: bool,
}

impl Hold {
    pub fn new(key: bool, edge: bool) -> Self {
        Self { edge, over: false, key, entered: false, shut: false }
    }

    /// Open while the pointer is on it or its edge strip, or, opened by its shortcut,
    /// till the pointer has come in and left; `also`: what else holds that panel (a held
    /// drag, its pin, the bar under it, a menu, typing's Open window).
    pub fn open(&self, also: bool) -> bool {
        !self.shut && (also || (self.key && !self.entered) || self.edge || self.over)
    }

    /// It holds the keys (Esc, typing) while the pointer is on it or on its edge strip:
    /// a pointer pushed against the screen's edge is on the strip, not the panel (each
    /// panel takes the pointer only inside the frame's room; his find 2026-11-23).
    pub fn keys(&self) -> bool {
        self.over || self.edge
    }

    pub fn over(&self) -> bool {
        self.over
    }

    /// The pointer on its edge strip.
    pub fn on_edge(&self) -> bool {
        self.edge
    }

    pub fn hover(&mut self, on: bool) {
        self.over = on;
        self.entered |= on;
    }

    /// The pointer onto or off its edge strip. Coming back onto it opens one shut on
    /// purpose again, while it still slides away (the music box's way, 2026-11-24).
    pub fn edge(&mut self, on: bool) {
        self.shut &= !(on && !self.edge);
        self.edge = on;
    }

    /// Its shortcut again: shut when it shows (true); while it slides away, held again
    /// as just opened so.
    pub fn press(&mut self, also: bool) -> bool {
        if self.open(also) {
            self.shut = true;
            return true;
        }
        self.again();
        false
    }

    /// Held again, as just opened by its shortcut.
    pub fn again(&mut self) {
        (self.key, self.entered, self.shut) = (true, false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::Hold;

    #[test]
    fn a_key_holds_till_in_and_out() {
        let mut h = Hold::new(true, false);
        assert!(h.open(false));
        h.hover(true);
        assert!(h.open(false));
        h.hover(false);
        assert!(!h.open(false));
        assert!(h.open(true), "what else holds it still does");
    }

    #[test]
    fn the_edge_brings_back_one_shut_on_purpose() {
        let mut h = Hold::new(false, true);
        h.shut = true;
        h.edge(true);
        assert!(!h.open(false), "still on the strip is no fresh arrival");
        h.edge(false);
        assert!(!h.open(false));
        h.edge(true);
        assert!(h.open(false));
    }

    #[test]
    fn a_press_shuts_or_holds_again() {
        let mut h = Hold::new(false, true);
        assert!(h.press(false));
        assert!(!h.open(false));
        h.edge(false);
        assert!(!h.press(false), "sliding away: held again");
        assert!(h.open(false));
        h.hover(true);
        h.hover(false);
        assert!(!h.open(false));
    }

    #[test]
    fn keys_on_the_edge_or_the_panel() {
        let mut h = Hold::new(true, false);
        assert!(!h.keys(), "held by its shortcut, the pointer elsewhere");
        h.edge(true);
        assert!(h.keys());
        h.edge(false);
        h.hover(true);
        assert!(h.keys());
    }
}
