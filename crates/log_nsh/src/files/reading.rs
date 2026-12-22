//! What a row of the Parsed View is drawn with: the colors of the Theme in use
//! over the rows `log_core::space::reading` reads (re-exported here).

use crate::kit::token_color;
use crate::kit::tokens::Palette;
pub use crate::kit::{level_color, spans_of}; // layout shim: ticket 19
use log_core::model::LogLevel;
use log_core::syntax_color::TokenKind;
pub use log_core::space::reading::*;
use std::ops::Range;

fn colored(kinds: &[(Range<usize>, TokenKind)], p: &Palette) -> Vec<(Range<usize>, u32)> {
    kinds.iter().map(|(r, k)| (r.clone(), token_color(p, *k))).collect()
}

/// The colors of a [`ParsedRow`] in a [`Palette`]; a row keeps none.
pub trait ParsedRowColors {
    /// The color of the LEVEL cell in the Palette `p`.
    fn level_rgb(&self, p: &Palette) -> u32;
    /// Syntax Color of MESSAGE in the palette `p`: tokenized the first
    /// time, kept with the row.
    fn message_syntax(&self, p: &Palette) -> Vec<(Range<usize>, u32)>;
    /// Syntax Color of the whole stored line, as `message_syntax`.
    fn line_syntax(&self, p: &Palette) -> Vec<(Range<usize>, u32)>;
}

impl ParsedRowColors for ParsedRow {
    fn level_rgb(&self, p: &Palette) -> u32 {
        level_color(p, self.level_kind.unwrap_or(LogLevel::Debug))
    }

    fn message_syntax(&self, p: &Palette) -> Vec<(Range<usize>, u32)> {
        colored(self.message_kinds(), p)
    }

    fn line_syntax(&self, p: &Palette) -> Vec<(Range<usize>, u32)> {
        colored(self.line_kinds(), p)
    }
}

/// The color of a gutter tick in the Theme in use.
pub fn mark_color(p: &Palette, mark: u32) -> u32 {
    match mark {
        ERROR_MARK => p.error(),
        WARN_MARK => p.warn_dot(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_and_warn_marks_are_non_rgb_ids_mapped_to_theme_tokens() {
        let p = Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT);
        assert!(ERROR_MARK > 0xFF_FFFF);
        assert!(WARN_MARK > 0xFF_FFFF);
        assert_ne!(ERROR_MARK, WARN_MARK);
        assert_eq!(mark_color(&p, ERROR_MARK), p.error());
        assert_eq!(mark_color(&p, WARN_MARK), p.warn_dot());
    }
}
