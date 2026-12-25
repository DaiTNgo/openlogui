# 05: Ask a Device what it can do, not what type it is

**Type:** task

**Status:** needs-triage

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
