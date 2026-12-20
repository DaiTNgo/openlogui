# 01: One icon registry, no duplicate paths

Parent: `.scratch/icon-vocabulary/PRD.md`

**Status:** needs-triage

**Blocked by:** None.

**What to build:** Every icon path of the app lives in `kit::ic`, grouped by role (objects, docks and panels, actions, navigation and state, connection kinds, Files tools, Live strips). No `&str` path remains in `devices/files.rs` (`tic`), `devices/dock.rs` (`kic`), `live/ui.rs`, `bottom/view.rs`, `palette_ui.rs`, `inspector.rs`, `picker_ui.rs`, `start.rs` or `status_bar.rs`. Names stay as they are, so the callers only change their path prefix.

Exact duplicates merge into one constant:

- `tic::UP` into `ic::UP`.
- `palette_ui::PROMPT` and `start::TERMINAL` into `ic::TERMINAL`.
- `live::PLAY` into `ic::PLAY` (pick the better-balanced triangle; check it at `ICON_XS` in the command editor and at `ICON` in the Live bar).
- `live::BIN` into `tic::DELETE` (one trash).
- `ic::EXPAND` (unused) is deleted.

`SPACES` = `FOLDER` and `TELNET` = `FOLLOW_CWD` stay for now: ticket 02 gives them their own pictures.

- [ ] One module holds all icon paths; `grep -rn '"M[0-9]' crates/log_nsh/src` finds them only there.
- [ ] A test walks the registry and fails when two names share a path, except an allow-list that ticket 02 empties (`SPACES`/`FOLDER`, `TELNET`/`FOLLOW_CWD`).
- [ ] A test fails when a registry icon has no use outside the registry.
- [ ] No screen changes other than the merged duplicates; the Live Play/Resume and the trash in Live strips look like the shared ones.
- [ ] Run only the tests that cover what changed (`kit`, live strips, Files toolbar).
