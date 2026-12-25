# 13: Device Files, Port Forwards, ADB

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** 07 (`devices.list_dir`).

All need Allow devices + the Device's box.

Decided 2026-12-21 (user):
1. Delete / Rename / New file on a Device: allowed; the user's confirm becomes a required `confirm: true` arg, and the status bar names the agent (as Clear).
2. `devices.take_bug_report`: opened to agents under Allow devices + the Device's box (it only reads the Device and saves a file); drop the "Not an agent tool" comment.
3. Port Forwards: user-only (like Route/Proxy): refused with USER_ONLY; agents may read the rules and their state.


- [x] Files panel: `devices.mkdir`, `devices.new_file`, `devices.rename`, `devices.delete`, `devices.download {paths, to}` ("Download to…"), upload a folder, Refresh, Follow logs in this folder (devices/files.rs:1521/:1627/:1924–:1979).
- [x] ADB: `adb.wifi`, `adb.install {apks}`, `adb.pair {code}`, `adb.restart_server`, logcat buffers/default app, cancel bug report (files.rs:424/:445/:461, settings.rs:1940/:2141/:2255/:2413, adb_server_ui.rs:58/:76). QR pairing stays the user's.
- [x] `devices.test {device}`: the Settings Test / Browser Test (settings.rs:657/:723).
- [x] `devices.duplicate {device, name}` (devices/mod.rs:2407).
- [x] Port forward add/delete/switch refused with USER_ONLY (settings.rs:974/:1006, forwards.rs:210); `devices.take_bug_report` gated by Allow devices (devices/cmds.rs:79).
- [x] Read: Device Settings fields except secrets (port, user, jump, default_logs, variables), forwards and their state, ADB app list, bug report progress, the Device page Shell's last screen text (read only; no typing — by design).

## Comments

**2026-12-25:** all already there but the Logcat's default buffers and app: `devices.edit` read `logcat_buffers` and `logcat_app` but did not list them, so every call with them was refused. They are arguments now (`logcat_app` needs Allow devices: it is the Device Variable `package`). Test: `tests/terminal_commands/agent_devices.rs` (also `confirm: true` and the Device's box on file changes).
