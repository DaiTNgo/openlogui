# 03: Move the flat files into area folders

**Type:** task (pure moves)
**Status:** needs-triage
**Blocked by:** 01, 02; the 17 `claude/reuse-*` branches merged or dropped

## What to build

- Follow the PRD map, one commit per folder (`git mv`, rename per the map, fix `use crate::…`), so a conflict touches one area only.
- Old public paths that tests use stay as `pub use` in `lib.rs` for this ticket.
- `live_sources` and `follow_browser` join `live/`; `agent_group` joins `mcp/`; `mcp/NOTES.md` leaves `src/`.
- Each moved folder gets its charter (R14, ticket 11) in the same commit; files R12 splits are split here or named in ticket 11.
- Done by one session, in order; no parallel agents (every commit edits `lib.rs`).
- After each folder, run the test binary that covers it (`views`, `devices_files`, `live`, `terminal_commands`, `mcp_otel`), not the whole suite.

- [ ] `ls crates/log_nsh/src/*.rs` shows `lib.rs`, `main.rs` only
- [ ] No file name inside a folder repeats the folder (`otel/otel_tab.rs`) or ends in `_ui`/`_tab`/`_pane`
- [ ] Touched test binaries pass
