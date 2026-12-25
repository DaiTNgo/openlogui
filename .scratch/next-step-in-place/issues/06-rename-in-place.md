# 06: Rename opens a dialog instead of editing the name

**What to build:** Rename… edits the name where it is written.

**Severity:** medium: used often, and the app does it both ways. **Blocked by:** none.

**Status:** done, on branch `claude/next-step-in-place`

| What | Now |
|---|---|
| A Log Space, or a file in it (left dock, `shell/space_menu.rs:43`, `:157`; `live/ui.rs:821`) | A centered dialog (`spaces/ask.rs`) |
| A Device, from the head of its Settings (`devices/settings/form.rs:307`) | A centered dialog (`devices/name_dialog.rs`) |
| A file in Device Files; a Highlight Template | In place |

- [x] The row's name, or the heading, becomes a field with the name selected; no row changes height
- [x] Enter keeps it, Esc puts the old name back; losing the focus does the same as in Device Files
- [x] For a file: "Only its name here changes" stays, as the field's hint
- [x] A taken Device name: the reason and "Use ‹free name›" beside the field
- [x] When the row is not on screen (dock closed, palette): the dialog, as today
- [x] The focus returns to the row
- [x] "Name this Device" after Add does not change
- [x] Tests: `views/spaces_sidebar`, a Device rename test

## Comments

2026-12-25. The owner approved the mockup of 03, 04, 05 and 06. Order: 04, 05, 06, then 01 and 03.

2026-12-25. Done. The Device's name becomes the field in the head of its Settings. Checked by the tests; not looked at in the running app.
