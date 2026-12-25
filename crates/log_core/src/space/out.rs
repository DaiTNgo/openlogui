//! The cells of rows for a chosen list of columns, as text (`row_text` writes them out).

use super::space::Space;
use crate::row_text::{COLUMNS, OutRow};
use std::collections::HashSet;

/// The most rows of one block (a Parent Line and its Continuation Lines) read together.
const BLOCK_MAX: usize = 500;

impl Space {
    /// The columns beyond the fixed ones: the Log Format's and the Detected
    /// Fields (blocking).
    pub fn field_names(&self) -> Vec<String> {
        let mut fields = self.reading.fields.clone();
        fields.extend(self.with_rows(|_, index| index.columns_in_use().map(|c| c.key.clone()).collect::<Vec<_>>()));
        // `timestamp` is the column `time`.
        let mut seen = HashSet::new();
        fields.retain(|f| f != "timestamp" && !COLUMNS.contains(&f.as_str()) && seen.insert(f.clone()));
        fields
    }

    /// The cells of `rows` for `columns` (names as `row_text::check_columns` gives them), and with
    /// `with_block` the Continuation Lines of a Parent Line (stored text), each row once.
    ///
    /// With `with_block` a Continuation Line comes as its Parent Line with its
    /// block, and a row already in a block is not given again. A row that is
    /// not there is left out.
    pub fn out_rows(&self, rows: &[usize], columns: &[String], with_block: bool) -> Vec<OutRow> {
        let mut given = HashSet::new();
        let mut out = Vec::with_capacity(rows.len());
        for &n in rows {
            if n >= self.len() || (with_block && given.contains(&n)) {
                continue;
            }
            let block = if with_block { self.block(n, BLOCK_MAX) } else { vec![n] };
            let Some((&head, rest)) = block.split_first() else { continue };
            given.extend(block.iter().copied());
            let Some(line) = self.line_label(head) else { continue };
            let Some(r) = self.parsed(head, 1).pop() else { continue };
            let cells = columns
                .iter()
                .map(|c| match c.as_str() {
                    "row" => head.to_string(),
                    "time" => r.time().to_string(),
                    "level" => r.level().to_string(),
                    "module" => r.tag().to_string(),
                    "message" => r.message().to_string(),
                    "source" => r.source.to_string(),
                    "line" => line.clone(),
                    "raw" => r.raw.to_string(),
                    field => r.field(field).0.to_string(),
                })
                .collect();
            let block = rest.iter().filter_map(|&n| self.line_text(n)).map(|t| t.to_string()).collect();
            out.push(OutRow { row: head, cells, block });
        }
        out
    }
}
