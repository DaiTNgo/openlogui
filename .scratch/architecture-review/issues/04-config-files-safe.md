# 04: A damaged config file becomes defaults and the next save erases it; one config-file layer

**Type:** task

**Status:** needs-triage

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
- [ ] A file that does not parse is kept as `.bad` and not overwritten
- [ ] A newer file is never downgraded
- [ ] Tests: corrupt file, newer version, missing file
