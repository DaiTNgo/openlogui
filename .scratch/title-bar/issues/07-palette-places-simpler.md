# 07: The palette's Log Spaces and Recent Opens, with less machinery

Status: done
Type: refactor
Blocked by: none

**Problem (KISS):** ticket 03 said the palette knows no feature and must be handed its rows. That was wrong: only the *Commands* come from the registry (R4). `palette/` stands above `live/` and `spaces/` in the order of the features and already calls both (`here.rs`, `card.rs`; R5 allows exported queries). Because of it the branch has:
- `Palette::set_places`, a stored function pointer set in `lib.rs`;
- `Place.go`, an `Rc<dyn Fn>` that cannot be compared, so `PartialEq` is written by hand and `what` is a string of `{:?}`: a field forgotten there gives a row that does the wrong thing;
- `went_into`, which compares keys such as `"space-3"`;
- the rules for which Recent Open went into which Log Space, in `shell/cmds.rs`, with no unit test (R3, R12).

**What to do:**
- `palette/places.rs` reads the Log Spaces and Recent Opens itself. A place is an enum, `Space(id)` or `Recent(Recent)`, with derived equality; one `match` runs it. `set_places`, `Source`, `what` and the `Rc` go.
- `went_into` and `cannot_open` move beside `recent_name` in `live/open_picker/`, for the palette and `workspace.open_recent` alike. `went_into` gets a table test: a file, several files, a glob, a file followed on This Computer, a Remote Copy, an Archive.
- `overlay_icon_row` repeats `overlay_row` (ADR 0047: a missing variant is a new prop). One `overlay_row` with what leads it: nothing, an indent, or an icon.

**Bug to fix with it:** a renamed Log Space of an Archive is listed twice, against "one log, one row": it is matched by name only. Open `bundle.zip`, rename its Log Space "bundle prod", type "bundle". The register of Unpacked Files (`log_core::files::archives`, ADR 0028) knows which files came from which Archive. Asking it must not touch the disk on each key typed; if it does, keep the answer.

- [x] Unit: the table above, with a renamed Archive
- [x] `views/palette.rs`, `palette_scope.rs`, `widget_book.rs`, `no_own_looks.rs` pass
- [x] Headless: a Log Space whose tab is open but **not shown** is shown by Enter (today's test starts from the tab already shown)
- [x] `scripts/check_layout.sh` passes

## Comments

2026-12-25. Built in main (cbb13d3a). The register had no lookup, so `log_core::files::archives::unpacked_from` is new: asked once as the palette opens, off the UI thread. Until it answers, or for an Archive it does not know, the name decides as before.
