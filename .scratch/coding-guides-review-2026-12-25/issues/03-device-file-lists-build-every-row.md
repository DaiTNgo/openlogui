# 03: Device Files and the picker on a Device build every row

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** none

Guide: a collection that can grow uses the virtual `list`; a plain `scroll` is for small, bounded content.

## What happens

- **Device Files**, `devices/files/list.rs:107`: one `dynamic` builds a row for every entry of the folder, inside a `scroll` (`devices/files/rows.rs:79`). It follows the whole of `files_of` (`devices/files/panel.rs:26`): entries, ticks, the row the keys move, the open menu, the Filter, the name being typed. So each ↑ or ↓, tick, opened menu or letter of the Filter clones the entries, sorts them and builds every row again.
- **The picker on a Device**, `live/picker.rs:750`: the same loop, run again at each tick.

The picker for local files already met this: "every keystroke of a path through it would build every row and stall the window". It stops at 200 rows (`LIST_ROWS_MAX`, `live/open_picker/local.rs:30`). The two Device lists have no limit, and folders such as `/var/log/pods` or a log archive hold thousands.

Not measured. Rebuilding is also why the cursor's row is scrolled to by a timer (`devices/files/list.rs:113`).

## What to build

- **Device Files:** `nsh_core::element::list` over a memo of the sorted, filtered entries. Each row reads its own state (ticked, cursor, menu open, being renamed) through a `computed` by its full path, as the other virtual lists do. The Logcat row, the new-name row and the uploads not listed yet stay above the list or become items of it. ↑↓ uses `scroll_to_index`.
- **The picker:** the same limit and "more" line as the local picker; a virtual list there needs the whole dialog's scroll changed.

Keep: typing a name in a row, drag from a row, drop on the empty space, the right-click menu, columns aligned, type-ahead, PageUp and PageDown (`page_rows`).

## Done when

- [x] First measure: a probe of one ↓ in a folder of 5,000 files, before and after.
- [x] A headless test: 5,000 entries make about a screen of rows, and ↓ draws again at most the two rows it touches.
- [x] End, type-ahead and Back scroll to a row far out of sight.
- [x] A name being typed survives a transfer's progress and scrolling away and back.
- [x] Run: `cargo nextest run --test devices_files device_`, `open_picker`.

## Comments

2026-12-25: Commit db77dfec. The list is `nsh_core::element::list`; the picker on a Device stops at 200 rows. Tests and the probe in `devices_files/device_files_many.rs`. No test yet for the name of a new file or folder. The probe is not run, so there is no before and after number.

2026-12-25, tested (6322d80e): Tests pass. One ↓ among 5,300 rows, headless test build, 20 presses: median 1499 ms before (2ebb008e), 1.3 ms after; worst 1637 ms and 12 ms. The tests open and close the Filter first, because of 07.

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
