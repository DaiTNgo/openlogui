# 02: Land the six test binaries

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

The working tree of `main` has an uncommitted move of the ~145 integration test files of `log_nsh` into six binaries (`tests/{views,devices_files,live,terminal_commands,mcp_otel,perf}/main.rs`), with the README updated. Until it lands, every parallel branch that adds a test file at `tests/*.rs` conflicts with it, and the crate still links once per test file.

## What to build

- Check every moved file has its `mod` line in its binary's `main.rs` (count files vs `mod` lines per folder).
- Run one binary related to the change (`cargo test --test views smoke`) to confirm the layout links; not the whole suite unless asked.
- Commit the move on its own (pure rename + `main.rs` files + README).
- Note in `crates/log_nsh/README.md` (already drafted) and in AGENTS.md that a new test is a `mod` line in a binary, never a new `tests/*.rs`.

- [ ] Every test file is reached from one `main.rs`
- [ ] `cargo test --test views smoke` passes
- [ ] Committed as one change; AGENTS.md says where new tests go
