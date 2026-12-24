# 03: The last Log Format picked is the one shown

**Type:** bug

**Status:** needs-triage

**Blocked by:** None

## Problem

Found by reading, not reproduced. Pick B, then C before B is read (Static). Nothing stops B's read, and which one stays depends on which ends last:

- **One file:** `read_into`'s `Guard` compares name, sources, names, `format` and `scope`. A file's own format is in none of them (it is in `file_choices`). If C ends first (Auto-detect is about 10 times faster), B's older read then replaces it: the view shows B, the kept choice is C.
- **Several files:** if C ends first, B's guard sees that `format` changed and runs `load_planned` with B's plan again: B is shown and kept. If B ends first, C is read a second time.

## What to build

A read number per Log Space: a new pick takes the next, and an older read that ends is dropped, as `show_file` does with `tab_reveal`. Changes that must not be lost (a rename or Add files… during the read) still merge as now. Stop the older Indexing early if it is cheap to do.

- [ ] Test: a slow read of B ends after a fast C, for one file and for several: C is shown and kept
- [ ] Test: Add files… during a format change keeps both changes

## Done (2026-12-24, branch `claude/log-format-switch`, not merged)

A read whose Log Format is no longer the one kept is dropped. Tested with two picks in a row on one file, not with several files, nor with Add files… during a change.
