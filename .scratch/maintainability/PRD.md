# PRD: Maintainability and room to grow (review 2026-12-20)

Status: needs-triage

## Problem

The app grew fast: `log_core` is ~65k lines, `log_nsh` ~103k lines in 93 flat files, with ~150 integration test files. Adding a feature now means touching the one window state handle that 128 files read, nothing but a manual run catches a broken UI build, and much finished work is not closed (OpenSpec changes stuck one task short of done). This review lists what makes the code slower to change and what would let it keep growing. Research only: no code was changed.

## What was measured (2026-12-20)

| Thing | Finding |
|---|---|
| `log_nsh/src` | 93 files at one level; biggest `state.rs` 2,786 lines, `space.rs` 2,464, `devices/mod.rs` 2,571, `live/held.rs` 4,292 (about 1,700 of it unit tests) |
| Window state | `state::Ws` has ~86 fields (61 `Signal<…>` in the file); 128 files of `log_nsh` read `Ws` |
| `log_core` layering | pure modules import from I/O modules: `log_format.rs`, `parser/text.rs` → `adb::advanced`; `index/*`, `model.rs`, `space_view.rs` → `live::{BreakMark, local::FileId}`; `archive.rs`, `unpack.rs` → `remote::{compress, estimate}`; `workspace/log_space.rs` → `remote::{command, browse}` |
| Heavy deps of `log_core` | `tokio` only in `adb cdp live remote terminal`; `russh`, `keyring` only in `remote` |
| CI | `ci.yml` builds and tests only the root workspace (`log_core`). `nsh.yml` jobs are `continue-on-error` and have not run green (see `.scratch/nsh-platform-hardcodes/issues/11`). No `cargo fmt --check`, no clippy, no `[lints]`, no `rustfmt.toml` anywhere |
| Tests | Uncommitted move of ~145 `log_nsh` test files into six binaries (`tests/<binary>/main.rs`) is in the working tree |
| OpenSpec | 38 open changes; 2 have every task done (`default-nav-keys`, `remote-file-picker`), ~20 more miss one or two tasks, nearly all a manual GUI smoke or a probe |
| Docs | `CONTEXT.md` 124 KB / 737 lines; 47 ADRs without an index |
| Repo | 4 `.DS_Store` files tracked; `spikes/`, `reports/`, `research_notes/` at the root |

## Checked and not ticketed

- **Two Cargo.lock files drift.** 383 shared crates; the 28 that differ are extra versions pulled by nsh or patch steps (`wasm-bindgen` 0.2.129 vs 0.2.130). Every `=` pin shared by both crates (tokio, async-channel, russh…) resolves the same. Not worth a check today.
- **`unwrap()`**: 206 calls across both crates, tests included. No pattern found worth a ticket on its own.

## Tickets

| # | Ticket | Type |
|---|---|---|
| 01 | CI gates: fmt, clippy, workspace lints | task |
| 02 | Land the six test binaries | task |
| 03 | Split the `Ws` window state by feature | research |
| 04 | Group `log_nsh/src` into feature folders | task |
| 05 | `log_core`: shared types out of `adb`/`live`/`remote` | task |
| 06 | Split `log_core` into a pure crate and an I/O crate | research |
| 07 | Close the stuck OpenSpec changes | task |
| 08 | `CONTEXT.md` split and an ADR index | task |
| 09 | Repo hygiene | task |

Suggested order: 02 → 01 → 05 → 03 → 04 → 06; 07, 08, 09 any time.
