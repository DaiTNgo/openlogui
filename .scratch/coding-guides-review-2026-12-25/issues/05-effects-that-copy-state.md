# 05: Effects that copy state which could be computed

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** none

Guide: a value worked out from other state is a `computed`, not an effect that writes a second signal. Between the write and the effect, readers see the old value, and nothing stops another writer.

| Where | Copies | Instead |
|---|---|---|
| `focus/tabs.rs:529` | `fp.shown` from `listed`, `hits` and `find_filter` | `Memo<Arc<Vec<usize>>>` |
| `devices/files/list.rs:101` | `logcat_apps` from the typed text and the apps found | `computed` |
| `devices/files/path.rs:150` | `display` from the path, the edit and the room | `computed` |
| `bottom/mod.rs:89` | `w.dock_hidden` from the docks and the window's width | `computed` in `bottom`, given to `Ws` |

`fp.shown` matters most: when the listed lines change, readers first see the new `listed` beside the old `shown`. No wrong screen was seen.

For the last one check ADR 0048: `Ws` is below `bottom/`, which may be why the signal is there. If so, leave it and say so in a comment.

## Left alone on purpose

- `view/tab_view.rs:253` `both_ways` and `one_way`: they join the user's View and the shown one. An equal write notifies no one, so they do not loop, and the code says so.
- Fields that keep what is typed and follow the model (`devices/settings/fields.rs:107`, `forwards.rs:147`, `devices/files/path.rs:88`): the draft and the saved value are two things.
- `lib.rs:115` `term_palette`: read outside the reactive graph.

## Done when

- [x] The first three are memos and no code writes them.
- [x] A memo of `shown` keeps equal results quiet: a batch that adds no listed line wakes no reader (compare the `Arc`, not each row).
- [x] Run: `cargo nextest run --test views focus_pane`, `--test perf live_batch_ui_work`, `--test devices_files device_path_history`, `devices_adb`.

## Comments

2026-12-25: Commits 3178808a (`fp.shown`), db77dfec (`logcat_apps`), dd28c67c (`display`). `dock_hidden` stays an effect: `Ws` sits below `bottom` (ADR 0048); a comment says so.

2026-12-25, tested (6322d80e): Tests pass.

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled. `fp.shown` is a signal again: main now renumbers the rows shown before the listed ones when lines come in among others (`rows_moved`), which a memo cannot take.
