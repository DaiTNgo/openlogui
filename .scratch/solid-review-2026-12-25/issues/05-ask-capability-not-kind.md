# 05: Ask a Device what it can do, not what type it is

**Type:** task

**Status:** code done worktree-agent-ac35ece8ba0b9bab6, tests not run

**Blocked by:** 03 is better first (its `Option` accessors are the answer for most sites)

## Problem

77 comparisons `d.kind == Kind::…` (or `!=`) in 41 files of `log_nsh/src`, tests left out. Most in `devices/settings/form.rs` (8), `devices/conn.rs` (6), `devices/cmds.rs`, `live/picker.rs`, `live/android.rs`, `live/console/panel.rs` (4 each).

Unlike a `match`, a comparison gives no compile error when a type is added: Docker (ADR-0038) or Serial would fall silently into the "not ADB" side at each one. `Kind::has_shell`, `has_files`, `runs_commands` (`log_core/src/device/mod.rs`) already show the better way.

## What to build

Go through the 77 and sort them:

- **asks a capability** ("can follow a Logcat", "has a home folder", "can be a Jump Server") → a method on `Kind` next to `has_shell`, or an accessor of ticket 03;
- **draws that type's own form or words** → a `match` with every type named, no `_`;
- **really about that type** (making an ADB Device from a USB phone) → stays.

- [ ] Every comparison left is of the third sort
- [ ] Adding a variant to `Kind` gives a compile error at every place that has to decide

## Done

New on `Kind`, next to `has_shell`, each a `match` that names every type (the four old ones too): `has_full_files`, `newest_lines_only`, `is_android`, `has_tabs`, `can_be_jump_server`, `has_forwards`. Four sites draw a type's own form or words with a `match`. Three no longer ask: `remote().android(&d)` says it.

### Left, of the third sort (13)

- `live/android.rs` (4) and `live/follow_browser.rs` (1): find the saved Device of a phone, or of the Chrome of this computer.
- `devices/conn.rs`, `retry_later`: whether adb reaches it over USB.
- `settings/adb_server.rs` and `settings/form.rs` (3 of its 4 `==`: the ADB form's shape and its SSH Devices): `AdbHost::Ssh` names an SSH Device.
- `settings/form.rs`, `split_host`, and `settings/fields.rs` (2): a typed `ssh …` line, and the serial error shown at an ADB Device's Address.
- `settings/test_foot.rs`: the words of an SSH sign-in (its time, and Keep it in the Keychain).

Not counted by this ticket, and still silent for a new type: `matches!` on a type in `settings/test_foot.rs` (what has Test), `devices/cmds.rs` (`devices.test`), `settings/fields.rs` (the User placeholder) and `settings/form.rs` (`error_line`).

### Looks wrong, kept as it is

- `live/picker.rs`, `followable`: leaves ADB Devices out of the "On" row and the Device pills, though a file can be followed over adb now.
- `live/picker.rs`, `targets` and the body below it: a typed `phone:/path` on an ADB Device gives its Logcat, and the path is dropped. The comment says it "has no files yet"; it does since adb-files.
- `live/kept.rs`, `chosen`: a typed ADB Device keeps its Default Logs group, though the picker does not follow them.
- `devices/files/menus.rs` and `toolbar.rs`: New file and Rename… ask `is_adb`. `has_full_files` is the question; left because it is not a comparison and those files are being edited elsewhere.
