# 22: A rename fails on Windows when another program holds the file for a moment

Status: resolved (tests pass on macOS, not run on Windows)
Priority: medium

**Problem:** On Windows a rename is refused while another program (an antivirus, the search indexer, a backup) has the file, or a file in the folder, open without sharing delete. `log_core/src/unpack.rs` `Part::finish` knows this and tries again (5 times, 100 ms apart). These do not:

- `log_core/src/fs_util.rs` `write_whole` (`temp.persist`): every config file through `ConfigFile`, the session, the caches. A refused save is only logged, so a change can be lost if nothing saves again before the app ends.
- `log_core/src/plugin/store.rs` `install_via`, `remove`, `undo_remove`: whole folders with a `.wasm` just written, what an antivirus scans. Installing, updating or removing then says an access error.
- `log_core/src/damaged.rs` `set_aside`: a refusal here also stops the save that follows.
- `log_nsh/src/diagnostics/logfile.rs` `roll_over`: it retries later on its own; least important.

**What to build:** One rename in `fs_util` that tries again on Windows for "access denied" and "sharing violation" only, used by all of these and by `Part::finish`. The wait is short and has a limit: some saves may run on the UI thread, so check which do before choosing it.

- [x] Unit test of the retry rule with the rename passed in: refused twice then done; another error returns at once; the limit holds
- [x] macOS and Linux: one try, as today
- [ ] (rule covered by a unit test, not run on Windows) On Windows: a save while another program briefly holds `spaces.json` without sharing is kept

Found by reading the source on 2026-12-26; not reproduced on Windows.

**Done 2026-12-26:** `log_core::rename` (`rename`, `while_held`), a module of its own because `fs_util` and `damaged` would otherwise use each other. Tried again after access denied, sharing and lock violations, 5 times over half a second in all: `ConfigFile::save` may run on the UI thread, so a file that stays refused holds the window that long. Used by `write_whole`, `PluginStore`, `set_aside` and `Part::finish` (which tried again after any error before). `logfile.rs` `roll_over` stays as it is: it tries again on its own at a later line. Nothing was run on Windows.
