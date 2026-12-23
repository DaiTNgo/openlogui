# 04: Long names in the picker, dialogs and forms

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

The width of the window is not the cause: a name from the user has no bound.

| Where | Seen |
|---|---|
| `live/picker.rs:891` `pk-live-into`, `live/open_picker/local.rs` `pk-into` | "into …" target cut hard by 27-272, by 716 with a long command, even at 1280. The menu's item overflows by 782 |
| `devices/settings/route.rs:210` `set-route` | A long host is cut hard by 342 |
| `devices/settings/adb.rs` found Device rows | Overflow by 123-190 (measured at 187ef464; the file changed since, check again) |
| Device form foot | "Not tested yet" over Save by 25 |
| `devices/settings/meta.rs:108` `set-agents-line` | Overflows by 37 |
| Delete dialog | "… cannot be undone" overflows by 17 |
| `commands/tab.rs:827` `cmd-saved` | 149 past the edge; the Result pane goes off the window |

**Do:** names shrink with "…" and a tooltip; paths and hosts keep their end where that tells them apart. A sentence wraps. Menus get a maximum width. Command page: Result goes under the form when narrow.

- [ ] Each row above tested with a name of 120 characters, at 720 and 1280
