# 19: Packaged app writes no log file

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

mcp/logbuf.rs:141 installs `env_logger` wrapped in an in-memory ring. With `windows_subsystem = "windows"` or a Finder launch there is no stderr, so a shipped app's log and panics go nowhere on disk. nsh-core `log_file::{path, set}` only records where a log lives; the rolling file + panic hook are in `nsh_engine::logging::install` (nsh-engine is a dev-dependency; its `Logger` is private, so the ring cannot wrap it).

Options: keep the ring and also write a rolling file + `log_file::set`, or ask nsh for a hook (nsh-base-components/nsh-requests.md). Owner decides.

## Decision (2026-12-20, owner: follow the widely adopted standard)

Write a size-capped rolling log file plus panics, at the per-app standard place nsh uses (`<support dir>/<app>/logs`, here `picker::config_dir()/logs`, like VS Code/Electron apps), and register it with `nsh_core::log_file::set` so Help/diagnostics can reveal it. Keep the in-memory ring (MCP reads it); the ring writes to the file as well. `RUST_LOG` filters as today; default level info. Add "a hook to wrap nsh_engine's Logger" to nsh-requests.md so the app could later use `nsh_engine::logging::install` directly.

Type is now AFK.
