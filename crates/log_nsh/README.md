# openlogui (crate `log_nsh`)

The log viewer's UI in Rust on Native Shell (nsh 0.10.0), which replaced the removed `log_gpui` (ADR 0018, task 4.1 of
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
nsh package --target macos         # (not run for this crate yet)
```

`nsh` is the CLI (`nsh --version`: 0.10.0). Keep the `nsh-*` crates in `Cargo.toml` at its version.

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
| `run_command` | Runs a Command by `id`; only with **Allow control** on |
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
`.scratch/log-nsh-layout/`. `scripts/check_layout.sh` guards it (top of `src/`, suffix names, folder depth, the feature graph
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
empty; the cell split is covered by `src/file.rs` unit tests.
