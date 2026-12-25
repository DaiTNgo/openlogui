# 07: Open remote files from a Device

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

`workspace.open` and `open_tab` take local paths; the picker's Device side has no Command. Needs Allow devices + the Device's box.

- [x] `devices.list_dir {device, path}`: returns entries (name, kind, size, time) — read side of picker_ui.rs:1212, live/picker.rs:642.
- [x] `workspace.open_remote {device, paths, mode: static|live, rotated?, start_from?, name?, format?}` (picker_ui.rs:1007, live/picker.rs:716/:986/:1005/:1047). `open_tab` gets the same `device` so an agent can open into its group.
- [x] `devices.follow_logcat {device, app?, buffers?}` runs without the picker (today it only opens it, devices/cmds.rs:252; live/android.rs:320/:373).
- [x] Recent entries: `workspace.open_recent {index}` + read the Recent list (picker_ui.rs:1189/:1198).
- [x] "Follow a browser…" on This Computer in one Command (picker_ui.rs:1165, follow_browser.rs).

## Comments

**2026-12-25:** all already there; nothing added but the check of the buffer names, now shared with ticket 06. A follow that fails at once still answers with `space: null` and says why only on the status bar.
