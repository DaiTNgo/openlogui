# 01: Words to be read leave `ghost`

Status: ready-for-human
Type: task
Blocked by: None

**Problem:** `ghost` is 1.6 to 2.5:1, meant for marks that may be missed. About a dozen places write words or numbers in it that people need.

**What to build:** each of these gets another token. `muted_foreground` where it is the only thing that says it, `faint` where it is secondary.

| Where | What it writes | Becomes |
|---|---|---|
| `src/live/open_picker/names.rs:169` | the path of the file being named | `muted_foreground` |
| `src/shell/left_dock.rs:524`, `:525` | the second text of a row: a file's Device, its details | `muted_foreground` |
| `src/settings/row.rs:85` | where a setting is kept | `faint` |
| `src/view/bar.rs:472` | the match count while the Search text is not valid | `muted_foreground` |
| `src/live/ui.rs:526` | the state of a file that is not live, where the caller writes words with it | `muted_foreground` |
| `src/commands/tab.rs:424` | "Not run yet" | `muted_foreground` |
| `src/marks/bookmarks.rs:198`, `:218` | line numbers of a card | `faint`, as the log's own gutter |
| `src/marks/export.rs:340`, `:364` | the same in the exported picture | `pal.faint()` |
| `src/formats/editor/page.rs:566` | line numbers of the sample | `faint` |

**These stay `ghost`:** dots and icons that say "off" beside a word; the `/`, `›`, `–` and `—` between or in place of values; the `_` of a continued row; the marks before a line of a console (`live/console/panel.rs:45`, `commands/tab.rs:415`); items of a menu that are off (`kit/overlay.rs:261`); the icons of the Open picker's "Show all" rows.

**Watch out:**
- Line numbers above are of 2026-12-25 (f52105b5): search for `ghost()` again.
- `live/ui.rs:526` and `live/sources.rs:483` give one color for a dot and sometimes for words. Look at every caller; where it is both, the dot keeps `ghost` and the words get their own.
- On a selected row or the `muted` ground `faint` is not enough either (2.8 to 4.1:1): use `muted_foreground` there.
- `marks/bookmarks.rs` may have changes of the user's not committed in the main checkout. Keep the edit to those two calls.

- [x] Every `ghost()` left in `src/` is a mark, an icon, a separator or something off
- [x] A guard test like `tests/views/no_literals.rs`: a text builder (`ui(`, `mono(`, `text(`) with `ghost()` on the same line fails, unless the line says why; today's exceptions are listed
- [x] No size, weight or place changes
- [ ] Screenshots, One Light and Ayu Light: the left dock, the naming step of the Open picker, Settings, a Bookmark card

## Comments

2026-12-25, code written, nothing compiled or run yet (branch `claude/ghost-words-dfd774`).

- Changed as in the table: the Open picker's path, the left dock's second text, Settings' place, the match count, the line numbers of a Bookmark card and of its picture.
- `formats/editor/page.rs`: the line numbers are `muted_foreground`, not `faint`. A line that does not match lies on `warn_soft`, where `faint` is 2.9 to 4.4:1 (`muted_foreground` is 4.4 to 6.4).
- `live/ui.rs` and `commands/tab.rs` ("Not run yet") are not changed: their `ghost` colors only the dot. The words beside it are `fg_2` in `bar_state`, and the ground text color in `result_state`. The same for `live/sources.rs`.
- `view/bar.rs`: both cases are now one color, so the `if` and its `bad` went. The count is empty while the Search text is not valid, so nothing looks different.
- Guard: `tests/views/no_ghost_words.rs`. Today's 9 exceptions are in its `MARKS`; a new one says `// ghost-ok: reason` on its line. It looks at one line at a time, so a color chosen on another line than its text is not seen. Its rule was checked by a script: no words left, no exception too many.

Still to run: `../../scripts/agent-cargo.sh cargo nextest run --test views no_ghost_words` from `crates/log_nsh`, and the screenshots.

**2026-12-25, after the merge of the four branches:** compiled, and the guard passes. Left: the screenshots.
