# 01: The Preview Tab, for logs

Status: done
Type: task
Blocked by: none

**What to build:** a press on a Static Log Space or one of its files in the left dock opens it in the one Preview Tab. The next such press replaces it.

- The new one takes the place of the old one in the strip. With no Preview Tab yet, it goes where a new tab goes today.
- Its name is in italics; everything else of the tab is as today. Its accessible name and tooltip say it is a preview.
- It becomes a kept tab by: a double click on the tab, a double click on its row, a drag that moves it, or **Keep Tab** in its right-click menu (there only while it is a preview) and in the Command Palette (no default Shortcut).
- ×, middle click, ⌘W, Close Others and Close All treat it as any tab.
- It comes back after a restart as a preview. A `spaces.json` without the new field reads as before: every tab kept.
- `get_state` tells agents which tab is the preview.
- A Live Log Space, and a File View of one, opens kept.

**Where:**
- One value for the window, such as `Option<StripTab>`, rather than a flag on `TabRef`: pages have no `TabRef`, and "one at most" then holds by itself. `shell`, `spaces`, `devices` and `commands` all need it, so it sits in `ws` (ADR-0048; run `scripts/check_layout.sh`).
- The presses: the two `open_entry` calls in `shell/left_dock.rs`. The insert: `spaces/show.rs`, `activate`. The look and menu: `shell/tab_bar.rs`.

**Watch out:**
- `CONTEXT.md` has a Pinned Tab, but log_nsh has no way to pin one today: `TabRef::pinned` is only read. A pinned tab is never a preview; adding the pin is not part of this ticket.
- `activate` is also how every other open shows its tab. Preview has to be asked for by the caller; the default stays kept.
- A Dormant Log Space, or a file with its own Log Format, is read off the UI thread and its tab comes later. The wish to preview travels with that reading. The old preview goes only when the new one is there; a read that fails, or is overtaken by another press, replaces nothing.
- Do not replace with `view::tabs::close_tab`: it first shows a neighbor, which may read it. What `close_tab` lets go of (`forget_session`, `let_go_unless_tabbed`) still has to happen. From a Log Space to a file of the same one, its lines must not be let go and read again.
- The value follows its tab: a file taken out of the Log Space (`StripTab::without_file`), a Log Space removed and its Undo.
- `tab_order::install` drops a tab that is not open from the dragged order: do the replace in one `batch`, as `rename_page` does, or the new tab lands at the end.
- Double clicks: the strip is built again when the tab shown changes, and `base_tab().on_press` gives no click count. Check that the second press still counts as one double click, on the tab and on the row (`devices/dock.rs` keeps its rows the same view for this reason).

**Docs:** an ADR with the PRD's decisions, "Preview Tab" in `CONTEXT.md` (and in Log Space, File View and Pinned Tab where they speak of tabs), the spec `log-space`, and the italic name in `docs/design-system.md`.

- [x] Three Static Log Spaces pressed one after another: one tab, in the same place, showing the third
- [x] Each way to keep it works; the next press then opens a new preview and the kept one stays
- [x] A press on a row whose tab is kept shows it and leaves the Preview Tab alone
- [ ] Open Files, a drop, Recent Opens and the Command Palette open kept tabs
- [x] A Live Log Space opens kept and reads on while others are looked at
- [x] A replace in a dragged strip keeps the place
- [x] A slow read overtaken by another press leaves one preview, the last pressed
- [x] An Agent Tab of the replaced Log Space keeps its lines
- [x] After a restart the preview is still one; an old `spaces.json` opens with every tab kept
- [ ] Turning italic to upright does not cut the name
- [x] Measured and written below: big log A, then B, then A again, before and after this change
- [x] Tests of `views` that open tabs from the dock pass or are changed on purpose (`log_space_tabs`, `spaces_sidebar`, `tab_drag_order`, `tab_strip_reveal`, `log_space_persistence`)

## Comments

- Built as `ws/preview.rs` (the state), `spaces/show.rs` `activate` (the replace) and `live/open_entry.rs` `look_at` (the press). ADR-0056.
- Double clicks are told by `ws::pressed_twice` (the same row or tab, within 500 ms): the first press draws the strip and the dock again, and the framework counts the clicks of one view. A tab closed between the two presses makes the second a first one.
- A double click before the lines are read takes the place of the Preview Tab and is kept, the same as when they come between the two presses.
- Tests that opened two tabs with one press each in the dock now press twice: `log_space_persistence`, `tab_drag_order`.
- Not checked by itself: a drop, Recent Opens and the Palette (they call `open_entry` or `open_logs`, which open kept; Open Files is tested), and how the name looks as it turns upright.
- Measured (`tests/perf/preview_tab_cost.rs`, test build, headless, two logs of 3,000,000 lines and 214 MB, indexed before): back to A after B, first line and whole count in 29 ms with tabs kept (as before this change), 49 ms with the Preview Tab, where A is read again from its saved index. With 300,000 lines: 28 ms and 42 ms. The first read of a file, before it has an index, is not in these numbers.
