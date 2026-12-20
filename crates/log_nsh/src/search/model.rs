//! A Search compiled: its Engine, Matches, the signals a Search keeps.

use crate::kit::*;
use crate::ws::*;
use log_core::palette::Tone;
use log_core::row_set::RowSet;
use log_core::search_color::{phrase_hues, phrase_rgb};
use log_core::search_expr::{self, Matcher};
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use regex::Regex;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

/// How long typing must pause before the Matches are looked for.
pub(super) const PAUSE: Duration = Duration::from_millis(100);
/// How often a running scan publishes progress to its UI signal.
pub(super) const PROGRESS_TICK: Duration = Duration::from_millis(120);
/// Rows scanned between two looks at whether the scan is still wanted.
pub(super) const SCAN_BLOCK: usize = 65_536;

enum Engine {
    Expr(Matcher),
    Regex(Regex),
}

/// A Search ready to run on lines: a Search Expression or one regex, and the
/// color of each of its Phrases (one color for a regex).
pub struct Compiled {
    engine: Engine,
    pub colors: Vec<u32>,
    /// The text and whether it is a regex, it was compiled from.
    pub(super) source: (String, bool),
}

/// A Search that paints, compared by what it was compiled from: Search
/// compiles it again for every Live batch, the rows it paints stay the same.
#[derive(Clone, Default)]
pub struct SameSearch(pub Option<Arc<Compiled>>);

impl PartialEq for SameSearch {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || (a.source == b.source && a.colors == b.colors),
            (None, None) => true,
            _ => false,
        }
    }
}

/// Why the field holds no valid Search, and where in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bad {
    pub message: String,
    pub span: Range<usize>,
}

impl Compiled {
    /// `Ok(None)` for an empty field.
    /// `tone`: the Highlight Palette's tone the Phrase colors are made for (`colors::tone()` on the engine
    /// thread; a caller off it, or one that only matches, passes `Tone::Light`: it never reads them).
    pub fn compile(text: &str, regex: bool, tone: Tone) -> Result<Option<Compiled>, Bad> {
        match search_expr::compile(text, regex) {
            Ok(None) => Ok(None),
            Ok(Some(search_expr::Compiled::Regex(re))) => {
                let colors = vec![phrase_rgb(phrase_hues(&[text])[0], tone)];
                Ok(Some(Compiled { engine: Engine::Regex(re), colors, source: (text.to_string(), true) }))
            }
            Ok(Some(search_expr::Compiled::Expr(m))) => {
                let colors = phrase_hues(&m.phrase_keys()).into_iter().map(|h| phrase_rgb(h, tone)).collect();
                Ok(Some(Compiled { engine: Engine::Expr(m), colors, source: (text.to_string(), false) }))
            }
            Err(e) => {
                let span = e.span(text);
                let message = match e {
                    search_expr::CompileError::Regex { reason } => format!("Not a valid regex: {reason}"),
                    search_expr::CompileError::Expr(e) => {
                        let msg = e.message();
                        let mut c = msg.chars();
                        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                    }
                };
                Err(Bad { message, span })
            }
        }
    }

    pub fn is_match(&self, line: &str) -> bool {
        match &self.engine {
            Engine::Expr(m) => m.is_match(line),
            Engine::Regex(r) => r.is_match(line),
        }
    }

    /// The matched stretches of `s`, sorted and apart, each with the index of its color.
    pub fn ranges(&self, s: &str) -> Vec<(usize, usize, usize)> {
        match &self.engine {
            Engine::Expr(m) => m.find_phrase_ranges(s).into_iter().map(|r| (r.start, r.end, r.phrase)).collect(),
            Engine::Regex(r) => r.find_iter(s).filter(|m| !m.is_empty()).map(|m| (m.start(), m.end(), 0)).collect(),
        }
    }

    /// Whether this Search was compiled from `text` with the Regex switch at `regex`.
    pub fn compiled_from(&self, text: &str, regex: bool) -> bool {
        self.source.1 == regex && self.source.0 == text
    }

    pub(crate) fn color(&self, i: usize) -> u32 {
        self.colors.get(i).or(self.colors.first()).copied().unwrap_or(log_core::zed_theme::LOG_NSH_LIGHT.FIND)
    }
}

/// The Matches in use: the Search that found them (it also paints), the
/// matching rows ascending (the ruler counts them by stretch with `RowSet::partition_point`).
#[derive(Clone, Default)]
pub struct Matches {
    pub space: u64,
    pub compiled: Option<Arc<Compiled>>,
    pub rows: Arc<RowSet>,
}

impl PartialEq for Matches {
    fn eq(&self, o: &Self) -> bool {
        let same_c = match (&self.compiled, &o.compiled) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.space == o.space && same_c && Arc::ptr_eq(&self.rows, &o.rows)
    }
}

/// Search's signals (one field of `Ws`).
#[derive(Clone, Copy)]
pub struct Search {
    /// The Matches in use. The Focus Pane lists `found.rows`.
    pub found: Signal<Matches>,
    /// Why the field's text is no valid Search (the Matches above stay).
    pub error: Signal<Option<Bad>>,
    /// A scan for the typed Search is running or waiting for the pause.
    pub pending: Signal<bool>,
    /// Current scan percentage (`Some(0..=100)`) for user-initiated scans.
    pub progress: Signal<Option<u8>>,
    /// The field has the keyboard focus: ↑↓ and ⇧Enter move between the Matches.
    pub focused: Signal<bool>,
    /// The field, for ⌘F.
    pub field: ElementRef,
    /// The scan of the newest Search typed: a newer one stops it. The
    /// window's own (the user's View); each Agent Tab's View has its own.
    pub run: crate::filter::compute::Latest,
}

impl Search {
    pub fn new() -> Self {
        Search {
            found: signal(Matches::default()),
            error: signal(None),
            pending: signal(false),
            progress: signal(None),
            focused: signal(false),
            field: element_ref(),
            run: crate::filter::compute::Latest::new(),
        }
    }
}
