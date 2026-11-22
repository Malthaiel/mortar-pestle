//! The calendar (Calendar Panel plan): the clock menu's month (`month.rs`), and
//! from step 2 the left panel this file becomes, the month inside it. Its saved
//! file: `ics.rs` (the standard calendar format) and `store.rs` (items, repeats,
//! the three repeat edits, saving), step 1.

// The saved file: nothing calls it until step 2 puts the panel on screen (the
// month already uses `ics`'s day maths).
#[allow(dead_code)]
mod ics;
mod month;
#[allow(dead_code)]
mod store;

pub use month::Calendar;
