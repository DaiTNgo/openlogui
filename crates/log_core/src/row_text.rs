//! Rows as the answer to an agent: a tab-separated table or JSON objects.
//!
//! Only the chosen columns are given. It is pure: the caller reads the cells.
//!
//! In a text answer, a line that starts with `\> ` is a Continuation Line of
//! the row above, and one that starts with `\# ` is a note about the answer.
//! No row can start so: a backslash in a cell is always written `\\`.
//!
//! What folding compares, between a row and the first row of its run:
//!
//! - [`Fold::Same`]: every chosen column but `row`, `line` and `time`, and
//!   the block. `raw` is compared whole, and it holds the time: with `raw`
//!   chosen only rows of the very same stored text are folded.
//! - [`Fold::Similar`]: the same, but `message` by its masked text
//!   ([`mask`]). `raw` and the block are still compared whole, so with `raw`
//!   chosen it folds no more than `Same` does.
//!
//! When no chosen column is compared (only `row`, `line`, `time`), nothing is
//! folded.

use crate::pattern::mask::mask;
use serde_json::{Map, Value};
use std::fmt::Write as _;

/// How the rows are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

/// Which rows of a run come as one (text only; JSON is never folded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Same,
    Similar,
    Off,
}

/// How to write an answer.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub format: Format,
    pub fold: Fold,
    /// The most characters of the whole answer.
    pub max_chars: Option<usize>,
}

/// One row to write.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutRow {
    /// The row's number (0-based), to read on from.
    pub row: usize,
    /// One cell per chosen column, in their order.
    pub cells: Vec<String>,
    /// The Continuation Lines of a Parent Line.
    pub block: Vec<String>,
}

/// The answer and what it holds.
#[derive(Clone, Debug, Default)]
pub struct Output {
    /// The table (Format::Text), else empty.
    pub text: String,
    /// One object per row, only the chosen columns, `block` when it has one (Format::Json), else empty.
    pub rows: Vec<serde_json::Value>,
    /// Rows given, folded ones included.
    pub shown: usize,
    /// Rows folded into another one.
    pub folded: usize,
    /// Rows left out by `max_chars`.
    pub left: usize,
    /// The first row left out.
    pub next_row: Option<usize>,
}

/// The fixed column names, in their usual order.
pub const COLUMNS: &[&str] = &["row", "time", "level", "module", "message", "source", "line", "raw"];

