# 12: Files dropped on the window do not open on Windows

Status: resolved (unit tests pass, not run on Windows)
Priority: high

**Problem:** `log_core::space_text::file_path` (`crates/log_core/src/space_text.rs:12`) only strips `file://`. nsh gives a dropped `C:\logs\a.log` as `file:///C:/logs/a.log` (`nsh_core::platform::clipboard::file_url`), so the result is `/C:/logs/a.log`, which Windows cannot open; a file of a share (`file://server/share/a`) loses its `\\`. `open_paths` then says "Nothing to open: no files there".

Callers: `spaces/actions.rs` `drop_files` (anywhere on the window) and `commands/dock.rs:141` (a `.toml` Set dropped on Commands). The Device Files panel is right: it uses `devices/files_view.rs` `path_of_file_url(uri, cfg!(windows))`, which handles drives and shares.

**What to build:** One function for both, in log_core, with the platform as a parameter: move `path_of_file_url` there and have `file_path` use it. `file_path` keeps answering `None` for what is no file.

- [x] `file:///C:/a%20b/app.log` -> `C:/a b/app.log` on Windows; `file://srv/share/x.log` -> `\\srv\share\x.log`
- [x] macOS and Linux unchanged (`file://localhost/…` too)
- [x] Unit tests for both platforms that run on every OS; only one decoder is left

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `log_core::space_text::path_of_file_url` is the one decoder (moved from `devices/files_view.rs`); `file_path` uses it, and takes a plain `C:\…` or `\\server\…` on Windows. Unit tests take the platform as a parameter; nothing was run on Windows.
