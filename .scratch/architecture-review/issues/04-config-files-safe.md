# 04: A damaged config file becomes defaults and the next save erases it; one config-file layer

**Type:** task

**Status:** partly done 2026-12-25 (`claude/config-not-lost`): damaged files are kept, a newer `spaces.json` is left as it is. Open: one layer

**Blocked by:** None. Related: `.scratch/lib-over-handwritten/issues/03,04` (atomic save) and 13 (config folder).

## Problem

- `fail::read_json` (`log_core/src/fail.rs:91-99`) returns `T::default()` when a file does not parse; its comment says "the next save would replace it". It is used for `devices.json` (`device/store.rs:54`), `servers.json` (`remote/server.rs:677`), `highlight_templates.json` (`hl_template_store.rs:115`), `saved_scopes.json` (`saved_scope_store.rs:84`). Prefs and history do the same with `unwrap_or_default` (`prefs.rs:259`, `history.rs:149`). Only `spaces.json` keeps a `.bad` copy (`saved.rs:1149-1160`).
  One bad byte (a crash mid-write before atomic save, a hand edit, a sync tool) loses every Device, SSH route and Template.
- An older build reading a newer `spaces.json` downgrades it: `from_json_in` has no `version > SPACES_VERSION` check (`saved.rs:986-1029`); serde drops unknown fields and the next save writes version 2. With several worktrees sharing one config dir this loses data. `view_settings` already refuses newer versions.
- ~20 files in 4 formats (TSV, TXT, JSON, TOML), each with its own load/save; only `spaces.json` and view settings carry a version. `formats::choose_for` writes with plain `fs::write` (`formats.rs:229`).

## What to build

- One `ConfigFile<T>` in `log_core` (path, `version`, `migrate`, atomic save, `.bad` copy on parse failure, refuse to save when the file is newer than this build). Every store uses it.
- Until a load succeeded or the user chose to reset, the store does not save over the file.
- A note in the UI (status note) when a file was set aside as `.bad`.

- [ ] Every config file is read through one layer
- [x] A file that does not parse is kept as `.bad` and not overwritten
- [x] A newer file is never downgraded (`spaces.json`, the one file of this list with a version)
- [ ] Tests: corrupt file, newer version, missing file

## Done 2026-12-25

`log_core/src/damaged.rs` remembers the config files whose last read failed. `fs_util::write_atomic` moves such a file to `<name>.bad` (`.bad2`…, an older one is never replaced) before the first write over it; when it cannot be moved, the write fails. Reading alone moves nothing, so a file from a newer version, or one being mended, stays in place.

- Covers `servers.json`, `devices.json`, known hosts, Log Formats and their choices, Highlight Templates, Saved Scopes, the Keymap, settings, search history, Bookmarks lists, pinned commands, the archive ledger and what goes through `config_file::read`. `spaces.json` is still set aside at once, now without replacing an older `.bad`.
- `shell/damaged_files.rs` says so in a note that stays, with Show in Finder.

Still open:

- [ ] One `ConfigFile<T>` layer. A line of a `.tsv` file that is not understood is still dropped at the next save
- [ ] `devices/edit.rs` (`pending.tsv`) and `files_view.tsv` read on their own

A newer `spaces.json` (`version` above `SPACES_VERSION`): the writer thread asks the file right before each write (`config_file::write_later_unless`, `spaces::store::newer`), so it also holds when the newer app writes while the older one runs. It is not set aside, nothing is swept from the app's folders, what reads of it shows, and a note that stays says that nothing is saved.

This works only from builds that have it, and only when `SPACES_VERSION` is raised: a field added without raising it is still dropped by an older build.
