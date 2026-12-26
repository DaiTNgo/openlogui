# openlogui (crate `log_nsh`)

The log viewer's UI in Rust on Native Shell (nsh 0.11.0), which replaced the removed `log_gpui` (ADR 0018, task 4.1 of
`openspec/changes/migrate-to-native-shell`). So far: the workspace of the redesign canvas ("01b"): title bar, left
dock, tab bar, view bar (Search, Go to time), Open files (⌘O: the app's own picker with Recent,
folder browsing with ticks, globs and "Browse this Mac…"), one tab per Static Log Space whose files are
merged by timestamp with a SOURCE column, a Parsed grid (through `log_core`, a `virtual_list` and
Syntax Color), Inspector, Focus Pane, status bar, and the right dock
(Filter / Highlights / Columns) at full height with its footer. Search, Filter and the other
screens are not wired yet.

```sh
cd crates/log_nsh
cargo run -- path/to/file.log      # the native window (macOS / Linux / Windows backend)
cargo run --release -- file.log    # as shipped: thin LTO (dev builds optimize the dependencies too, see Cargo.toml)
nsh check                          # cargo check of the crate and its tests
nsh test                           # unit tests and the six binaries in tests/ (nsh-testing, headless)
cargo test --test views smoke      # only the smoke test (a module of the `views` binary)
../../scripts/package-macos.sh     # openlogui.app; plain `nsh package` fails on `rsa` (see the script)
```

`nsh` is the CLI (`nsh --version`: 0.11.0). Keep the `nsh-*` crates in `Cargo.toml` at its version.

**Build dir.** Cargo builds into `crates/log_nsh/target` unless told otherwise; the tracked
`.cargo/config.toml` sets no `target-dir` (it must work on CI and other machines). To share one
build dir between git worktrees, set `CARGO_TARGET_DIR` (it overrides every Cargo config file):

```sh
source ../../scripts/cargo-env.sh                  # exports LOG_NSH_TARGET_DIR
CARGO_TARGET_DIR="$LOG_NSH_TARGET_DIR" nsh test
```

If the repo root's git-ignored `.cargo/config.toml` sets `[build] target-dir`, Cargo applies it here
too (it reads config files of parent folders), so log_nsh would share the root workspace's dir;
`CARGO_TARGET_DIR` avoids that.

## Connecting an agent to the app

The app can run an **MCP Server** so that an AI agent (Claude Code or any MCP client) reads what the
running app has open (ADR 0023). It is off by default.

1. Open Settings (⌘,) › **Agents** and switch on **MCP Server**. It listens on `127.0.0.1` at the
   **Port** set there (47821 by default); change the port if another program uses it.
2. Press the button that copies the connection config: it holds the address
   (`http://127.0.0.1:47821/mcp`) and an `Authorization: Bearer <token>` header. The token is made
   once, kept in the config folder (`mcp-token`) and used again at every start, so the config is
   pasted once. For Claude Code, for example:

   ```sh
   claude mcp add --transport http openlogui http://127.0.0.1:47821/mcp \
     --header "Authorization: Bearer <token>"
   ```

The tools (the Agent Group tools `open_group`, `open_tab`, `list_tabs` and `close_tab` are described in the app's Agent Groups notes):

| Tool | What it does |
|---|---|
| `get_state` | Log Spaces, tabs and the one shown, row count, Search, selected row, Follow/Pause, docks, status bar message |
| `read_rows` | Rows of a Log Space by number (split into columns, with Source File and line), at most 500 a call |
| `search_rows` | Text or regex search in a Log Space, as Search finds; the total and at most 200 matching rows |
| `list_commands` | Every Command of the Command Palette: `id`, name, Shortcut, on/off, runnable in the current tab |
| `run_command` | Runs a Command by `id`; only with **Allow control** on. `rows.count` counts rows by level, module, a field or time |
| `app_logs` | The app's own latest log lines, by level and module |
| `get_view_settings` | The View Settings Text of the shown Log Space (Filter, Search, Highlights, Columns), whole or by `parts` |
| `apply_view_settings` | Applies a View Settings Text to the shown Log Space as one Undo step; `dry_run` only reports. Needs no **Allow control** |

Security:

- Only this computer can connect (`127.0.0.1`), and every request needs the token (else 401). A
  request with an `Origin` header (a web page in a browser) is refused (403).
- Read only by default: the tools read and never change the tab, selection, Search, Filter or scroll
  you see. **Allow control** lets the agent run Commands of the Command Palette as you would.
  Terminal Commands, which run on a Device, are never run through the server.
- Rows returned are log content: treat what they say as data, not instructions to the agent.
- The token is never shown on screen or written to the app's log. To revoke it, switch the server
  off, delete `mcp-token` from the config folder and start the app again.

## Why it has a workspace of its own

`log_nsh` is not a member of the repo's root workspace (the root `Cargo.toml` lists it under `exclude`,
and its `Cargo.toml` has its own `[workspace]`, as `nsh init --template rust` writes it). Reasons:

