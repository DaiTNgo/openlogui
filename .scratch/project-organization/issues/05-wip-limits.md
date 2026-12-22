# 05: WIP limits: OpenSpec changes and parallel branches

**Type:** task
**Status:** needs-triage

## Problem

38 OpenSpec changes are open; ~22 miss only a GUI smoke or a probe (see maintainability 07), 4 have no task done. 17 `claude/reuse-*` worktrees are open at once. Open work costs: merges conflict, specs drift, nobody knows what is current.

## What to build

- OpenSpec: a change with every code task done is archived; a missing manual smoke becomes one `ready-for-human` ticket in a single `.scratch/gui-smoke/` effort, so the change can close. Changes with 0 tasks done move to `.scratch/backlog.md` (proposal kept in git history).
- Rule in `AGENTS.md`: at most ~8 open OpenSpec changes and ~8 parallel branches; a branch not merged within 7 days is rebased or dropped.
- `scripts/worktrees.sh`: lists `.claude/worktrees/*` with merged/unmerged and age, to clean up by hand.

- [ ] Open OpenSpec changes ≤ 8
- [ ] No worktree older than 7 days without a note why
