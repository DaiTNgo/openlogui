# PRD: Architecture review, runtime side (2026-12-21)

Status: needs-triage

## Problem

The features are in. Before the next round, this review looks at how the app works at run time: how data flows from a file or a Device to the screen, who owns threads and runtimes, what happens to memory under load, how state is saved, and where the trust boundaries are (MCP, plugins, secrets). It also checks the ADRs and OpenSpec against the code.

The structure side (layering inside `log_core`, the size of `Ws`, flat `log_nsh/src`, CI lint gates, test binaries) was reviewed on 2026-12-20 in `.scratch/maintainability/`. Those findings are not repeated; tickets here link to them where they touch.

Research only: no code was changed. Every finding below was read at the cited file:line; the high ones were re-checked by hand.

## What is sound (keep it)

- **One live source protocol.** `LineSource` + bounded `Outbox`/`Inbox` (`log_core/src/live/source.rs:385-600`), one reconnect policy behind `Connector` (`live/supervisor.rs`), shared by SSH files, SSH commands and ADB.
- **Line Index design.** Varint blocks of 128 lines (~2.3 B/line), rows read again from the source through a bounded, sharded Row Cache; I/O outside the lock (`index/file.rs:238-262`). Merged filter columns keep no per-row ids; match sets are roaring `RowSet`s.
- **Scope at ingest** (ADR-0040) is done the right way, continuation groups across block edges included.
- **Safe unpacking** (`unpack.rs`): streamed, free-space check, `.part` then rename, cancellable.
- **Plugins sandboxed**: no WASI in the linker, 1 s epoch deadline per call, memory limit, WIT version check.
- **MCP gate in one place** (`mcp/gate.rs:60-80`), bound to 127.0.0.1 with a token; This Computer refused for agent shells.
- **Test seams**: `FakeRemote`, `fake_shell`, `cdp::fake`, `MemorySecrets`.
- **UI ↔ engine pattern** is mostly one shape: `spawn(async { blocking(..).await })` with a cancel flag.

## Findings → tickets

| # | Ticket | Severity | Type |
|---|---|---|---|
| 01 | Pause keeps reading live sources into an unbounded queue | high | task |
| 02 | Opening a Log Space cannot be cancelled and shows nothing until done | high | task |
| 03 | Live rebuild after a user change runs on the UI thread under the space lock | high | task |
| 04 | A damaged config file becomes defaults and the next save erases it; one config-file layer | high | task |
| 05 | Two app instances race on the same config files | med | task |
| 06 | Read errors and stale filters return partial results as if complete | high | task |
| 07 | One indexing engine and one line reader (four ways to index a file today) | med | research |
| 08 | `ViewRows::row_of` is a linear scan called in loops | med | task |
| 09 | Building a merged Space holds every file's index lock for the whole merge | med | task |
| 10 | One background runtime and one CPU budget | med | research |
| 11 | Unbounded channels left on CDP, local files, Device shells and Commands | med | task |
| 12 | ADB reconnect runs `adb start-server` every second; retry policy copied around | med | task |
| 13 | Secrets kept in memory for the whole run; adb pair code on argv | med | task |
| 14 | MCP trust boundary: Read level changes the view, Control reads any file, token never rotates | med | task |
| 15 | Device layer: 42-method `Remote`, Browser outside it, config re-read from disk, no leases | med | research |
| 16 | Command registry lives in `palette_ui`; some shortcuts bypass the Keymap | med | task |
| 17 | Domain types live in `saved.rs`, config paths in `picker.rs`, UI globals in core | low | task |
| 18 | ADRs, specs and glossary out of step with the code | med | task |
| 19 | Very long lines held whole; measure per-line memory at 100M lines | low | research |
| 20 | Plugin host: memory limit per memory not per store; double compile; disk read in render | low | task |

Suggested order: 04 and 01 first (data loss and unbounded memory), then 03, 02, 06, 14. 07, 10 and 15 are design notes that unlock the rest; do them before large moves. 18 any time.

## Checked and not ticketed

- ADR-0033, 0040, 0042, 0043, 0045, 0046 are followed by the code (spot-checked). ADR-0047 is in progress under `.scratch/nsh-base-components/`.
- ADR-0038 (Docker) and 0041 (receiver) are drafts with no code: fine. When built, they must use `LineSource` + `Outbox` (see 11 for what to avoid).
