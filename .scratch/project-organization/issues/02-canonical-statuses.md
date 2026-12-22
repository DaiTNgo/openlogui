# 02: Canonical statuses and a `Landed:` line

**Type:** task
**Status:** needs-triage

## Problem

Ticket statuses are free text (`done (not committed)`, `resolved (in main; not built or …)`). `done` is not a label in `docs/agents/triage-labels.md`, so a script cannot tell open from closed. PRDs whose tickets are all resolved still say `needs-triage`.

## What to build

- `Status:` holds one canonical label only: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `claimed`, `resolved`, `wontfix`.
- Where it landed goes on its own line: `Landed: <commit or branch>` and, when it matters, `Not verified: GUI smoke`.
- Rewrite the existing tickets once (mechanical).
- A PRD gets `Status: resolved` when every ticket is resolved/wontfix, and the folder moves to `.scratch/archive/<date>-<effort>/`.

- [ ] Every `Status:` line in `.scratch` is one canonical label
- [ ] Finished efforts are under `.scratch/archive/`