/// `asked` checked against COLUMNS and the Detected Fields; Err lists the names there are.
/// A name asked twice is given once.
pub fn check_columns(asked: &[String], fields: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::with_capacity(asked.len());
    for name in asked {
        if !COLUMNS.contains(&name.as_str()) && !fields.contains(name) {
            let mut all: Vec<&str> = COLUMNS.to_vec();
            for field in fields {
                if !all.contains(&field.as_str()) {
                    all.push(field);
                }
            }
            return Err(format!("unknown column `{name}`; the columns are: {}", all.join(", ")));
        }
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    Ok(out)
}

/// Write `rows`, whose cells are those of `columns`. A cell is never cut, and
/// the first row is given whole even when it alone is over `max_chars`.
pub fn render(columns: &[String], rows: &[OutRow], o: &Options) -> Output {
    match o.format {
        Format::Text => table(columns, rows, o),
        Format::Json => objects(columns, rows, o.max_chars),
    }
}

/// The cell of column `i`, empty when the row has none.
fn cell(row: &OutRow, i: usize) -> &str {
    row.cells.get(i).map_or("", String::as_str)
}

/// Add `text` so that it stays inside one cell of one line.
fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            // The two Unicode line breaks are not control characters.
            c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => {
                // Writing to a String does not fail.
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
}

/// Rows one after the other that are written as one.
struct Run {
    /// Index of the first row.
    start: usize,
    /// How many rows.
    len: usize,
    /// Whether a MESSAGE differs from the first one (`Similar` only).
    differs: bool,
}

fn runs(columns: &[String], rows: &[OutRow], fold: Fold) -> Vec<Run> {
    let compared: Vec<usize> = (0..columns.len())
        .filter(|&i| !matches!(columns[i].as_str(), "row" | "line" | "time"))
        .collect();
    let message = columns.iter().position(|c| c == "message").filter(|_| fold == Fold::Similar);
    let foldable = fold != Fold::Off && !compared.is_empty();
    let mut out: Vec<Run> = Vec::new();
    // The masked MESSAGE of the open run's first row, made when first needed.
    let mut first_mask: Option<String> = None;
    for (at, row) in rows.iter().enumerate() {
        if let Some(run) = out.last_mut().filter(|_| foldable) {
            let first = &rows[run.start];
            let rest_equal = first.block == row.block
                && compared.iter().all(|&i| Some(i) == message || cell(first, i) == cell(row, i));
            if rest_equal {
                let same = message.is_none_or(|i| cell(first, i) == cell(row, i));
                let fits = same
                    || message.is_some_and(|i| {
                        let masked = first_mask.get_or_insert_with(|| mask(cell(first, i)).text);
                        *masked == mask(cell(row, i)).text
                    });
                if fits {
                    run.len += 1;
                    run.differs |= !same;
                    continue;
                }
            }
        }
        first_mask = None;
        out.push(Run { start: at, len: 1, differs: false });
    }
    out
}

/// The notes under a table. `left` is the rows left out and the first of them.
fn notes(folded: bool, differs: bool, timed: bool, left: Option<(usize, usize)>) -> String {
    let mut out = String::new();
    if folded {
        out.push_str("\\# ×n: a run of n rows as one");
        if timed {
            out.push_str(", then the time of the last");
        }
        out.push('\n');
    }
    if differs {
        out.push_str("\\# similar messages folded: the values shown are the first row's\n");
    }
    if let Some((count, next)) = left {
        let noun = if count == 1 { "row" } else { "rows" };
        let _ = writeln!(out, "\\# {count} {noun} left, read on from row {next}");
    }
    out
}

fn table(columns: &[String], rows: &[OutRow], o: &Options) -> Output {
    // A column equal in every row is said once; not `row`, and not for one row.
    let mut constant: Vec<bool> = (0..columns.len())
        .map(|i| {
            rows.len() > 1
                && columns[i] != "row"
                && rows.iter().all(|r| cell(r, i) == cell(&rows[0], i))
        })
        .collect();
    // A table needs a column.
    if constant.iter().all(|&c| c) {
        constant.fill(false);
    }

    let mut head = String::new();
    if let Some(first) = rows.first() {
        for (i, name) in columns.iter().enumerate().filter(|&(i, _)| constant[i]) {
            escape(&mut head, name);
            head.push_str(": ");
            escape(&mut head, cell(first, i));
            head.push('\n');
        }
    }
    let kept: Vec<usize> = (0..columns.len()).filter(|&i| !constant[i]).collect();
    for (n, &i) in kept.iter().enumerate() {
        if n > 0 {
            head.push('\t');
        }
        escape(&mut head, &columns[i]);
    }
    head.push('\n');

    let time = columns.iter().position(|c| c == "time");
    let head_chars = head.chars().count();
    let mut body = String::new();
    // What is given so far: bytes of `body`, rows and runs, and the notes.
    let (mut end, mut shown, mut given, mut seen) = (0, 0, 0, 0);
    let mut tail = String::new();
    let (mut chars, mut folded, mut differs) = (0, false, false);
    for run in runs(columns, rows, o.fold) {
        let from = body.len();
        let first = &rows[run.start];
        for (n, &i) in kept.iter().enumerate() {
            if n > 0 {
                body.push('\t');
            }
            escape(&mut body, cell(first, i));
        }
        if run.len > 1 {
            // Cells hold no tab, so these cannot come from log text.
            let _ = write!(body, "\t×{}", run.len);
            if let Some(t) = time {
                body.push('\t');
                escape(&mut body, cell(&rows[run.start + run.len - 1], t));
            }
        }
        body.push('\n');
        for line in &first.block {
            body.push_str("\\> ");
            escape(&mut body, line);
            body.push('\n');
        }
        chars += body[from..].chars().count();
        seen += 1;
        folded |= run.len > 1;
        differs |= run.differs;
        let through = run.start + run.len;
        let left = rows.get(through).map(|next| (rows.len() - through, next.row));
        let note = notes(folded, differs, time.is_some(), left);
        // The last line break is not part of the answer.
        let total = (head_chars + chars + note.chars().count()).saturating_sub(1);
        if given == 0 || o.max_chars.is_none_or(|max| total <= max) {
            (end, shown, given) = (body.len(), through, seen);
            tail = note;
        }
        // Over even without notes: no later row can fit.
        if o.max_chars.is_some_and(|max| head_chars + chars > max.saturating_add(1)) {
            break;
        }
    }

    let mut text = head;
    text.push_str(&body[..end]);
    text.push_str(&tail);
    text.pop();
    Output {
        text,
        rows: Vec::new(),
        shown,
        folded: shown - given,
        left: rows.len() - shown,
        next_row: rows.get(shown).map(|r| r.row),
    }
}

/// The parts of the `line` cell of a record, "12, record 3 of 8": line, record, records.
fn record_of_line(cell: &str) -> Option<(u64, u64, u64)> {
    let (line, rest) = cell.split_once(", record ")?;
    let (n, of) = rest.split_once(" of ")?;
    Some((line.parse().ok()?, n.parse().ok()?, of.parse().ok()?))
}

fn object(columns: &[String], row: &OutRow) -> Value {
    let mut out = Map::new();
    for (i, name) in columns.iter().enumerate() {
        let text = cell(row, i);
        let value = match name.as_str() {
            // A record's cell says which one too: `line` stays the number, `record` says the rest.
            "line" if record_of_line(text).is_some() => {
                let Some((line, n, of)) = record_of_line(text) else { continue };
                out.insert("record".to_string(), serde_json::json!({ "n": n, "of": of }));
                Value::from(line)
            }
            "row" | "line" => text.parse::<u64>().map_or_else(|_| Value::from(text), Value::from),
            _ => Value::from(text),
        };
        out.insert(name.clone(), value);
    }
    if !row.block.is_empty() {
        out.insert("block".to_string(), Value::from(row.block.clone()));
    }
    Value::Object(out)
}

fn objects(columns: &[String], rows: &[OutRow], max_chars: Option<usize>) -> Output {
    let mut out: Vec<Value> = Vec::new();
    // The brackets of the array.
    let mut used = 2;
    for row in rows {
        let value = object(columns, row);
        if let Some(max) = max_chars {
            // And the comma before it.
            used += value.to_string().chars().count() + usize::from(!out.is_empty());
            if used > max && !out.is_empty() {
                break;
            }
        }
        out.push(value);
    }
    let shown = out.len();
    Output {
        text: String::new(),
        rows: out,
        shown,
        folded: 0,
        left: rows.len() - shown,
        next_row: rows.get(shown).map(|r| r.row),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn row(n: usize, cells: &[&str]) -> OutRow {
        OutRow { row: n, cells: cols(cells), block: Vec::new() }
    }

    fn text(columns: &[&str], rows: &[OutRow], fold: Fold, max_chars: Option<usize>) -> Output {
        render(&cols(columns), rows, &Options { format: Format::Text, fold, max_chars })
    }

    #[test]
    fn chosen_columns_in_their_order() {
        let got = check_columns(&cols(&["time", "user", "row", "time"]), &cols(&["user"]));
        assert_eq!(got, Ok(cols(&["time", "user", "row"])));
        let rows = [row(0, &["a", "x", "0"]), row(1, &["b", "y", "1"])];
        let out = text(&["time", "message", "row"], &rows, Fold::Off, None);
        assert_eq!(out.text, "time\tmessage\trow\na\tx\t0\nb\ty\t1");
        assert_eq!((out.shown, out.folded, out.left, out.next_row), (2, 0, 0, None));
    }

    #[test]
    fn an_unknown_column_lists_the_names() {
        let err = check_columns(&cols(&["nope"]), &cols(&["user"])).unwrap_err();
        assert!(err.contains("`nope`"));
        assert!(err.contains("row, time, level, module, message, source, line, raw, user"));
    }

    #[test]
    fn log_text_cannot_fake_a_cell_or_a_row() {
        let rows = [row(0, &["a\tb\nc\r\\d\u{1b}\u{2028}"])];
        let out = text(&["message"], &rows, Fold::Same, None);
        assert_eq!(out.text, "message\na\\tb\\nc\\r\\\\d\\u{1b}\\u{2028}");
        // A MESSAGE that looks like a note or a block line is told apart.
        let rows = [row(0, &["\\> x"])];
        assert_eq!(text(&["message"], &rows, Fold::Same, None).text, "message\n\\\\> x");
    }

    #[test]
    fn an_empty_cell_is_empty() {
        let rows = [row(0, &["0", "", "a"]), row(1, &["1", "net", "b"])];
        let out = text(&["row", "module", "message"], &rows, Fold::Same, None);
        assert_eq!(out.text, "row\tmodule\tmessage\n0\t\ta\n1\tnet\tb");
    }

    #[test]
    fn a_constant_column_is_said_once() {
        let rows = [row(0, &["app.log", "a"]), row(1, &["app.log", "b"])];
        let out = text(&["source", "message"], &rows, Fold::Same, None);
        assert_eq!(out.text, "source: app.log\nmessage\na\nb");
        // Not for one row.
        let out = text(&["source", "message"], &rows[..1], Fold::Same, None);
        assert_eq!(out.text, "source\tmessage\napp.log\ta");
        // Never for `row`.
        let rows = [row(0, &["7", "a"]), row(1, &["7", "b"])];
        let out = text(&["row", "message"], &rows, Fold::Same, None);
        assert_eq!(out.text, "row\tmessage\n7\ta\n7\tb");
    }

    #[test]
    fn max_chars_counts_characters_and_stops_between_rows() {
        let rows: Vec<OutRow> = ["é", "ö", "ü"]
            .iter()
            .enumerate()
            .map(|(n, c)| row(n, &[&n.to_string(), &c.repeat(40)]))
            .collect();
        let columns = ["row", "message"];
        let all = text(&columns, &rows, Fold::Same, Some(140));
        assert_eq!((all.shown, all.left, all.text.chars().count()), (3, 0, 140));
        assert!(all.text.len() > 140);
        let cut = text(&columns, &rows, Fold::Same, Some(139));
        assert_eq!((cut.shown, cut.left, cut.next_row), (2, 1, Some(2)));
        assert!(cut.text.chars().count() <= 139);
        assert!(cut.text.ends_with("\\# 1 row left, read on from row 2"));
        assert!(!cut.text.contains('ü'));
        // One row over the limit is given whole.
        let one = text(&columns, &rows, Fold::Same, Some(1));
        assert_eq!((one.shown, one.left, one.next_row), (1, 2, Some(1)));
        assert!(one.text.contains(&"é".repeat(40)));
    }

    #[test]
    fn a_run_of_equal_rows_is_one() {
        let rows = [
            row(0, &["0", "t0", "boom"]),
            row(1, &["1", "t1", "boom"]),
            row(2, &["2", "t2", "boom"]),
        ];
        let out = text(&["row", "time", "message"], &rows, Fold::Same, None);
        assert_eq!(
            out.text,
            "message: boom\nrow\ttime\n0\tt0\t×3\tt2\n\\# ×n: a run of n rows as one, then the time of the last"
        );
        assert_eq!((out.shown, out.folded, out.left), (3, 2, 0));
    }

    #[test]
    fn a_run_is_broken_by_another_row() {
        let rows = [row(0, &["boom"]), row(1, &["boom"]), row(2, &["other"]), row(3, &["boom"])];
        let out = text(&["message"], &rows, Fold::Same, None);
        assert_eq!(out.text, "message\nboom\t×2\nother\nboom\n\\# ×n: a run of n rows as one");
        assert_eq!((out.shown, out.folded), (4, 1));
    }

    #[test]
    fn similar_folds_different_numbers() {
        let rows = [row(0, &["took 12ms"]), row(1, &["took 99ms"]), row(2, &["done"])];
        assert_eq!(text(&["message"], &rows, Fold::Same, None).folded, 0);
        let out = text(&["message"], &rows, Fold::Similar, None);
        assert_eq!((out.shown, out.folded), (3, 1));
        assert!(out.text.starts_with("message\ntook 12ms\t×2\ndone\n"));
        assert!(!out.text.contains("99ms"));
        assert!(out.text.contains("the first row's"));
    }

    #[test]
    fn blocks_that_differ_are_kept_apart() {
        let with = |n: usize, frame: &str| OutRow { block: cols(&[frame]), ..row(n, &["failed"]) };
        let rows = [with(0, "\tat a()"), with(1, "\tat b()")];
        for fold in [Fold::Same, Fold::Similar] {
            let out = text(&["message"], &rows, fold, None);
            assert_eq!(out.folded, 0);
            assert_eq!(out.text, "message\nfailed\n\\> \\tat a()\nfailed\n\\> \\tat b()");
        }
        let rows = [with(0, "at a()"), with(1, "at a()")];
        let out = text(&["message"], &rows, Fold::Same, None);
        assert_eq!(out.folded, 1);
        assert_eq!(out.text.matches("at a()").count(), 1);
    }

    #[test]
    fn off_folds_nothing() {
        let rows = [row(0, &["boom"]), row(1, &["boom"])];
        let out = text(&["message"], &rows, Fold::Off, None);
        assert_eq!(out.text, "message\nboom\nboom");
        assert_eq!(out.folded, 0);
    }

    #[test]
    fn raw_holds_the_time_so_it_is_strict() {
        let rows = [row(0, &["10:00 boom 1"]), row(1, &["10:01 boom 1"])];
        for fold in [Fold::Same, Fold::Similar] {
            assert_eq!(text(&["raw"], &rows, fold, None).folded, 0);
        }
    }

    #[test]
    fn reading_on_starts_after_a_folded_run() {
        let (x, y) = ("x".repeat(80), "y".repeat(80));
        let rows = [
            row(10, &["10", &x]),
            row(11, &["11", &x]),
            row(14, &["14", &x]),
            row(20, &["20", &y]),
        ];
        let out = text(&["row", "message"], &rows, Fold::Same, Some(100));
        assert_eq!((out.shown, out.folded, out.left, out.next_row), (3, 2, 1, Some(20)));
        assert!(out.text.contains("read on from row 20"));
    }

    #[test]
    fn json_holds_only_the_chosen_columns() {
        let mut first = row(3, &["3", "boom"]);
        first.block = cols(&["at a()"]);
        let rows = [first, row(4, &["4", "boom"])];
        let columns = cols(&["row", "message"]);
        let mut o = Options { format: Format::Json, fold: Fold::Same, max_chars: None };
        let out = render(&columns, &rows, &o);
        assert_eq!(out.text, "");
        assert_eq!(
            out.rows,
            [
                serde_json::json!({"row": 3, "message": "boom", "block": ["at a()"]}),
                serde_json::json!({"row": 4, "message": "boom"}),
            ]
        );
        assert_eq!((out.shown, out.folded), (2, 0));
        o.max_chars = Some(1);
        let out = render(&columns, &rows, &o);
        assert_eq!((out.shown, out.left, out.next_row), (1, 1, Some(4)));
    }

    #[test]
    fn a_record_gives_its_line_as_a_number_and_says_which_it_is() {
        let columns = cols(&["row", "line"]);
        let o = Options { format: Format::Json, fold: Fold::Off, max_chars: None };
        let out = render(&columns, &[row(1, &["1", "12, record 3 of 8"]), row(2, &["2", "13"])], &o);
        assert_eq!(out.rows, [serde_json::json!({"row": 1, "line": 12, "record": {"n": 3, "of": 8}}), serde_json::json!({"row": 2, "line": 13})]);
    }

    #[test]
    fn text_is_smaller_than_the_raw_lines() {
        let sample = [
            ("10:00:01.120", "request started"),
            ("10:00:01.348", "cache miss for the profile"),
            ("10:00:02.005", "request finished"),
        ];
        let raw: usize = sample
            .iter()
            .map(|(t, m)| format!("2026-12-22 {t} INFO  [net.http.client] {m}\n").chars().count())
            .sum();
        let rows: Vec<OutRow> = sample
            .iter()
            .enumerate()
            .map(|(n, (t, m))| row(n, &[&n.to_string(), t, m]))
            .collect();
        let out = text(&["row", "time", "message"], &rows, Fold::Same, None);
        assert!(out.text.chars().count() < raw);
    }
}
