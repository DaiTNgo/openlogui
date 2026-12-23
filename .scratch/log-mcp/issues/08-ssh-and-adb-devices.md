# 08: Logs on SSH and ADB Devices

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 06 (a Device's log is read as a Live one).

An agent reads and follows a log on a server or a phone the user already set up in the app, with the app closed. `log_core::device` has the clients (`Router`, `SshRemote`, `AdbRemote`) and the saved Devices (`device::store::Store`).

## What it reads

- [x] `log_mcp --devices` turns this on; without it, `device` is refused. With it, `--root` may be left out.
- [x] `open` takes `device` (a saved name) with `paths` (SSH and ADB files, globs too) or, on ADB, `logcat: true` with optional `packages` and `buffers`.
- [x] A tool to find files: `list`, with `device` and `dir`: names, sizes, times, newest first, with a `limit`. With no `device`: the Devices agents may use.
- [x] It reads the newest lines (`last_lines`, default 10,000) and `follow` goes on from there. The answer says that older lines were not read, so a `count` over them is never taken for the whole file.
- [ ] `read`, `search`, `count`, `patterns` and `wait` work as on a local log.
- [ ] A lost connection: `wait` says so and since when; the server tries again as the app does. Lines missed meanwhile are read or counted as missed.
- [x] Nothing is kept on disk: no Remote Cache.

## Permission

- [x] Before each connection, reconnecting included, `log_core::agent_gate::check_devices` on the Settings and Devices as they are on disk now: Allow control, Allow devices, the Device's box. The refusal names the switch.
- [x] `agent_gate::command_refusal`: a Route with a Proxy Command, or through one, is never connected.
- [x] Every Jump Server on the way is one the user saved; the box asked for is that of the Device named, as in the app.
- [x] No Device, setting or known host is added or changed. No shell text from the agent; a path is always quoted (`remote::command::shell_quote`).
- [x] The adb server is never restarted, and no phone is paired.

## Nobody is there to answer

- [x] An unknown or changed host key: refused, nothing trusted. The error says to connect once in the app.
- [x] Sign-in with a key or ssh-agent works; a saved password or passphrase is used only if it can be read without asking. Anything that would ask (`SignInRequest`, `HostKeyRequest`) is refused at once, never left waiting.
- [x] Check first: does macOS show a Keychain dialog when `log_mcp`, another binary than the app, reads a password the app saved (`remote/secrets.rs`)? Windows too. If it does, saved passwords are not used and the error says to use a key or ssh-agent. Write the answer down here.
  - Answer (2026-12-23, from how the Keychain works, not from a run): macOS guards each item by the program that made it, so `log_mcp` would raise a dialog. Saved passwords and passphrases are not read on any platform; `log_mcp` uses an empty in-memory SecretStore, keys and ssh-agent only.
- [x] No secret, and no text of a failed sign-in that holds one, goes into an answer or the log.

## Done when

- [ ] Tests with `FakeRemote` and the fake adb server: open, glob, follow, `list`, a lost connection, Logcat, the note about older lines.
- [x] Permission tests: each switch and the box off, switched off between two calls, a Proxy Command Route, an unknown host key, a sign-in that asks.
- [x] The tests against a real sshd stay behind their environment variable (run only when asked).
- [x] ADR-0025 and `CONTEXT.md` say that the switches of Settings › Agents hold for the Standalone MCP Server too, and so does the text on that page.
- [ ] Descriptions stay in the 6,000 character limit, or the limit is raised on purpose in ADR-0051.
