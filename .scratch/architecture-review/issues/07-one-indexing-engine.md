# 07: One indexing engine and one line reader

**Type:** research (answer is a design note and follow-up tickets)

**Status:** needs-triage

**Blocked by:** None. Related: `.scratch/maintainability/issues/06` (pure/IO crate split).

## Question

A file is indexed four ways today:
- (a) parallel `indexing::run` via `index_now`;
- (b) single-threaded 4 MiB batches: `IndexedFile::extend` → `read_more` (`index/file.rs:566-680`), used by `alone_stepwise` (`log_nsh/src/space.rs:907-924`);
- (c) `index::index_source` + `raw_meta` (`index/mod.rs:154-164`), which skips `extra_spans`, Scope, arrival times and the fast reader; its only caller `log_nsh/src/file.rs:373 LogFile::open` looks unused;
- (d) `parser::text::parse_entries` / `parse_text_bytes` (`parser/text.rs:184-260`), which builds a `Vec<LogEntry>` of the whole file; tests and benches only, but `pub`.

And there are ~8 near-copies of "spans → read_range → split lines" (`index/mod.rs:209, 296`, `file.rs:391, 417, 448, 491, 630`) that differ in UTF-8 handling, length checks and the u32 line-length cap.

Search orchestration lives in the UI crate (`log_nsh/src/space.rs:1193 scan_rows`, `:1313 scan_listed`) while the core's `index/scan.rs` (`Scan`: around-first order, cancel, publish every 50 ms) has no production caller. Telemetry reader workers are in `log_nsh/src/otel.rs:271-764`.

## To find out

1. Can (a) serve every case, including a growing file (live) and a file shown alone, with progressive publishing (see 02)? What does (b) do that (a) cannot?
2. The interface of one `LineReader` (line number, bytes, continuation flag) that every reader above can sit on.
3. Which jobs move to core: Search scan, Telemetry read. What the UI keeps (signals, progress display).
4. What to delete: (c), `index/scan.rs` or `scan_rows` (keep one), `ParsedFile::from_source`, `entries()`/`lines()` (`space_view.rs:152-190`), shallow modules (`search.rs` 1 byte, `index/tail.rs`, `count.rs`, `warm.rs`, `theme.rs`).

## Answer to give

Under `## Answer`: the chosen engine and reader, what moves where, the delete list, and one follow-up ticket per step.
