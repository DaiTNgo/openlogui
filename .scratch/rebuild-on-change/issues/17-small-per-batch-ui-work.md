# 17: Smaller work on the UI thread per batch

Status: done; related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`

Found by reading the code (2026-12-23). None is likely to be the lag alone; each runs about 6 times a second on a busy Log Space.

| Where | What | Fix |
|---|---|---|
| `live/ui.rs` `top_break` | Reads all of `Info`, which changes with every batch (`held`, `errors`), so the strip and its Load more button are made again under the pointer | A memo of what the strips say |
| `view/filter_run.rs`, Filter columns | Every column's values are copied and sorted per batch (up to 1,000 each), then compared again by every open value card; it runs with the right dock closed | Only while a panel that reads them shows, and at most once a second |
| `spaces/show.rs` `put_loaded` | Copies the whole list of Log Spaces, to change one entry | `update_entries` on that entry |
| `shell/start_spaces.rs` → `save_now` | `w.file` / `w.spaces` wake it per batch, so every 500 ms all Log Spaces are made into JSON on the UI thread, usually only to find nothing to write | Wake it from what is saved, not from a new build |
| `inspector/band.rs` `process_band`, `time_band` | Read `file` / `Info`, so the current line is parsed and the bands made again per batch | Key on `w.build` and a memo of the process name / last Break |

**Done when:** each row taken has a count of runs in a test: none in a batch that changes nothing it shows.

## Comments

**2026-12-23, code done, not tested** (no cargo command was run).

- `live/ui.rs` `top_break`: draws from a memo (`tops_of`) of what the strips say.
- `spaces/show.rs` `put_loaded`: changes the one entry with `update_entries`.
- `shell/start_spaces.rs`: the saving wakes on a change to what is saved of the Log Spaces (`SpaceEntry::same_saved`: every field but the lines, the Scope included) and on the shown view (`shown_key`), not on `w.spaces` / `w.file`. `filter.shown` (the Filter panel's columns, saved) is now tracked too: before, only a later batch or quit wrote it. Quit still calls `save_now`.
  - Changed behaviour to know: a write of `spaces.json` that fails (full disk) was tried again with the next batch; now at the next change or at quit.
- `inspector/band.rs`: both bands keyed on `w.build`, the selected line and a memo of the last Break / the process name.
- Test: `tests/perf/live_batch_ui_work.rs`, counts in `diagnostics::probe`.

**Left:** the `view/filter_run.rs` Filter columns row (another session edits that file).

**To check:** `cargo nextest run --test perf live_batch_ui_work`, and `log_space_persistence`, `inspector`, `time_deltas`, the `live` tests. The test does not cover a Logcat process band that shows, nor an Extended Break (its count of lines held changes with every batch, so it is made again each time, as before).

**2026-12-23, the Filter columns row (`claude/rebuild-13-trim-33365d`), not compiled or tested.**

- `view/filter_run.rs` `start_columns`: a new Log Space, rows made again (no `rows_shared_with`) and a change of the Filter work the columns out at once. Lines that only come in do so while the View is on screen with the right dock showing (all four panels read them), at most once a second (a timer brings the last ones in), and at once when the dock comes to show.
- Readers that read once now ask for them as of now (`columns_now`): the agent Commands (`view/cmds.rs`), Show column (`view/actions.rs`), Copy / apply View (`view/share.rs`). The Highlights panel and Saved Scopes are used from the dock, so they read a fresh signal. The status chip's tooltip, the Bookmark note and the cell menu read column names and value display, which the last change of the Filter brought up to date.
- Small difference to know: a Command naming a column right after a Log Space opens is now checked against the real columns (before, any name was taken until the first run finished).
- Test: the end of `tests/perf/live_batch_ui_work.rs` (`column_builds` in `diagnostics::probe`).

**To check:** `cargo nextest run --test perf live_batch_ui_work`, `terminal_commands view_commands`, `views`, `mcp_otel`. **To measure:** the UI thread per batch with the dock closed and open.

**2026-12-23, found when tested:** a change of the Filter made the columns again and gave the panel its first rows back right after the user closed the last one. Now only new rows of the Log Space do that.
