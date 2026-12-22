# PRD: How the project is organized and managed (review 2026-12-21)

Status: needs-triage

## Problem

The features are in (README "What it does"): one timeline from many files, Live Log Spaces on SSH/ADB/browser Devices, Focus Tabs, Highlight Templates, Bookmarks, OTel, Reader Plugins, MCP. The way the work is *organized* did not grow with them. Work is tracked in three places that overlap, statuses are free text, finished work is not closed, and the code layout of `log_nsh` does not follow the feature names in `CONTEXT.md`.

Two earlier reviews cover the code itself and are not repeated: `.scratch/maintainability/` (structure, 2026-12-20) and `.scratch/architecture-review/` (run time, 2026-12-21). This review is about *where things live and how work moves*; tickets link to those where they touch.

Research only: no code or file was moved.

## Measured (2026-12-21)

| Thing | Finding |
|---|---|
| Work trackers | 3: `openspec/changes/` (38 open, 58 archived), `.scratch/` (42 efforts, 22 PRDs), `docs/adr/` (47). Plus loose specs (`docs/spec-sticky-columns.md`) and decisions kept only in agent memory |
| Overlap | `agent-group-mcp` is both an OpenSpec change and a `.scratch` effort; `column-pinning` (`.scratch`) and `docs/spec-sticky-columns.md` describe the same feature |
| Ticket status | Free text: `resolved`, `resolved (merged into main; not …)`, `done (in the working tree, not c…)`, `done (not committed)`. `done` is not a label in `docs/agents/triage-labels.md`. PRDs stay `needs-triage` after every ticket is resolved |
| No board | No single place says what is open. Finding it takes a shell loop over 42 folders |
| OpenSpec WIP | 38 open changes: ~22 miss 1–2 tasks (mostly a GUI smoke), 4 have 0 done (`docker-engine-source`, `log-receiver`, `files-drag-out`, `quick-hide-and-saved-filters`) |
| Parallel work | 17 open worktrees/branches (`claude/reuse-01…19`) under `.claude/worktrees/`, none merged yet |
| Code layout | `log_nsh/src`: ~93 files flat + 7 folders, 57k lines in top-level files; `log_core` already grouped by folder |
| Docs | `CONTEXT.md` 127 KB, one file; `docs/` mixes design-system, a spec, Windows notes, research, 19 brand folders |
| Repo weight | `logs/` 884 MB of probe data (ignored), `docs/brand/` 18 untracked concept folders next to `olui-final/` |

## What is sound (keep it)

- **One vocabulary.** `CONTEXT.md` terms are used in code, specs, tickets and the UI.
- **Decisions are written down.** 47 ADRs, accepted/rejected with reasons; reversals noted.
- **Spec-first features.** OpenSpec proposal → design → tasks → archive works; 58 changes archived.
- **Reviews end in tickets**, numbered, with `Blocked by:` and a suggested order: easy to hand to parallel agents.
- **Engine/UI split.** `log_core` has no UI crate in its tree; `scripts/check_core_deps.sh` guards it.

## Proposed organization (after)

One rule per kind of work, one board, one layout that mirrors `CONTEXT.md`:

| Kind of work | Lives in | Ends when |
|---|---|---|
| Behaviour the user sees (new or changed) | `openspec/changes/<name>` | archived into `openspec/specs/` |
| A decision that is hard to reverse | `docs/adr/NNNN-…` (+ `docs/adr/README.md` index) | Accepted / Superseded |
| Review, research, refactor, bug with no spec change | `.scratch/<effort>/` PRD + tickets | every ticket `resolved`/`wontfix` → effort moved to `.scratch/archive/` |
| Idea not started | `.scratch/backlog.md` one line each | promoted to an OpenSpec change |
| Vocabulary | `CONTEXT.md` (split per area, see maintainability 08) | — |

Code: `log_nsh/src/<area>/` with the same area names as `CONTEXT.md` and `log_core/src/<area>/` (ticket 04).

## Tickets

| # | Ticket | Type |
|---|---|---|
| 01 | One home per kind of work; fold the overlaps | task |
| 02 | Canonical statuses and a `Landed:` line | task |
| 03 | `.scratch/BOARD.md` generated from the tickets | task |
| 04 | Target layout: `log_nsh` areas = `CONTEXT.md` areas | research |
| 05 | WIP limits: OpenSpec changes and parallel branches | task |
| 06 | `docs/` map and repo weight | task |

Suggested order: 02 → 03 (cheap, makes the rest visible) → 01 → 05 → 06. 04 only after the 17 `reuse-*` branches are merged or dropped (it touches every `use crate::…`).
