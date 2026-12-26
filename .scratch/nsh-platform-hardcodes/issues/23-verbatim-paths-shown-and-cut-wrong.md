# 23: Windows paths keep their `\\?\` form, or lose the server of a network share

Status: resolved (tests pass on macOS, not run on Windows)
Priority: low

**Problem:** `std::fs::canonicalize` answers `\\?\C:\logs` on Windows, and `\\?\UNC\server\share\logs` for a network share.

- `log_core/src/terminal/session.rs` `change_folder` takes off `\\?\` only. For a share this leaves `UNC\server\share\logs`, a relative path that names no folder: the next line runs in the wrong place or fails. Only the Terminal's Plain mode (a shell that gave no marks, as when a Group Policy blocks the script of ticket 14).
- `log_mcp/src/roots.rs` `folders` tells the agent its folders as `\\?\C:\...`.
- `log_core/src/files/archives.rs` `Key::of` keeps the Archive's path in that form, and `log_nsh/src/mcp/state_lists.rs` `unpacked` gives it to the agent.

Comparing two canonical paths (`spaces/open.rs`, `mcp/groups.rs`) is right as it is.

**What to build:** One function in `log_core` that makes such a path plain (`\\?\C:\x` → `C:\x`, `\\?\UNC\s\d` → `\\s\d`, anything else unchanged), used where a path is shown or kept as the Terminal's folder. The register of Archives keeps matching the lines it already has.

- [x] Unit tests of the function on every OS (a text rule)
- [ ] (rule covered by a unit test, not run on Windows) `cd` to a folder of a share in Plain mode leaves `\\server\share\...`
- [ ] (the two places named above, not run on Windows) No `\\?\` in what `log_mcp` and the app's MCP server answer

Found by reading the source on 2026-12-26; not reproduced on Windows.

**Done 2026-12-26:** `log_core::local_path::plain`, used by `change_folder`, `Roots::folders` and `unpacked`. The register of Archives keeps its paths as they were, so its lines still match. Nothing was run on Windows.
