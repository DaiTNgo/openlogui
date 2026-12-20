# 04: Group `log_nsh/src` into feature folders

**Type:** task (pure moves, no behaviour change)

**Status:** needs-triage

**Blocked by:** 02. Best done when few branches are open, since it touches every `use crate::…` path.

## Problem

`crates/log_nsh/src` has 93 files at one level plus 7 folders (`bottom`, `commands`, `compare`, `device`, `devices`, `live`, `mcp`). Related files sit apart only by name prefix: `hl_template.rs`, `hl_template_store.rs`, `hl_ui.rs`, `filter_hl.rs`; `otel.rs`, `otel_tab.rs`; `view_bar.rs`, `view_cmds.rs`, `view_nav.rs`, `view_share.rs`, `view_testing.rs`; `term_input.rs`, `term_shell.rs`, `terminal.rs`; `saved.rs`, `saved_scope_store.rs`, `kept_bookmarks.rs`. `log_core` already groups this way.

## What to build

- Folders by feature, e.g. `highlight/`, `otel/`, `view/`, `terminal/`, `saved/`, `settings/`, `picker/`, `marks/`. Pick the exact set from the names in `CONTEXT.md`.
- Keep the public paths the tests use working (re-exports in `lib.rs`) for this ticket, so no test changes; a later step can update them.
- One commit per folder, so a conflict with a parallel branch touches only one move.
- No file over ~1,500 lines of non-test code is a goal for later tickets, not this one.

- [ ] No top-level file in `src/` that belongs to a feature with two or more files
- [ ] `lib.rs` re-exports keep test paths working
- [ ] The test binaries touched by moved modules pass (`cargo test --test <binary>`)

## Comments

- 2026-12-21: made concrete in `.scratch/log-nsh-layout/` (PRD map + tickets 01–06). Work from there.
