# 19: Packaged app writes no log file

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

mcp/logbuf.rs:141 installs `env_logger` wrapped in an in-memory ring. With `windows_subsystem = "windows"` or a Finder launch there is no stderr, so a shipped app's log and panics go nowhere on disk. nsh-core `log_file::{path, set}` only records where a log lives; the rolling file + panic hook are in `nsh_engine::logging::install` (nsh-engine is a dev-dependency; its `Logger` is private, so the ring cannot wrap it).

Options: keep the ring and also write a rolling file + `log_file::set`, or ask nsh for a hook (nsh-base-components/nsh-requests.md). Owner decides.

## Decision (2026-12-20, owner: follow the widely adopted standard)

Write a size-capped rolling log file plus panics, at the per-app standard place nsh uses (`<support dir>/<app>/logs`, here `picker::config_dir()/logs`, like VS Code/Electron apps), and register it with `nsh_core::log_file::set` so Help/diagnostics can reveal it. Keep the in-memory ring (MCP reads it); the ring writes to the file as well. `RUST_LOG` filters as today; default level info. Add "a hook to wrap nsh_engine's Logger" to nsh-requests.md so the app could later use `nsh_engine::logging::install` directly.

Type is now AFK.

## Work

- [x] Rolling file `config_dir()/logs/app.log` (5 MiB, 3 older kept, nsh's names and line format): `crates/log_nsh/src/mcp/logfile.rs`.
- [x] Registered with `nsh_core::log_file::set` in `logfile::open`, called from `logbuf::install`.
- [x] The ring logger also writes each record the `RUST_LOG` filter lets through to the file; default level info (`default_filter_or("info")`, so stderr is info by default now too).
- [x] Panic hook writes the (already sanitised) panic text to the file as `ERROR panic: ...`.
- [x] Ask "hook to wrap nsh_engine's Logger" appended to `.scratch/nsh-base-components/nsh-requests.md` (#5).
- [ ] Build and run the related tests (`cargo test --test`/lib tests of `mcp::logfile`, `mcp::logbuf`).
- [ ] Smoke: launch from Finder, see `~/Library/Application Support/log_nsh/logs/app.log`; force a panic and see it there.

## Comments

- Not built or tested (parallel-session rule). `if keep && let Ok(..)` uses a let chain (edition 2024).
- Panic lines in the file use the ring's text (message cut to one line, quoted text removed, own frames only) rather than nsh's full Rust-format text, to keep log content out of the file.
- Default stderr level changes from error to info because `default_filter_or("info")` applies to the whole logger.
- Nothing shows the path in a Help menu yet; `nsh_core::log_file::path()` is ready for it.
