//! Counts of what was read, for the app's tests (its `diagnostics::probe`
//! reads them), kept per thread. `testing` builds only.

use std::sync::Mutex;
use std::thread::ThreadId;

/// What one thread read since it was last taken.
#[derive(Default, Clone, Copy, Debug)]
pub struct Reads {
    /// Calls of `Space::parsed`.
    pub parsed: usize,
    /// Calls of `Space::raw` (a line read from its file).
    pub raw: usize,
    /// A row's text tokenized for Syntax Color (`ParsedRow::message_kinds`, `line_kinds`).
    pub row_syntax: usize,
}

static THREADS: Mutex<Vec<(ThreadId, Reads)>> = Mutex::new(Vec::new());

fn here(f: impl FnOnce(&mut Reads)) {
    let id = std::thread::current().id();
    let mut v = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|t| t.0 == id).unwrap_or_else(|| {
        v.push((id, Reads::default()));
        v.len() - 1
    });
    f(&mut v[i].1);
}

/// What the threads `wanted` takes counted since the last `take`; they start again.
pub fn take(wanted: impl Fn(ThreadId) -> bool) -> Reads {
    let mut v = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = Reads::default();
    for (_, r) in v.iter_mut().filter(|t| wanted(t.0)) {
        let r = std::mem::take(r);
        all.parsed += r.parsed;
        all.raw += r.raw;
        all.row_syntax += r.row_syntax;
    }
    all
}

pub(super) fn parsed() {
    here(|r| r.parsed += 1);
}

pub(super) fn raw() {
    here(|r| r.raw += 1);
}

pub(super) fn row_syntax() {
    here(|r| r.row_syntax += 1);
}
