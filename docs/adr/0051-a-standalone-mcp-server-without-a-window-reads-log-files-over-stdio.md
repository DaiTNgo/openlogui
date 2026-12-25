# 0051. A Standalone MCP Server Without A Window Reads Log Files Over stdio

> **Status: proposed (2026-12-22), built (2026-12-23).** Amends ADR-0023, which rejected "a headless MCP binary on `log_core` only" for now. Tickets: `.scratch/log-mcp/`. Ticket 04, the measurement on real logs, was meant as a gate; on 2026-12-23 the user chose to build the rest before it. It still decides whether this ADR is accepted.

## Context

The MCP Server (ADR-0023, ADR-0025) is part of the running app. An agent that only wants to read a log file needs the app open, the server switched on, a port and a token; to read one MODULE it also needs an Agent Group, an Agent Tab and Allow control.

It also costs more tokens than `grep` for the same lines. `read_rows` and `search_rows` give every row as a JSON object with all its cells and fields; hiding a column in the app does not change that. On 100 synthetic lines, counted in characters: `grep` 1x, `read_rows` about 1.9–2.2x, a table of row, time and message about 0.9x, the message alone about 0.6x. The tool descriptions and instructions add about 16,000 characters, their argument schemas not counted. These are estimates, not measured on real logs.

Following a log has no push and no blocking call: the agent asks again and again, and row numbers of a Live Log Space move as its Live Window slides.

What `grep` cannot do is already in `log_core`, which has no UI: Log Formats, the Filter by column, Row Order over several files, Patterns, Live sources. Some of the code that ties it together is still in `log_nsh`, with few ties to the UI: `spaces/timeline`, `files/reading.rs`, `formats/{built_ins,resolve,store}.rs`, `search/scan.rs`, `live/held`.

## Decision

**A second binary, `log_mcp`.** A crate `crates/log_mcp` in the root workspace, on `log_core` only, with no nsh in its dependency tree. It is the **Standalone MCP Server**. The MCP Server inside the app stays as it is: it is for working beside the user on what they have open; this one reads files when no app is needed. Neither talks to the other.

**The shared reading code moves to `log_core`.** Log Spaces read from files, their rows and cells, the Log Format library and the Search scan move down first; `live/held` moves only when following is built. This is ADR-0048's own rule: what works without a window and is needed by a second crate belongs to `log_core`. Colors and OS words stay in `log_nsh`. The app behaves as before.

**stdio.** The MCP client starts `log_mcp` as its child process, so there is no port, no token and nothing to switch on. ADR-0023 rejected stdio because the app is already running with its window open; that does not apply here. stdout carries only the protocol; the log goes to stderr.

**Few tools, short descriptions.** `open`, `read`, `search`, `count`, then `patterns` and `wait`. All descriptions, argument schemas and instructions together stay under 6,000 characters, held by a test.

**The caller picks what comes back.** `read` and `search` take `columns`, conditions by column (MODULE, LEVEL, a Detected Field) and a time range in the call itself, with no tab to set up. The default output is a text table: one header line, then one line per row. JSON is there on request. A cut answer always says how many rows were left out. `read` and `search` can start from the end ("the 50 newest errors of MODULE x").

**Numbers before lines.** `count` groups the matching rows by column or by stretch of time and gives a small table, so an agent asks "how many, where, when" without reading the lines.

**Nothing said twice.** Rows in a run that say the same thing come as one row with how many there were and the last time; a value that is the same in every row is said once above the table. What was folded is always counted in the answer, and folding can be turned off.

**A Log Format can be given in the call.** `open` takes a template for a log the app does not know, used for that open log only and never saved. When no Log Format fits, `open` says so and shows a few lines, so the agent can write one.

**A cursor, not a row number, to read on.** `wait` returns when a new line matches or the time is up, with only the new lines and an opaque `cursor`. The cursor is made of what stays the same for a line while the Live Window slides (`Space::row_key`: the file's id and the line's place among all it held). Lines that left the window before they were read are counted and said, never skipped silently.

**Read-only, inside named folders.** On this computer the server reads only under the folders given as `--root` when it starts; with neither a `--root` nor `--devices` it refuses to start. Paths are resolved, symbolic links included, before they are checked. No tool writes a log, takes shell text or changes a setting.

**It shares the app's Log Formats, not its caches.** It reads the user's Log Formats from the app's config folder and never writes there. The Index Cache stays off: its limit pass keeps only the files its own process has open, so a second process could remove the caches of the app's open tabs.

**SSH and ADB Devices the user already set up.** With `--devices` the server reads files (SSH, ADB) and Logcat (ADB) of saved Devices, under the same permission as in the app: Allow control, Allow devices and the Device's "Agents may use this Device" box (`log_core::device::agent_gate`), read again before each connection. It never asks anything, since nobody is there to answer: an unknown or changed host key, a password or a one-time code it would have to ask for, and a Route with a Proxy Command are refused, with what the user has to do in the app. It never reads a password the app saved: macOS guards a Keychain item by the program that made it, and would raise a dialog nobody is there to answer. So sign-in is by key or ssh-agent. The permission is read again every few seconds while a log is followed, and a log stops when it is taken away. It adds, edits and trusts nothing. Docker, Serial, Telnet and browsers stay with the app.

## Considered Options

- **Only improve the MCP Server in the app** (`columns`, text output): worth doing, and planned as well (ticket 07), but it still needs the app open, a port and a token.
- **Start `log_nsh` without a window**: rejected. It carries the whole UI, and its state lives in signals on the UI thread.
- **Streamable HTTP as in the app**: rejected. It brings back a port, a token and a process to keep running, for a server used by one client.
- **A command-line tool instead of MCP**: not chosen now. It would cost no tool descriptions and could be piped, but has no session: each call would index the file again, and a cursor would need state on disk. Ticket 04 compares against it if the fixed cost turns out to matter.
- **Leave Devices to the app**: the first version of this ADR. Changed on 2026-12-22 by the user's choice: the logs an agent is asked about are often on a server or a phone.
- **Move everything at once, Live included**: rejected. Live is the hardest part and is not needed to learn whether this saves tokens.

## Consequences

- There are two MCP servers. `CONTEXT.md` gets the term Standalone MCP Server, and each server's instructions say when to use the other.
- One place in `log_core` turns rows into text, used by both servers, so their output does not drift apart.
- With no Index Cache a big file is indexed again each time the server starts. Ticket 04 measures it; sharing the cache safely would be a decision of its own.
- What `log_nsh` moves down is public in `log_core`, so changing it is checked by two crates.
- Reading a log can give an agent secrets the log holds. `--root` limits which files, not what is in them; on a Device the box is the only limit, as in the app.
- Left out on purpose (2026-12-22): lines around a match as `grep -C` gives, compressed files, comparing two runs, hiding secrets, and shipping the binary with the app.
- Text from a log is data, not instructions; the server's instructions say so, as ADR-0023 does.
