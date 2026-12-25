# log_mcp

The Standalone MCP Server (ADR-0051): an agent reads log files on this computer, and on saved Devices with `--devices`, with no window, port or token. The MCP client starts it and talks over stdio.

## Add it to an MCP client

Build it once: `cargo build --release -p log_mcp`. Then, with Claude Code:

```sh
claude mcp add logs -- /path/to/target/release/log_mcp --root /path/to/logs
```

Or in a client's JSON configuration:

```json
{ "mcpServers": { "logs": { "command": "/path/to/target/release/log_mcp", "args": ["--root", "/path/to/logs"] } } }
```

`--root` may be repeated. Without one, and without `--devices`, the server does not start. It reads and lists only what is under these folders, symbolic links resolved, and writes nothing.

## Devices

With `--devices` an agent also reads and follows logs on the SSH and ADB Devices saved in the app, the app closed or not. `open` takes `device` with `paths` (globs in the file's name) or `logcat: true` with `packages` and `buffers`; `list` with `device` gives the files of a folder on it, and without arguments the Devices too. Only the newest `last_lines` (default 10,000) of each file are read, at most 10 files.

- The user's switches hold, read from disk before each connection and every few seconds while a log is followed: Settings › Agents › Allow control and Allow devices, and "Agents may use this Device" on the Device.
- A Device whose Route has or goes through a Proxy Command is never connected.
- Nobody is there to answer: keys without a passphrase and ssh-agent only. Saved passwords are not read. An unknown or changed host key is refused and nothing is trusted: connect once in the app.
- Nothing is written: no Device, setting, known host or Remote Cache.

## Tools

`list` (the `--root` folders, or the files and folders in `dir`, newest first; an entry that is a link leading outside is counted, not described), `open` (files or globs, merged by time), `read`, `search`, `count`, `patterns`, `wait`, `close`. `patterns` gives an overview of a large log (each kind of message, how often, first and last time), and the `pattern` id it gives picks the lines of one in `read` and `search`. It uses the Log Formats of the app (in the app's config folder, or `$LOG_NSH_CONFIG_DIR`) and never changes them; `open` also takes a one-off `template`. When no Log Format fits, it suggests the common layout that finds a module in most of the first lines, and never applies it unasked; it also says when no row has a module.

At most 8 logs are open at once; a `read`, `search` or `count` stops after 30 s, and `patterns` then answers with the part read, saying so. Compressed files are not read. A log file can hold secrets: `--root` limits which files are read, not what is in them.

## Following a log

`open` with `follow: true` keeps reading the files as they grow and gives a `cursor`. `wait` answers as soon as a new line matches (`query`, `where`), or with no rows after `timeout_s` (30, at most 50: MCP clients commonly give up on a request after 60 s), and always gives the next cursor. No line is given twice. Lines that left the Live Window (the newest 100,000 of each file) before they were read are counted as `missed`; a rotated, truncated or deleted file is said. A last line without its line break comes once it is whole. `read`, `search` and `count` work on the lines held: the last ones there were at `open` (up to 64 KiB of each file) and all since.

## When to use the app's MCP Server instead

Use the MCP Server inside the app (Settings › Agents) to work beside the user on what they have open: their Log Spaces, Devices, live logs and Commands. The two do not talk to each other.
