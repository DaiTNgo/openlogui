# 08: Faults the hand styling hides

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

These are wrong today, not only uneven. Do first.

Blocked by: nothing.

- [x] Delete is accent blue in three places, not red: `dev-delete-go` (`devices/dock.rs`, `devices/files/dialogs.rs`), `set-delete-go` (`devices/settings/meta.rs`): `.appearance(Primary).tone(Danger)`
- [x] Fields that never show the keyboard focus: `compare-*-keyword` and `otel-filter` pass `|| false` to `field_box_on`; `time-from` / `time-to` (`filter/panel.rs`) and `settings-search` (`settings/page.rs`) draw their own box. `field_box_on` rings by `focus_within` itself and loses its argument
- [x] The Device tab's status bar (`devices/tab.rs` `status_bar`) writes the toast again, without its Undo: use `toast_view` of `shell/status_bar.rs`, and its dock buttons too
- [x] `fb-follow` (`live/follow_browser.rs`) is dimmed by hand but still takes a press: `.disabled(..)`
- [x] The chosen row of `set-adb-found-*` (`devices/settings/adb.rs`) turns gray under the pointer: `list_row_on`
- [x] Settings, "Data Font Size": − and + stand over and under the field, not beside it (`stepper_number`, `settings/row.rs`; seen on screen 2026-12-22). Ticket 10 moves it to a kit `spin_button`

The Device tab may not import `shell` (R1), so `lib.rs` hands its status bar the note.

Found on the way: the Open picker built its foot again when a Device connected, and a press on Follow at that moment was lost (`a_download_keeps_the_files_that_are_there` failed about 1 time in 10). Only the sentence is built again now (`live/picker.rs` `footer`).
