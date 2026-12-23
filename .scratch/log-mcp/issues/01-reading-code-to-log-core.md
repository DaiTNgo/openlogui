# 01: Move the file reading code to log_core

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** None (start after the open `log_nsh` changes are committed).

`log_mcp` needs a Log Space read from files, its cells, the Log Format library and the Search scan. They work without a window but sit in `log_nsh`. Move them to `log_core`; the app behaves as before.

## What moves, and its ties

Paths under `crates/log_nsh/src/`:

- [ ] `formats/built_ins.rs`, `formats/resolve.rs`, `formats/store.rs`: import only `log_core` and each other. The editor, plugins and undo stay.
- [ ] `files/reading.rs`: `ParsedRow`, `Cell`, `Stats`, `Bucket`, `LogFile`, the clock functions. Ties to cut:
  - `Palette`, `level_color`, `spans_of`, `token_color` (lines 13-15). `level_rgb`, `message_syntax`, `line_syntax`, `colored` and `mark_color` become free functions in `log_nsh` that take the row. The kept token kinds (`Syntax`) hold no color and may move with the row.
  - `diagnostics::probe::row_syntax` (line 79).
- [ ] `spaces/timeline/` whole. Ties: `diagnostics::probe::parsed` and `raw` in `rows.rs` (lines 108, 161), in test builds only.
- [ ] `search/scan.rs`: `scan` only; its test module uses the Palette and stays or is split.

The probe counts are used by `log_nsh` tests. Keep them working: a counter in `log_core` behind its `testing` feature that `diagnostics::probe` reads.

`log_core::timeline` already exists and is something else: pick a module name that does not clash (suggested `log_core::space`) and give it a charter (ADR-0048 R14).

## Done when

- [ ] `log_nsh` keeps the old paths through `pub use` (about 65 files name `timeline::` or `files::reading`).
- [ ] The unit tests moved along and pass in `log_core`.
- [ ] `scripts/check_core_deps.sh` and `scripts/check_layout.sh` pass.
- [ ] Related `log_nsh` tests pass: `mcp_otel` (rows), and those of Search, Row Order and Log Formats.
- [ ] One commit per moved area, none changing behavior.

Not here: `live/held` (06).
