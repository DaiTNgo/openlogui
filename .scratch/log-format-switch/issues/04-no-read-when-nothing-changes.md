# 04: No reading again when the pick changes nothing shown

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

`live/format_apply.rs`, Static Log Spaces:

- Picking the checked format again reads every file again: `set_file_format` and `set_space_format` do not compare (`set_source_format` does).
- `set_source_format` while the whole Log Space shows reads all its files again, though only that file Shown Alone changes. "Use ‹format› for every file" (`apply_every`) does the same, right after the read `set_space_format` started.

## What to build

- Same resulting format as the one in use: keep the choice, read nothing.
- Only Source File's Log Formats changed: the loaded Space takes the new `alone_formats` and lets go of those files' `alone` cells; no file of the Log Space is read. The file is read when it is Shown Alone, as ADR-0029 says.

- [x] Picking the checked format starts no read
- [ ] Setting one file's format in a Log Space of several starts no read until that file is Shown Alone
- [ ] "Use for every file" after a pick does not read the Log Space a second time

## Done (2026-12-24, branch `claude/log-format-switch`, not merged)

`format_switch::switch` reads only when the reading's Log Format changed. The other two follow from the same check but have no test of their own.
