# 08: Logs on SSH and ADB Devices

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** 06 (a Device's log is read as a Live one).

An agent reads and follows a log on a server or a phone the user already set up in the app, with the app closed. `log_core::device` has the clients (`Router`, `SshRemote`, `AdbRemote`) and the saved Devices (`device::store::Store`).

## What it reads

- [ ] `log_mcp --devices` turns this on; without it, `device` is refused. With it, `--root` may be left out.
- [ ] `open` takes `device` (a saved name) with `paths` (SSH and ADB files, globs too) or, on ADB, `logcat: true` with optional `packages` and `buffers`.
- [ ] A tool to find files: `list`, with `device` and `dir`: names, sizes, times, newest first, with a `limit`. With no `device`: the Devices agents may use.
- [ ] It reads the newest lines (`last_lines`, default 10,000) and `follow` goes on from there. The answer says that older lines were not read, so a `count` over them is never taken for the whole file.
- [ ] `read`, `search`, `count`, `patterns` and `wait` work as on a local log.
- [ ] A lost connection: `wait` says so and since when; the server tries again as the app does. Lines missed meanwhile are read or counted as missed.
- [ ] Nothing is kept on disk: no Remote Cache.

## Permission

- [ ] Before each connection, reconnecting included, `log_core::agent_gate::check_devices` on the Settings and Devices as they are on disk now: Allow control, Allow devices, the Device's box. The refusal names the switch.
- [ ] `agent_gate::command_refusal`: a Route with a Proxy Command, or through one, is never connected.
- [ ] Every Jump Server on the way is one the user saved; the box asked for is that of the Device named, as in the app.
- [ ] No Device, setting or known host is added or changed. No shell text from the agent; a path is always quoted (`remote::command::shell_quote`).
- [ ] The adb server is never restarted, and no phone is paired.

## Nobody is there to answer

- [ ] An unknown or changed host key: refused, nothing trusted. The error says to connect once in the app.
- [ ] Sign-in with a key or ssh-agent works; a saved password or passphrase is used only if it can be read without asking. Anything that would ask (`SignInRequest`, `HostKeyRequest`) is refused at once, never left waiting.
- [ ] Check first: does macOS show a Keychain dialog when `log_mcp`, another binary than the app, reads a password the app saved (`remote/secrets.rs`)? Windows too. If it does, saved passwords are not used and the error says to use a key or ssh-agent. Write the answer down here.
- [ ] No secret, and no text of a failed sign-in that holds one, goes into an answer or the log.

## Done when

- [ ] Tests with `FakeRemote` and the fake adb server: open, glob, follow, `list`, a lost connection, Logcat, the note about older lines.
- [ ] Permission tests: each switch and the box off, switched off between two calls, a Proxy Command Route, an unknown host key, a sign-in that asks.
- [ ] The tests against a real sshd stay behind their environment variable (run only when asked).
- [ ] ADR-0025 and `CONTEXT.md` say that the switches of Settings › Agents hold for the Standalone MCP Server too, and so does the text on that page.
- [ ] Descriptions stay in the 6,000 character limit, or the limit is raised on purpose in ADR-0051.
