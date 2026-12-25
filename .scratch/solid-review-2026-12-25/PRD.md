# PRD: Architecture and SOLID, second look (2026-12-25)

Status: needs-triage

Research only: no code was changed, nothing was compiled or run except `scripts/check_layout.sh` (ok) and small source-reading scripts. Builds on `.scratch/maintainability/`, `.scratch/architecture-review/` and `.scratch/log-nsh-layout/`; what they already ticket is linked, not repeated.

## Read again on main `6e2cac12` (2026-12-25, evening)

More than 114 commits after the first pass (OTLP records as rows, title bar, Commands, Bottom View, MCP counts). Measured and read again; still no code changed and no test run.

**Better**
- `shell/bottom_view.rs` is split (264 lines, with `bottom_tabs.rs`); the actions on Bookmarks lists moved out of the screen into `marks/actions.rs`.
- Counting rows is one fn in `log_core` (`Space::count_rows`) used by both MCP servers; the app's field list is `Space::field_names`.
- Config files can be written off the UI thread (`config_file::write_later`).
- The new record rows have one module with their own table (`index/records.rs`).

**The same**: tickets 01-06 all stand. The cycle in `log_core` is the same size, 31 modules.

**Worse or new**
- `commands.toml` can be wiped when it cannot be read: ticket 08. Missed in the first pass.
- One use against the feature order, `view` to `inspector`, which no guard reports: ticket 09.
- Comparisons of `d.kind`: 77 in 41 files (76 in 39).

## Verdict

The large shape is right and should stay: vertical slices over five layers (ADR 0048), no cycle between features of `log_nsh`, `log_core` with no UI crate, one `LineSource` protocol. What is left is inside three places: `log_core` has no order of its own, `Remote` is one wide interface, and the Commands of six features live in `view/`.

| Principle | State | Evidence |
|---|---|---|
| S | mostly good | `view/cmds.rs` (1,229 lines) holds the Commands of Search, Filter, Scope, Bookmarks, Markers, Highlight Rules and Focus Tabs; `focus/tabs.rs` (2,084) does five jobs |
| O | weak at Devices | 77 comparisons of `d.kind` in 41 UI files (tests left out); a new Connection Type means visiting them |
| L | broken once, for real | `Router` does not forward `Remote::home_dir`: Home on an SSH Device opens the wrong folder (ticket 01) |
| I | weak at `Remote` | 45 methods, 9 required, 36 with a default that says "cannot"; `AdbRemote` has 25 of them, `SshRemote` 29 |
| D | good between crates, weak inside `log_core` | 31 of 62 modules are one dependency cycle; 10 pure modules import I/O modules |

## Tickets

| # | Ticket | Severity | Type |
|---|---|---|---|
| 01 | `Router` does not forward `home_dir` | high (bug) | done, not merged |
| 02 | `log_core`: an order of modules, and a guard that only lets the cycle shrink | high | task |
| 03 | `Remote` in capability traits | med | task |
| 04 | Each feature's Commands back in its `cmds.rs`; a View's signals written by their owner | med | task |
| 05 | Ask a Device what it can do, not what type it is | med | task |
| 06 | Split `focus/tabs.rs` | low | task |
| 07 | `log_mcp` takes the shared field list | low | task (half done) |
| 08 | A Set file that cannot be read is overwritten or deleted | high (data loss) | done, not merged |
| 09 | The guard checks the feature order, not only cycles | low | task |

Order: 01 and 08 first, each alone. 02 step 1 (the guard) next: it stops new edges while the rest waits. 03 before 05, and both before Docker (ADR-0038) or Serial is built. 04 and 06 after `claude/coding-guides` and `claude/flood-interactions` are merged: both branches change `view/`, and the second also changes `focus/tabs.rs` and `view/cmds.rs`.

## Earlier findings read again on today's code

Paths in the 2026-12-21 tickets are from before the layout moves.

| Ticket (`architecture-review/`) | Now |
|---|---|
| 01 Pause unbounded | still true: `log_core/src/live_space/space.rs:819` only sets `paused`; `:726` pushes into `pending` with no limit |
| 02 opening cannot be cancelled | still true: `log_core/src/index/indexing.rs:181` passes a new `AtomicBool` nobody holds |
| 04 damaged config is overwritten | still true: `fail::read_json` gives the default (`log_core/src/fail.rs`), used for Devices, Log Formats, Highlight Templates, Saved Scopes. Only `spaces.json` is set aside as `.bad` |
| 05 two instances | no lock on the config files found |
| 08 `row_of` linear | partly fixed: `rows_of` does many in one pass, but placing kept Bookmarks (`log_nsh/src/marks/kept.rs`, `place_in`) looks each line up alone, a scan of the rows per line in a merged Log Space |
| 15 Device layer | question 1 is answered by tickets 03 and 05 here; its questions 2–4 stay open |
| 20 plugin host | the memory limit is still per memory (`plugin/host.rs`, `memory_growing`); the rest not read again |
| 03, 06, 07, 09–14, 16–19 | not read again |

These still matter more to a user than most tickets here: 04 (loses saved Devices) and 01 (memory) of `architecture-review/` come right after tickets 01 and 08 of this review.

## Looked at and left alone

- **`Ws` as one handle.** It names 17 features and about 2,000 fn signatures take it. Its fields are now each feature's own state with read-only accessors; splitting it further, or passing narrow traits, would add ceremony with no bug it prevents. ADR 0048 lists it as the composition point.
- **`SourceSpec` matched in ~20 files.** It is a closed enum, so the compiler finds every `match`; a trait would hide that. Different from ticket 05, where `==` on `kind` gives no compile error.
- **A crate split of `log_core`** (`maintainability/06`): not before ticket 02 is done; the cycle makes it impossible today.
- **The two MCP servers.** They share `log_core::row_text`, `row_count`, `search_scan` and `pattern`; what differs (a window's View vs a file) is a real difference. Only ticket 07 is a copy.
- **39 `std::fs` files in the allowlist**: tracked by `log-nsh-layout/22`.
