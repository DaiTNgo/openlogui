# 01: Interface text in the mono font grows with Data Font Size

Status: resolved

`kit::mono()` (`kit/text.rs:14`) sets `text_size(data_font::size())`. Every caller that does not add `text_xs()` is drawn at the log rows' size. The setting says Data Font Size is "the size of the text of the log lines" (`log_core/src/prefs.rs:142`). ⌘+ changes it, up to 32 pt.

Seen at a large size (user's screenshot, 2026-12-25): status bar error and warning counts, the `.*` button in Search (spills out of the field), "Plain text" and "MESSAGE" in the Columns panel.

## Callers with no size of their own (interface, should be 12 pt)

- `kit/buttons.rs:880`: every `btn(..).mono()` label (status bar, view bar, `.*`, Compare picker, Device title item, ADB app chips, console)
- `view/columns_panel.rs:64,103`
- `kit/cards.rs:205`, `filter/values.rs:227`
- `highlight/panel.rs:279,622,728`, `marks/markers.rs:838`
- `settings/row.rs:209,261`
- `formats/editor/page.rs:473,475,532,537,554`, `formats/editor/telemetry.rs:609`
- `devices/files/rows.rs:175`, `devices/files/progress.rs:282`
- `otel/traces/list.rs:41,74`, `live/sources.rs:506`, `live/console/save_row.rs:161`, `live/console/cmds.rs:257`
- `commands/tab.rs:239,523`

`devices/files/path.rs` and `otel/traces/layout.rs` work out widths from 12 pt (`MONO_CHAR_W`), so they are wrong now and right after the fix.

## Must stay at the log size

- `search/paint.rs:63` (painted grid cells), `view/grid/row.rs:144`
- `marks/markers.rs` `painted()` and `kit/text.rs` `colored()` already take a size

## Fix

`mono()` is 12 pt (`text_xs`). A second builder for log text takes the data size; only the places under "stay" use it. New callers are then right by default.

Output lines (`terminal/ansi.rs:15,17`, `live/console/panel.rs`, `commands/tab.rs:424,597`) are ticket 04.

## Answer

`mono()` is 12 pt; `log_mono()` takes the data size.
