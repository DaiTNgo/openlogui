//! Which records of a Live file's lines the Scope kept, for the OTLP lines it kept only some records of.
//!
//! A Live file holds the text of its lines whole, and its Line Index is built again from that text (the Live Window,
//! a Log Format). What the Scope kept of a line is judged once, when the line comes, so it is written down here:
//! a Line Index built later has the same rows, whatever the Scope is by then.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

/// The records kept of a line: their places in it (0-based), ascending.
pub type Places = Vec<u32>;

/// By line (0-based among the lines held); a line that is not here has all its records.
#[derive(Debug, Default)]
pub struct KeptRecords {
    lines: Mutex<BTreeMap<usize, Places>>,
}

impl KeptRecords {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<usize, Places>> {
        self.lines.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Of the lines from `first` on, those kept in part, each by its place among them.
    pub(crate) fn add(&self, first: usize, partly: Vec<(usize, Places)>) {
        if !partly.is_empty() {
            self.lock().extend(partly.into_iter().map(|(at, kept)| (first + at, kept)));
        }
    }

    /// The lines moved by `by` (`ArrivalTable::reframe`); `held` are held now.
    pub(crate) fn reframe(&self, by: isize, held: usize) {
        let mut lines = self.lock();
        if !lines.is_empty() {
            *lines = std::mem::take(&mut *lines)
                .into_iter()
                .filter_map(|(line, kept)| Some((line.checked_add_signed(by)?, kept)))
                .filter(|&(line, _)| line < held)
                .collect();
        }
    }

    /// What is kept of line `line`, when that is not all of it.
    pub(crate) fn of(&self, line: usize) -> Option<Places> {
        self.lock().get(&line).cloned()
    }
}
