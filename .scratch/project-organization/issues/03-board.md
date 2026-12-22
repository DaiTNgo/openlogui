# 03: `.scratch/BOARD.md` generated from the tickets

**Type:** task
**Status:** needs-triage
**Blocked by:** 02

## Problem

There is no single view of open work. Today it takes a shell loop over 42 folders and 38 OpenSpec `tasks.md` files.

## What to build

- `scripts/board.py` (stdlib only): reads `.scratch/*/issues/*.md` (`Status:`, `Type:`, `Blocked by:`) and `openspec/changes/*/tasks.md` (done/total), writes `.scratch/BOARD.md`:
  - Ready (unblocked `ready-for-agent`), Needs a human, Needs triage, Blocked;
  - OpenSpec: changes ≥ 90 % done (close them), 0 % done (parked).
- No hand edits to `BOARD.md`; it is regenerated.

- [ ] `python3 scripts/board.py` writes the board in under a second
- [ ] The board lists the frontier the wayfinder rules in `docs/agents/issue-tracker.md` would pick
