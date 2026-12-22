# 06: `docs/` map and repo weight

**Type:** task
**Status:** needs-triage
**Related:** maintainability 08 (CONTEXT split, ADR index), 09 (repo hygiene)

## Problem

`docs/` mixes kinds: `design-system.md`, a feature spec, Windows build notes, `research/`, `agents/`, `images/`, and 19 brand folders (18 untracked concept rounds next to `olui-final/`). `logs/` holds 884 MB of probe data (ignored, but undocumented beyond its README).

## What to build

- `docs/README.md`: one line per folder (what goes there, what does not).
- `docs/brand/`: keep `olui-final/` (the README links it) plus one `explorations.md` with thumbnails; the concept rounds go out of the repo (or into one tracked `archive/` if wanted).
- `logs/README.md`: how to regenerate each probe file, so they can be deleted safely.
- `spikes/`: each spike gets a one-line verdict in `spikes/README.md` or is removed.

- [ ] `git status` shows no untracked doc folders
- [ ] Every top-level folder is explained in README "Repository" table
