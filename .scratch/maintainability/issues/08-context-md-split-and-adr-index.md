# 08: `CONTEXT.md` split and an ADR index

**Type:** task (docs only)

**Status:** needs-triage

**Blocked by:** None

## Problem

`CONTEXT.md` is 124 KB / 737 lines: every agent session that reads it pays for the whole glossary, and people cannot find a term quickly. `docs/adr/` has 47 ADRs and no index; a few were reversed later (e.g. Filter-not-kept in ADR-0030, reversed 2026-12-19), which you only find by reading them all.

## What to build

- Split `CONTEXT.md` by area (e.g. Log Spaces and views, Search/Filter/Scope/Highlight, Devices and Remote, Live, Terminal and Commands, Telemetry/OTel), each its own file under `docs/context/`; the root `CONTEXT.md` becomes a short index (one line per area, plus the handful of terms used everywhere). Follow the `domain-modeling` skill and `docs/agents/domain.md`; update that doc if the layout changes.
- `docs/adr/README.md`: one row per ADR with number, title, status (accepted / superseded by NNNN / reversed on date).

- [ ] Root `CONTEXT.md` under ~150 lines, linking to the area files
- [ ] No term lost (diff the term headings before and after)
- [ ] ADR index lists every ADR with its status
- [ ] `docs/agents/domain.md` matches the new layout