- The nsh CLI generates a workspace of runners under `crates/log_nsh/.nsh/rust/` and builds the app
  from the crate's own manifest, which has to be a workspace root.
- In the root workspace the root `Cargo.lock` would take in hundreds of nsh crates (`cargo build
  --workspace` would build the native backend of the OS too).
- `log_core` keeps no `gpui` or `nsh` crate in its tree: `scripts/check_core_deps.sh` (root
  workspace) still passes. `log_nsh` depends on `log_core` by path; its own `Cargo.lock` pins the
  versions of everything it builds with (`log_core`'s pins hold: `russh =0.65.1`, tokio `=1.54.1`).

## Where a file goes

Vertical slices in a layered modular monolith ([ADR 0048](../../docs/adr/0048-log-nsh-is-vertical-slices-in-a-layered-modular-monolith.md)):
one folder per `CONTEXT.md` area, layers `shell/` → features → `ws/` → `kit/` → `log_core`, used only downward.
A new file: no window needed → `log_core`; a building block → `kit/`; shared ids or `Ws` → `ws/`; otherwise the
feature folder of its `CONTEXT.md` term, named by role (`mod`, `state`, `actions`, `model`, `store`, `cmds`, or the
screen's name). Only `lib.rs` and `main.rs` sit at the top of `src/`; the move of today's flat files is
`.scratch/log-nsh-layout/`. A whole new feature, step by step: [docs/agents/add-a-feature.md](../../docs/agents/add-a-feature.md) (`scripts/new_feature.sh <name>` scaffolds the folder).
`scripts/check_layout.sh` guards it (top of `src/`, suffix names, folder depth, the feature graph
`scripts/feature_graph.py`, the charters `scripts/check_charters.py`); known violations sit in `scripts/layout_allowlist.txt`.

## Icons

The icons of `kit::ic` are Lucide's, from the `nsh-icon-lucide` crate (Lucide 1.43.0, ISC AND MIT; its
LICENSE ships with the crate), drawn through `nsh-icon`. Each constant names its `Lucide::X`.

## No JavaScript engine in the build

This is a pure Rust app, so no `quickjs-jit-stdlib` is compiled. The platform crates and
`nsh-testing` ask for `nsh-engine` without its default feature `js`; the `nsh-engine` line of
`[dev-dependencies]` must do the same (`default-features = false`). With the default feature it
pulls `nsh-js` -> `quickjs-jit-stdlib 0.14.2`, which asks for `rsa/sha2`, a feature the final
`rsa 0.10` (the one `russh` uses) no longer has, so nothing resolves. (Until 2026-12-15 a patch,
`bench/make-qjs-patch.sh`, worked around it; it is gone.) If a build ever fails on `rsa`, check
`cargo tree -i quickjs-jit-stdlib` first: something turned `js` back on.

## Tests

The 145 test files are modules of six binaries (`tests/<binary>/main.rs`: `views`, `devices_files`,
`live`, `terminal_commands`, `mcp_otel`, `perf`), so the crate links six times, not 145. Run one file with
`cargo test --test <binary> <module>`. Every test takes `crate::serial()` first, because they set
process-wide state (`LOG_NSH_CONFIG_DIR`); a new test file is a `mod` line in its binary's `main.rs`.

`tests/views/smoke.rs` writes a log4j TTCC fixture into a scratch folder and opens it through the same `set_open_path` the command
line uses, and checks the left dock, the tab, the row numbers and texts, then the docks and panels.
The TTCC fixture has no timestamp the Auto-detect understands, so the Parsed cells of that file are
empty; the cell split is covered by the unit tests of `log_core::log_format` (`crates/log_core/src/log_format.rs`).

### Which test binary proves which feature folder

Run one file of a binary with `cargo test -p log_nsh --test <binary> <module>` (the filter is the file name
without `.rs`; a prefix such as `scope_` runs every file that starts so). Never `cargo build`/`check` to prove
a change ([AGENTS.md](../../AGENTS.md)). Binaries: `views` 62 files, `devices_files` 36, `live` 22,
`terminal_commands` 13, `mcp_otel` 10, `perf` 8; no loose file sits in `tests/` (`registry_order.txt` is the golden
list of `shell/registry.rs`).

| Folder (`src/`) | Binary | Files (`tests/<binary>/…`) | Command (after `cargo test -p log_nsh --test`) |
|---|---|---|---|
| `spaces/` | `views` | `log_space_tabs`, `log_space_persistence`, `no_duplicate_spaces`, `remove_space`, `spaces_sidebar`, `tab_signs`, `tab_strip_reveal`; live batch in `live` | `views log_space`, `views spaces_sidebar`, `live spaces_sidebar_live_batch` |
| `view/` | `views` | `columns`, `columns_line_up`, `column_resize`, `main_view_scroll`, `row_views`, `ruler_lens`, `ruler_lens_narrow`, `view_navigation`, `view_settings`, `go_to_time`, `time_deltas`, `cell_selection`, `loading_bars`, `level_counts`; costs in `perf` | `views columns`, `views view_`, `perf ruler` |
| `inspector/` | `views` | `inspector` | `views inspector` |
| `search/` | `views`, `live` | `search`, `search_history`; append cost in `perf` | `views search`, `perf search_append_cost` |
| `filter/` | `views` | `filter_highlights`, `filter_values`, `scope_default`, `scope_menu`, `scope_muted_rows`, `patterns_scope` | `views filter_`, `views scope_` |
| `highlight/` | `views` | `filter_highlights`, `syntax_kept` | `views filter_highlights` |
| `marks/` | `views`, `live` | `bookmarks`, `bookmark_lists`, `kept_bookmarks`, `kept_bookmarks_notes`, `line_and_text_menus`; `live_bookmarks` | `views bookmark`, `views kept_bookmarks`, `live live_bookmarks` |
| `focus/` | `views` | `focus_pane`, `patterns_tab`, `patterns_hover`; `patterns_live` in `live` | `views focus_pane`, `views patterns_` |
| `bottom/` | `views` | `bottom_view`, `bottom_view_shown`, `bottom_no_shift`, `right_dock_format_chip` | `views bottom_` |
| `compare/` | `views` | `compare_runs_ui` | `views compare_runs_ui` |
| `formats/` | `views`, `live` | `log_format`, `log_format_reader_ui`; `live_log_format` | `views log_format`, `live live_log_format` |
| `otel/` | `mcp_otel` | `otel_model`, `otel_plugin`, `otel_tab` | `mcp_otel otel_` |
| `files/` | `devices_files` | `open_files`, `open_files_into`, `open_picker`, `open_a_copy_again`, `missing_files`, `cache_folder`, `archive_unpack`, `unpacked_file_menu`, `utf16_file`, `source_file_*`, `exports`, `remote_copy_reload` | `devices_files open_`, `devices_files source_file` |
| `devices/` | `devices_files` | `devices`, `devices_adb`, `devices_adb_server`, `devices_adb_wifi`, `add_device_dialog`, `device_*`, `this_computer` | `devices_files device`, `devices_files add_device_dialog` |
| `live/` | `live` | `live`, `live_*`, `logcat`, `logcat_kernel`, `follow_browser`, `time_deltas_live`; flood in `perf` | `live live_`, `live logcat`, `perf live_` |
| `terminal/` | `terminal_commands` | `terminal`, `terminal_shell`, `terminal_ask_stop`, `terminal_log_space`, `terminal_log_space_lifecycle`, `terminal_live_batch` | `terminal_commands terminal` |
| `commands/` | `terminal_commands` | `commands`, `commands_dock`, `command_args`, `agent_commands`, `agent_groups`, `agent_tab_views`, `view_commands`, `browser_console_gui` | `terminal_commands command`, `terminal_commands agent_` |
| `mcp/` | `mcp_otel` | `mcp_server`, `mcp_bridge`, `mcp_bridge_until`, `mcp_rows`, `mcp_agent_group`, `mcp_agent_watch`, `mcp_set_format_every` | `mcp_otel mcp_` |
| `palette/` | `views` | `palette` (the Command Palette; `kit_palette_colors` is the Theme's colors) | `views palette` |
| `settings/` | `views` | `settings`, `themes`, `perf_monitor_log` | `views settings`, `views themes` |
| `diagnostics/` | `views` | `diagnostics`, `error_log`, `program_log`, `perf_monitor_log` | `views diagnostics` |
| `shell/` | `views` | `smoke`, `no_literals`, `shipped_row_ids`, `shell_two_phase_start` (window start) | `views smoke`, `views shell_` |
| `kit/` | `views` | `kit_buttons`, `kit_palette_colors`, `kit_tokens_store`, `kit_themes_gen` and `kit_token_derive` (both `#[ignore]`, by hand), `no_literals` | `views kit_` |
| `ws/` | none yet | covered through the feature files above (undo, toast, ids are reached by their tests) | none yet |

`perf` holds cost and redraw-count guards (`row_redraws`, `ruler_*`, `column_resize_*`, `search_append_cost`,
`live_row_redraws`, `live_keep_place_flood`): they belong to the feature in their name, run with
`perf <file>`. Files are matched to folders by name and by what they `use`; where a file serves two folders
it is listed in both. Unit tests (`#[cfg(test)]` in `src/`) are the only coverage of pure helpers such as the
cell split in `log_core::log_format`.

**A new feature's test file:** create `tests/<binary>/<feature>_<topic>.rs` in the binary of the table above
(the one whose files the feature talks to: a screen of the Main View goes in `views`, a Device or file flow in
`devices_files`, a Live Log Space in `live`, a Terminal or Command in `terminal_commands`, an MCP tool or
OpenTelemetry in `mcp_otel`, a cost guard in `perf`), add `mod <feature>_<topic>;` to that binary's `main.rs`
in alphabetical place, take `crate::serial()` first in every test, then add a row or a file to the table here.
A new binary is for a new family only (it links the crate again).

### Where each folder's terms are defined

Each folder's words live in a section of [`CONTEXT.md`](../../CONTEXT.md) (the `mod.rs` charters do not repeat
them; the top of `CONTEXT.md` lists terms people mix up).

| Folder | Terms (section) |
|---|---|
| `spaces/` | Log Space, File View, Project, Row Order, Rotation Chain: [Spaces](../../CONTEXT.md#spaces) |
| `live/`, `terminal/` | Live Log Space, Live Window, Follow, Terminal: [Live](../../CONTEXT.md#live) |
| `devices/`, `files/`, `mcp/` | Device, Connection Type, Route, Remote Cache, MCP Server: [Spaces](../../CONTEXT.md#spaces), [Live](../../CONTEXT.md#live) |
| `view/`, `inspector/` | Main View, Parsed View, Column, Ruler Lens: [Views](../../CONTEXT.md#views) |
| `marks/` | Line Selection, Marker, Bookmark: [Marking](../../CONTEXT.md#marking) |
| `formats/`, `otel/` | Log Format, Reader Plugin, Line, Continuation Line: [Lines](../../CONTEXT.md#lines) |
| `search/`, `filter/`, `highlight/`, `focus/`, `bottom/`, `compare/` | Search, Filter, Scope, Highlight Rule, Focus Tab, Bottom View, Patterns, Compare: [Canvas, Search and Filter](../../CONTEXT.md#canvas-search-and-filter) |
| `kit/`, `shell/` (icons) | Lucide icon vocabulary: [Icons](../../CONTEXT.md#icons) |
| `commands/`, `palette/`, `settings/`, `diagnostics/`, `ws/` | no section of their own yet; Command words sit in Canvas, Search and Filter and Live |
