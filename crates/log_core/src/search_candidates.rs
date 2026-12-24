//! Where in a block of many lines a Search may match: one regex run over the
//! whole block, which skips the lines between two candidates without looking
//! at each (as ripgrep does), so a line is tested only where it may match.
//!
//! The regex is **looser** than the Search, never stricter: every line the
//! Search matches holds a match of it, and that match does not leave the line.
//! What it finds is a candidate; the Search itself then decides on that line.
//! So Unicode case, NFC, Phrases, `&&` and anchors stay as the Search has them.

use crate::search_expr::{REGEX_DFA_LIMIT, REGEX_SIZE_LIMIT};
use regex::{Regex, RegexBuilder};
use regex_syntax::hir::{Class, ClassBytes, ClassBytesRange, ClassUnicode, ClassUnicodeRange, Hir, HirKind};
use std::sync::OnceLock;

/// A regex run on millions of short lines by every thread of the pool at once.
/// Threads that share one `Regex` queue for its scratch memory on each call,
/// which costs more than the match itself; a clone has scratch of its own (and
/// shares the compiled program), so each pool thread gets one.
pub(crate) struct ScanRegex {
    pub(crate) re: Regex,
    /// By the thread's index in the pool; made by the first scan.
    per_thread: OnceLock<Vec<Regex>>,
}

impl ScanRegex {
    pub(crate) fn new(re: Regex) -> Self {
        Self { re, per_thread: OnceLock::new() }
    }

    /// The calling thread's copy.
    fn own(&self) -> &Regex {
        // Off the pool the shared one does, and the pool is not started for its size.
        let own = rayon::current_thread_index().and_then(|i| {
            self.per_thread.get_or_init(|| vec![self.re.clone(); rayon::current_num_threads()]).get(i)
        });
        own.unwrap_or(&self.re)
    }

    pub(crate) fn is_match(&self, line: &str) -> bool {
        self.own().is_match(line)
    }
}

/// The looser regex of a Search.
pub(crate) struct Candidates(ScanRegex);

impl Candidates {
    /// Those of a Search Expression, from `Matcher::candidate_pattern`.
    pub(crate) fn of_pattern(pattern: &str) -> Option<Self> {
        let re = RegexBuilder::new(pattern).size_limit(REGEX_SIZE_LIMIT).dfa_size_limit(REGEX_DFA_LIMIT).build().ok()?;
        Some(Self(ScanRegex::new(re)))
    }

    /// Those of a regex Search. `None` when it can match no text at all: every line is a candidate then.
    pub(crate) fn of_regex(text: &str) -> Option<Self> {
        let hir = regex_syntax::ParserBuilder::new().case_insensitive(true).build().parse(text).ok()?;
        let hir = within_a_line(hir);
        if hir.properties().minimum_len() == Some(0) {
            return None;
        }
        Self::of_pattern(&hir.to_string())
    }

    /// The start of the first candidate at or after byte `from` of `block`.
    pub(crate) fn find(&self, block: &str, from: usize) -> Option<usize> {
        self.0.own().find_at(block, from).map(|m| m.start())
    }
}

/// `hir` with no assertion (`^`, `$`, `\b` see the ends of a line, which a
/// block has not; without them it only matches more) and with no line break in
/// a class (a line holds none, and a match must not run on over the lines).
fn within_a_line(hir: Hir) -> Hir {
    match hir.into_kind() {
        HirKind::Empty | HirKind::Look(_) => Hir::empty(),
        HirKind::Literal(l) => Hir::literal(l.0),
        HirKind::Class(Class::Unicode(mut c)) => {
            c.difference(&ClassUnicode::new([ClassUnicodeRange::new('\n', '\n')]));
            Hir::class(Class::Unicode(c))
        }
        HirKind::Class(Class::Bytes(mut c)) => {
            c.difference(&ClassBytes::new([ClassBytesRange::new(b'\n', b'\n')]));
            Hir::class(Class::Bytes(c))
        }
        HirKind::Repetition(mut r) => {
            r.sub = Box::new(within_a_line(*r.sub));
            Hir::repetition(r)
        }
        HirKind::Capture(c) => within_a_line(*c.sub),
        HirKind::Concat(parts) => Hir::concat(parts.into_iter().map(within_a_line).collect()),
        HirKind::Alternation(parts) => Hir::alternation(parts.into_iter().map(within_a_line).collect()),
    }
}
