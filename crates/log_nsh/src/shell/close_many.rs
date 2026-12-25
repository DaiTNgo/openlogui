//! Close Other Tabs and Close All Tabs: the user's tabs, of Log Spaces and pages alike. A page whose ×
//! would ask (a Log Format not saved, a command in a Device's Shell) asks here too, one page at a time.

use super::tab_order::user_strip;
use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::VecDeque;
use std::time::Duration;

/// The pages still to close, one after another.
#[derive(Clone, Default, PartialEq)]
struct Queue {
    /// The one that asks now.
    asks: Option<Page>,
    next: VecDeque<Page>,
    /// The tab to show at the end, unless a page stayed.
    then: Option<StripTab>,
}

#[derive(Clone, Copy)]
pub struct Closing(Signal<Queue>);

impl Closing {
    pub fn new() -> Self {
        Closing(signal(Queue::default()))
    }
}

/// The user's tab in front (None: an Agent Tab, or nothing). Not tracked.
pub(super) fn front(w: Ws) -> Option<StripTab> {
    if let Some(p) = w.page.get_untracked() {
        return Some(StripTab::Page(p));
    }
    let i = crate::spaces::show::shown_tab(w)?;
    w.tabs.with_untracked(|v| v.get(i).filter(|t| t.is_user()).map(super::tab_order::key_of))
}

/// Close Other Tabs: every tab of the user's but `keep` and the pinned ones. `keep` shows at the end.
pub(super) fn close_others(w: Ws, keep: &StripTab) {
    close(w, |t| t != keep, Some(keep.clone()));
}

/// Close All Tabs: every tab of the user's but the pinned ones.
pub(super) fn close_all(w: Ws) {
    close(w, |_| true, None);
}

fn close(w: Ws, gone: impl Fn(&StripTab) -> bool, then: Option<StripTab>) {
    let at_front = front(w);
    let (mut logs, mut pages) = (Vec::new(), VecDeque::new());
    for t in untracked(|| user_strip(w)).into_iter().filter(gone) {
        match t {
            StripTab::Page(p) => pages.push_back(p),
            log => logs.push(log),
        }
    }
    // The log that shows (under a page too) goes last: its neighbor shows then, and none is read on the way.
    let shown = crate::spaces::show::view_key(w).map(|(id, part)| StripTab::Log(id, part));
    logs.sort_by_key(|t| Some(t) == shown.as_ref());
    for t in &logs {
        if let Some(i) = w.tabs.with_untracked(|v| super::tab_order::place_of(v, t).filter(|&i| !v[i].pinned)) {
            crate::view::tabs::close_tab(w, i);
        }
    }
    // Closing a log shows the log beside it, or none: the page in front comes back until its own turn.
    if let Some(StripTab::Page(p)) = at_front
        && w.pages.with_untracked(|v| v.contains(&p))
    {
        show_page(w, p);
    }
    w.closing.0.set(Queue { asks: None, next: pages, then });
    step(w);
}

/// Whether the page `p` waits for an answer (or for its Device) before it closes. Tracked.
fn asking(w: Ws, p: &Page) -> bool {
    match p {
        Page::LogFormat(n) => crate::formats::editor::asks(w, n),
        Page::Device(n) => crate::devices::asks_to_close(w, n),
        _ => false,
    }
}

/// Goes on with the queue until a page asks, or it is empty.
fn step(w: Ws) {
    let mut q = w.closing.0.get_untracked();
    let open = |p: &Page| w.pages.with_untracked(|v| v.contains(p));
    if let Some(p) = q.asks.take() {
        if open(&p) {
            if untracked(|| asking(w, &p)) {
                return;
            }
            // Cancel: it stays, in front.
            q.then = None;
        }
    }
    while let Some(p) = q.next.pop_front() {
        super::page::close_page(w, &p);
        if open(&p) {
            q.asks = Some(p);
            w.closing.0.set(q);
            return;
        }
    }
    if let Some(t) = q.then.take()
        && front(w).as_ref() != Some(&t)
    {
        super::keys::show_tab(w, &t);
    }
    w.closing.0.set(q);
}

/// Goes on once the page that asks was answered. Called once, at the window's start.
pub fn install(w: Ws) {
    effect(move || {
        let Some(p) = w.closing.0.with(|q| q.asks.clone()) else { return };
        if w.pages.with(|v| v.contains(&p)) && asking(w, &p) {
            return;
        }
        // An answer takes the question away first and closes the page after: looked at once both are done.
        w.root.run(|| set_timeout(Duration::ZERO, move || step(w)));
    });
}
