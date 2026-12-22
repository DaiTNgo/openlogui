# Interfaces fixed for the parallel work on 01, 02, 03, 07 (2026-12-22)

Five agents write at the same time, each on its own branch and files. Nobody compiles; the integrator does, after merging. So names and signatures here are exact. If one cannot hold, keep the closest you can and say so in your report.

## A: ticket 01 (`log_core::space`, `log_core::formats`, `log_core::search_scan`)

- `log_core::space`: all of `spaces/timeline/`, same names (`Space`, `SpaceFile`, `Reading`, `time_band`, `file_names`, …).
- `log_core::space::reading`: the pure part of `files/reading.rs` (`ParsedRow`, `Cell`, `Stats`, `Bucket`, `LogFile`, `GoTo`, `clock_ms`, `clock`, `fmt_clock`, `parse_go_to`, `level_marker`, `ERROR_MARK`, …).
- `log_core::formats`: `built_ins`, `resolve`, `store`, every item other code uses `pub` at `log_core::formats::` (`library`, `format_for`, `options_of`, `fields_of`, `parsed_as`, …).
- `log_core::search_scan::scan(space, compiled, cancel)`.
- New, in `log_core/src/space/out.rs`:

```rust
impl Space {
    /// The cells of `rows` for `columns` (names as `row_text::check_columns` gives them), and with
    /// `with_block` the Continuation Lines of a Parent Line (stored text), each row once.
    pub fn out_rows(&self, rows: &[usize], columns: &[String], with_block: bool) -> Vec<crate::row_text::OutRow>;
}
```

Column names: `row` (0-based), `time`, `level`, `module` (the row's tag), `message`, `source`, `line` (1-based), `raw`, else a Detected Field.

## B: ticket 02 (`log_core::row_text`, one new file)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Format { Text, Json }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Fold { Same, Similar, Off }
#[derive(Clone, Copy, Debug)] pub struct Options { pub format: Format, pub fold: Fold, pub max_chars: Option<usize> }
#[derive(Clone, Debug, Default, PartialEq)] pub struct OutRow { pub row: usize, pub cells: Vec<String>, pub block: Vec<String> }
#[derive(Clone, Debug, Default)] pub struct Output {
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
pub fn check_columns(asked: &[String], fields: &[String]) -> Result<Vec<String>, String>;
pub fn render(columns: &[String], rows: &[OutRow], o: &Options) -> Output;
```

## C: `count` (`log_core::row_count`, one new file; ticket 03 section "count")

```rust
#[derive(Clone, Debug, PartialEq)] pub enum By { Column(String), Every(i64) } // µs
/// "module", a field, or "10s" / "1m" / "1h" / "1d". Err lists what there is.
pub fn parse_by(text: &str, fields: &[String]) -> Result<By, String>;
pub struct Counter { /* private */ }
impl Counter {
    /// At most two; two `Every` are refused.
    pub fn new(by: Vec<By>) -> Result<Counter, String>;
    /// The columns to give to `add`, in order (the `Column`s of `by`).
    pub fn columns(&self) -> Vec<String>;
    /// One row: its values for `columns()` (None: it has none), its time in µs and as text.
    pub fn add(&mut self, values: &[Option<&str>], ts_us: Option<i64>, time: &str);
    pub fn finish(self, limit: usize) -> Table;
}
pub struct Table { pub total: usize, pub text: String }
```

## D: ticket 03 (`crates/log_mcp`, new crate; root `Cargo.toml`, CI, glossary)

Uses A, B and C as written here. Owns `Cargo.toml` (root, `members`), `.github/workflows/ci.yml`, `CONTEXT.md`, the pointer in ADR-0023. Does not touch `crates/log_core` or `crates/log_nsh`.

## E: ticket 07 (`crates/log_nsh/src/mcp/rows.rs`, its test, `openspec/specs/mcp-server`)

Uses `log_core::row_text` and `Space::out_rows`. Touches nothing else in `log_nsh`.

## Shared file

`crates/log_core/src/lib.rs`: A adds `formats`, `search_scan`, `space`; B adds `row_text`; C adds `row_count`. One line each, in alphabetical place; nothing else there.
