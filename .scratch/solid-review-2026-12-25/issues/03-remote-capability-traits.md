# 03: `Remote` in capability traits

**Type:** task

**Status:** needs-triage

**Blocked by:** 01. Answers question 1 of `architecture-review/15`.

## Problem

`Remote` (`log_core/src/device/remote.rs:135`) has 45 methods for six jobs. 36 have a default that says "cannot", so:

- leaving one out compiles and is silent (ticket 01 is this);
- whether a Device can do something is known only by calling it and reading an error text, so the UI asks its type instead (ticket 05);
- ADB server work (`pair`, `pair_qr`, `discover`, `adb_status_line`, `restart_adb_server`, `adb_log_copy`) takes no `Device` at all, and is still on the per-Device interface;
- `Router::of` sends Browser to `SshRemote`, which is not what a Browser is.

## What to build

Small traits, by who uses them:

| Trait | Methods |
|---|---|
| `Connection` | connect, disconnect, probe, live_settings, latency, lost_signal, remember_secret |
| `Files` | list, mkdir, delete, rename, upload, read_file, download, walk, exists, stat_many, chmod, set_mtime, create_file, home_dir |
| `Exec` | shell, shell_cwd, shell_foreground, exec, pipe |
| `Follows` | follow, follow_from |
| `Forwards` | forward_on, forward_off, forward_off_all, forward_states, forwards_hold |
| `Android` | packages, install, bug_report, logcat_replace, adb_info, switch_to_wifi |
| `AdbServer` (no Device) | discover, pair, pair_qr, adb_status_line, restart_adb_server, adb_log_copy |

- The router stops being a `Remote`: `files(&Device) -> Option<&dyn Files>`, and so on. `None` is "this type cannot", in one place, and there is nothing left to forward.
- Inside a trait a method has a default only when the default is right for every type (`download` over `read_file`). ADB has no `rename`, `chmod`, `set_mtime` or `create_file` today: keep those apart (`FileEdits`) or give them an honest error in `AdbRemote`, not in the trait.
- One trait per commit, the old method calling the new one until its callers moved. Start with `AdbServer`: fewest callers.
- `set_remote` and `FakeRemote` stay as the test seam; the fake implements the traits.

Not in this ticket: the global `remote()`, leases, a Device registry (`architecture-review/15`, questions 2–4).

- [ ] No trait method has a default that only returns "cannot"
- [ ] A new Connection Type implements only the traits it has
- [ ] `devices_files` and `live` tests pass
