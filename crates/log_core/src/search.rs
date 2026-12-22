//! A Search compiled: its Engine and the color of each Phrase. Pure; the app's Search and Focus Find both use it.

use crate::palette::Tone;
use crate::search_color::{phrase_hues, phrase_rgb};
use crate::search_expr::{self, Matcher};
use regex::Regex;
use std::ops::Range;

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
    pub source: (String, bool),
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

    pub fn color(&self, i: usize) -> u32 {
        self.colors.get(i).or(self.colors.first()).copied().unwrap_or(crate::zed_theme::LOG_NSH_LIGHT.FIND)
    }
}

/// The Matches in use: the Search that found them (it also paints), the
/// matching rows ascending (the ruler counts them by stretch with `RowSet::partition_point`).
#[derive(Clone, Default)]
pub struct Matches {
    pub space: u64,
    pub compiled: Option<std::sync::Arc<Compiled>>,
    pub rows: std::sync::Arc<crate::row_set::RowSet>,
}

impl PartialEq for Matches {
    fn eq(&self, o: &Self) -> bool {
        let same_c = match (&self.compiled, &o.compiled) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.space == o.space && same_c && std::sync::Arc::ptr_eq(&self.rows, &o.rows)
    }
}
