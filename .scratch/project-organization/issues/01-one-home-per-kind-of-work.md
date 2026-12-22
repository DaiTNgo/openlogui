# 01: One home per kind of work; fold the overlaps

**Type:** task
**Status:** needs-triage

## Problem

The same feature can be described in an OpenSpec change, a `.scratch` PRD and a loose `docs/spec-*.md`. A reader (or agent) does not know which one is current: `agent-group-mcp` exists in both trackers; `column-pinning` and `docs/spec-sticky-columns.md` describe the same feature; `log-editor-workspace/PRD.md` is a feature spec with Rust enums, filed as a `.scratch` PRD.

## What to build

- Write the table "Kind of work → lives in → ends when" (PRD) into `docs/agents/issue-tracker.md` and one line in `AGENTS.md`.
- `agent-group-mcp`: keep the OpenSpec change; the `.scratch` ticket becomes a task in its `tasks.md`.
- `column-pinning` + `docs/spec-sticky-columns.md`: one OpenSpec change; delete the loose spec.
- `log-editor-workspace`: decide spec (→ OpenSpec proposal) or idea (→ backlog line).
- `.scratch/backlog.md`: one line per idea not started.

- [ ] No feature described in two trackers
- [ ] No `docs/spec-*.md` outside `openspec/`
