# log_mcp

The Standalone MCP Server (ADR-0051): an agent reads log files on this computer with no window, port or token. The MCP client starts it and talks over stdio.

## Add it to an MCP client

Build it once: `cargo build --release -p log_mcp`. Then, with Claude Code:

```sh
claude mcp add logs -- /path/to/target/release/log_mcp --root /path/to/logs
```

Or in a client's JSON configuration:

```json
{ "mcpServers": { "logs": { "command": "/path/to/target/release/log_mcp", "args": ["--root", "/path/to/logs"] } } }
```

`--root` may be repeated. Without one the server does not start. It reads only files under these folders, symbolic links resolved, and writes nothing.

## Tools

`open` (files or globs, merged by time), `read`, `search`, `count`, `patterns`, `close`. `patterns` gives an overview of a large log (each kind of message, how often, first and last time), and the `pattern` id it gives picks the lines of one in `read` and `search`. It uses the Log Formats of the app (in the app's config folder, or `$LOG_NSH_CONFIG_DIR`) and never changes them; `open` also takes a one-off `template`.

At most 8 logs are open at once; a `read`, `search` or `count` stops after 30 s, and `patterns` then answers with the part read, saying so. Compressed files are not read. A log file can hold secrets: `--root` limits which files are read, not what is in them.

## When to use the app's MCP Server instead

Use the MCP Server inside the app (Settings › Agents) to work beside the user on what they have open: their Log Spaces, Devices, live logs and Commands. The two do not talk to each other.
