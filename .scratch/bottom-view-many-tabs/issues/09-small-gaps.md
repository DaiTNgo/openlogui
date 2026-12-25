# 09: Small gaps left by 01–04

Status: done
Type: task
Blocked by: none

- **A rename left open (Low).** Rename a list, open another group, come back: the field is there again and takes the focus. Leaving the group ends the rename as Escape does.
- **Tests that ticked boxes do not have.** 02: a start with Bookmarks open on a far list (the tests start on the Focus Tab). 04: no test runs `bookmark.close_other_lists` or `bookmark.close_unused_lists`, from the Palette or as an agent. 03: "All tabs" by keyboard.
- **The funnel can cut the open tab (Low).** A Find Filter that comes on widens the open Focus Tab; at the right edge its × goes out of sight. Reveal it if it was whole before (the rule of 05).

**To decide:** "Close other lists" and "Close list" leave the Bookmarks of a Log Space that is closed where they are, so their list comes back, without its name, when that Log Space opens (`marks/kept.rs`). Nothing is lost. "Close list" did so before this work. Suggested: keep it, and say it in the spec.

- [x] The rename ends; the three tests exist; the funnel case is tested
- [x] The decision is in `openspec/specs/bookmark-list/spec.md`

## Comments

2026-12-25: Decided as suggested, and in the spec. The funnel test and the rename test fail on the code before.
