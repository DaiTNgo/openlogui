# log_mcp: a Standalone MCP Server without the app

ADR: `docs/adr/0051-a-standalone-mcp-server-without-a-window-reads-log-files-over-stdio.md`.

**Goal:** give an agent a handy tool that finds things in a log fast, gives back just what was asked and does not repeat itself, with the app closed. It must beat `grep` on tokens and let the agent wait for a new line without polling.

**Not here:** Docker, Serial, Telnet, browsers; writing or changing anything; replacing the MCP Server in the app. Dropped by the user on 2026-12-22: lines around a match (`grep -C`), compressed files, comparing two runs, hiding secrets, packaging with the app.

## Tickets

| # | What | Blocked by |
|---|------|------------|
| 01 | Move the file reading code to `log_core` | — |
| 02 | One row-to-text output in `log_core`, repeated rows folded | 01 |
| 03 | `log_mcp` with `open` (Log Format in the call), `read` and `search` (also from the end), `count` | 02 |
| 04 | **Gate:** measure against `grep` on real logs | 03 |
| 05 | `patterns` | 04 |
| 06 | Live: move `live/held`, add `wait` | 04 |
| 07 | `columns` and text output in the app's MCP Server | 02 |
| 08 | Logs on SSH and ADB Devices | 06 |
| 09 | `patterns`: the level column is taken for the level of every row | — |
| 10 | `count` over time leaves out stretches without naming them | — |
| 11 | `open` suggests a template that fits the file | — |
| 12 | `list` gives the files under `--root` | — |
| 13 | `count` gives the numbers of a field (p95) — to be decided | 04 |
| 14 | OpenTelemetry traces — to be decided | 04 |

Order: 01, 02, 03, then stop at 04. 05 and 06 (then 08) start only if 04 passes. Changed on 2026-12-23: the user had 05, 06 and 08 built before 04; all but 04 are done. 07 stands on its own after 02 and is worth doing even if 04 fails.

09–14 were added on 2026-12-25 from trying the server on `logs/big-1m.log`. Order: 09 and 10 first (an agent draws a wrong conclusion from a right number), then 11 and 12, then 04. 13 and 14 wait for 04 and the user's yes.

## Rules for every ticket

- Descriptions, schemas and instructions together stay under 6,000 characters (`tests/stdio.rs`). On 2026-12-25, with 09–12, they are about 5,940, so new text needs old text cut, or the limit raised on purpose in ADR-0051.
- No `cargo build` / `check` / `run`: run only the related tests (AGENTS.md).
- `log_core` gets no nsh crate: `scripts/check_core_deps.sh`. Before a commit: `scripts/check_layout.sh`.
- Moves are pure: `git mv`, path fixes, `pub use` for old paths; no behavior change in the same commit (ADR-0048).
- The working tree had uncommitted `log_nsh` changes on 2026-12-22 (kit-overlaps, rebuild-on-change). Start 01 after they are committed.
