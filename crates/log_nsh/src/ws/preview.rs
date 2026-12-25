//! The Preview Tab: the one tab of the user's that the next thing looked at in the left dock takes the
//! place of (ADR-0056). Every other tab is kept. What puts a tab there and what keeps it is told here;
//! who shows and replaces it is the owner of what it shows (a Log Space's: `spaces::show::activate`).

use super::{StripTab, Ws};
use nsh_core::prelude::*;
use nsh_core::time::Instant;
use std::time::Duration;

/// Two presses at most this far apart are a double click. The strip and the dock are drawn again by the
/// first press, so the framework, which counts the clicks of one view, sees two single ones.
const DOUBLE: Duration = Duration::from_millis(500);

/// Where a tab is pressed: a press on a row and one on its tab are not a double click.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PressedOn {
    Row,
    Tab,
}

/// What the left dock was asked to look at and has not shown yet (its lines are read first).
#[derive(Clone, Default)]
struct Wish {
    last: Option<StripTab>,
    /// `last` is kept once it shows (a double click, faster than its lines were read): it takes the place of
    /// the Preview Tab all the same, as it does when the lines come between the two presses.
    keep: bool,
    /// Asked for before it: another press came first.
    late: Vec<StripTab>,
}

#[derive(Clone, Copy)]
pub struct Preview {
    tab: Signal<Option<StripTab>>,
    wish: Stored<Wish>,
    pressed: Stored<Option<(StripTab, PressedOn, Instant)>>,
}

impl Preview {
    pub fn new() -> Self {
        Preview { tab: signal(None), wish: stored(Wish::default()), pressed: stored(None) }
    }
    /// The Preview Tab. It may name a tab closed since: nothing draws it then.
    pub fn tab(self) -> ReadSignal<Option<StripTab>> {
        self.tab.read_only()
    }
}

/// `t` (None: no tab) is the Preview Tab from now on; the one before is kept, if it is still open.
pub fn set_preview(w: Ws, t: Option<StripTab>) {
    if w.preview.tab.with_untracked(|p| *p != t) {
        w.preview.tab.set(t);
    }
}

/// `t` is a kept tab from now on, also when it is still being read.
pub fn keep_tab(w: Ws, t: &StripTab) {
    if w.preview.tab.with_untracked(|p| p.as_ref() == Some(t)) {
        w.preview.tab.set(None);
    }
    w.preview.wish.with(|s| s.keep |= s.last.as_ref() == Some(t));
}

/// The user looks at `t` from the left dock: it opens in the Preview Tab, unless it has a tab.
/// What was asked before and is still being read does not show any more.
pub fn wish_preview(w: Ws, t: &StripTab) {
    w.preview.wish.with(|s| {
        s.late.retain(|x| x != t);
        s.keep = false;
        if let Some(before) = s.last.replace(t.clone()).filter(|x| x != t) {
            s.late.push(before);
        }
    });
}

/// `t` is opened to stay.
pub fn open_kept(w: Ws, t: &StripTab) {
    w.preview.wish.with(|s| {
        s.late.retain(|x| x != t);
        s.last.take_if(|x| x == t);
    });
}

/// How a tab asked for from the left dock shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    /// As the Preview Tab.
    Preview,
    /// In its place, and kept.
    Keep,
}

/// `t` shows now: how it was asked for from the left dock (None: opened to stay, elsewhere).
pub fn take_wish(w: Ws, t: &StripTab) -> Option<Asked> {
    w.preview.wish.with(|s| s.last.take_if(|x| x == t).map(|_| if s.keep { Asked::Keep } else { Asked::Preview }))
}

/// Whether `t` was asked for from the left dock and is still being read.
pub fn wished(w: Ws, t: &StripTab) -> bool {
    w.preview.wish.with(|s| s.last.as_ref() == Some(t))
}

/// `t` was read: whether another press came meanwhile, so it does not show.
pub fn overtaken(w: Ws, t: &StripTab) -> bool {
    w.preview.wish.with(|s| {
        let n = s.late.len();
        s.late.retain(|x| x != t);
        s.late.len() != n
    })
}

/// A press on `t`: whether it is the second of a double click.
pub fn pressed_twice(w: Ws, t: &StripTab, on: PressedOn) -> bool {
    let now = nsh_core::time::now();
    let before = w.preview.pressed.replace(Some((t.clone(), on, now)));
    let twice = before.is_some_and(|(x, place, at)| x == *t && place == on && now.duration_since(at) <= DOUBLE);
    if twice {
        // A third press is a first one again.
        w.preview.pressed.replace(None);
    }
    twice
}
