# 20: Open a copy keeps names Windows cannot write, and reads the path back wrong

Status: resolved (code done, unit tests written, not run on Windows)
Priority: high

**Problem:** Left out of ticket 13. Open a copy (and an agent's `open_tab` with a `device`) saves to `copies_dir(device).join(path)` as it is: `devices/follow.rs` `copy_targets` and `copy_then`. On Windows a `:` in the Device's name (`10.0.0.5:2222`) or in the path is refused, as in ticket 13.

Cleaning the names alone is not enough: `spaces/entry.rs` `SourceSpec::of_path` reads the Device and the path on it back from the copy's place. On Windows that gives `/var\log\app.log` with `\` already today, and a cleaned name would give a path the Device does not have.

**What to build:** Names from `log_core::remote::download::local_paths` for the copies, and the Device and its path kept with the copy (not read back from the file's place). Copies made before stay readable.

- [ ] (rule covered by a unit test, not run on Windows) On Windows a copy of `/var/log/app-10:00.log` of `10.0.0.5:2222` opens, and its source says that Device and that path
- [x] macOS and Linux paths unchanged; a saved Log Space with a Remote Copy still opens
- [x] Unit tests with the platform as a parameter

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `log_core::remote::copy_place` (`copy_place`, `copy_origin`), not `local_paths`: that one numbers clashing names per call, and a copy must lie in the same place at every open. On Windows what a name cannot hold is written `%3a`, and capitals are told apart by a folder in front (`%~0002~`), so the Device and its path are read back exactly and no index file is kept. Copies made before read as they lie, and a path saved as `/var\log\app.log` is mended when `spaces.json` is read. Files keep the Device's names in the app. Nothing was run on Windows.
