//! What a window keeps beside the page it shows, and its answer to the page's acts: the
//! code block under the pointer and the one just copied (its check for a second), each
//! fold's glide, the details' heading pointed at, the room the words were measured in.
//! Notes' own until the shell's right panel drew a page too (Right Panel Split step 3,
//! 2026-11-26): one copy for every app showing a page.

use std::collections::HashMap;
use std::time::Duration;

use iced::Task;
use iced::time::Instant;

use super::{Act, Fold, Look, Page, Spot, doc, fold};
use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion::Tween;

/// Obsidian's copy button shows its check this long (`setTimeout(..., 1e3)`).
const COPIED: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Reading {
    /// The code block under the pointer; the one just copied (and which copy).
    hover: Option<usize>,
    copied: Option<(usize, u64)>,
    copies: u64,
    /// Each fold moved, gliding, and how open it is now (0 shut, 1 open).
    folds: HashMap<Fold, Tween>,
    open: HashMap<Fold, f32>,
    details_over: bool,
}

impl Reading {
    /// What the page is drawn with: the colours, the round tick's check, the code block's
    /// copy picture and its check.
    pub fn look<'a>(&'a self, c: Colours, check: &'a Pair, copy: &'a Pair, copied: &'a Pair) -> Look<'a> {
        Look { c, check, copy, copied, hover: self.hover, done: self.copied.map(|(at, _)| at), open: &self.open, details_over: self.details_over }
    }

    /// The page's act on `page`: answered here, or handed back for the window (a link to
    /// follow, a measured spot to jump to; the page's top also sets its room). A copy
    /// writes the block's words and says `done(n)` a second later (`copy_done`).
    pub fn act<M: Send + 'static>(&mut self, act: Act, page: &mut Page, done: impl Fn(u64) -> M + Send + 'static) -> (Task<M>, Option<Act>) {
        match act {
            Act::CodeIn(at) => self.hover = at,
            Act::DetailsOver(over) => self.details_over = over,
            Act::Fold(f, was_open) => {
                let now = Instant::now();
                let (to, motion) = if was_open { (0.0, fold::SHUT) } else { (1.0, fold::OPEN) };
                let t = self.folds.entry(f).or_insert_with(|| Tween::new(if was_open { 1.0 } else { 0.0 }, motion));
                t.go_with(to, now, motion);
                self.open.insert(f, t.value(now));
            }
            Act::Copy(at) => {
                let words = code_text(&page.doc.blocks, at).unwrap_or_default();
                self.copies += 1;
                self.copied = Some((at, self.copies));
                let n = self.copies;
                return (Task::batch([iced::clipboard::write(words), crate::off(move || std::thread::sleep(COPIED), move |_| done(n))]), None);
            }
            Act::Spot(Spot::Top, r) => {
                if (page.room - r.width).abs() >= 1.0 {
                    page.room = r.width;
                }
                return (Task::none(), Some(act));
            }
            Act::Link(_) | Act::Spot(..) => return (Task::none(), Some(act)),
        }
        (Task::none(), None)
    }

    /// Copy `n`'s second is up: its check goes, unless a newer copy took it.
    pub fn copy_done(&mut self, n: u64) {
        if self.copied.is_some_and(|(_, c)| c == n) {
            self.copied = None;
        }
    }

    /// A frame while a fold moves (`moving`): each fold where it is now.
    pub fn frame(&mut self, now: Instant) {
        for (f, t) in &self.folds {
            self.open.insert(*f, t.value(now));
        }
    }

    /// A fold still moving, or one frame past its end so it lands there: frames wanted.
    pub fn moving(&self, now: Instant) -> bool {
        self.folds.iter().any(|(f, t)| t.moving(now) || self.open.get(f) != Some(&t.value(now)))
    }
}

/// The words of the page's code block `at` (counted as `doc` counts them).
fn code_text(blocks: &[doc::Block], at: usize) -> Option<String> {
    blocks.iter().find_map(|b| match b {
        doc::Block::Code { text, at: a } if *a == at => Some(text.clone()),
        doc::Block::Quote(inner) | doc::Block::Callout { blocks: inner, .. } => code_text(inner, at),
        doc::Block::List { items, .. } => items.iter().find_map(|i| code_text(&i.blocks, at)),
        _ => None,
    })
}
