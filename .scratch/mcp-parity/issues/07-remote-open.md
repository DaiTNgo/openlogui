# 07: Open remote files from a Device

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`workspace.open` and `open_tab` take local paths; the picker's Device side has no Command. Needs Allow devices + the Device's box.

- [ ] `devices.list_dir {device, path}`: returns entries (name, kind, size, time) — read side of picker_ui.rs:1212, live/picker.rs:642.
- [ ] `workspace.open_remote {device, paths, mode: static|live, rotated?, start_from?, name?, format?}` (picker_ui.rs:1007, live/picker.rs:716/:986/:1005/:1047). `open_tab` gets the same `device` so an agent can open into its group.
- [ ] `devices.follow_logcat {device, app?, buffers?}` runs without the picker (today it only opens it, devices/cmds.rs:252; live/android.rs:320/:373).
- [ ] Recent entries: `workspace.open_recent {index}` + read the Recent list (picker_ui.rs:1189/:1198).
- [ ] "Follow a browser…" on This Computer in one Command (picker_ui.rs:1165, follow_browser.rs).
