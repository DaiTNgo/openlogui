# 12: Shortcut labels from `Keystroke::label`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

log_core keymap.rs:221 has its own `Shortcut` parser (`cmd-shift-f`); palette_ui.rs:735 `stroke_of` converts to nsh `mod+…`, and `palette_keys` then parses again with `Keystroke::parse_with`. Labels are drawn by hand: palette_ui.rs:752-846 (`Mod`, `mods_label`, `key_name`, `shortcut_label`, `stroke_label`, `key_label`), 71 call sites; settings.rs:758 `shortcut_of` builds from `KeyEvent` by hand.

nsh-core keymap.rs: `Keystroke::parse` :441, `parse_with` :448, `label(os, apple)` :654, `pressed` :642.

**Owner decides** (see per-OS conventions decision 2026-12-18): nsh labels differ — order ⌃⌥⇧⌘ vs our ⌘ first, Enter ↩ vs ↵, Esc ⎋ vs "Esc", off-Mac `mod` = Win/Super unless `pressed(true)`. Either take nsh's labels (they are each OS's convention) or keep ours and record why. `keymap.json` keeps `cmd-` text (shared with log_gpui).

- [x] Decision; if adopted, one label path from `Keystroke`, the hand label code deleted

## Decision (2026-12-20, owner: follow the widely adopted standard)

Take nsh's labels: `Keystroke::label` follows Apple HIG (modifier order ⌃⌥⇧⌘, ↩ Return, ⎋ Esc, ⇥, ⌫) and the Windows/Linux convention (`Ctrl+Alt+Shift+K`, Enter, Esc). On Windows/Linux call `.pressed(true)` first so `mod` shows Ctrl, not Win/Super. This is each OS's own convention, so it matches the 2026-12-18 per-OS decision; today's ⌘-first order and ↵ are the mismatch.

- Delete `Mod`, `mods_label`, `key_name`, `shortcut_label`, `stroke_label`, `key_label` (palette_ui.rs:752-846); one `kit::shortcut_label(stroke)` = `Keystroke::parse_with(..)?.pressed(!apple).label(os, apple)`.
- Parse once: convert log_core `Shortcut` to nsh text at load (`stroke_of`), keep `keymap.json`'s `cmd-` text on disk (log_core is shared).
- `settings.rs:758 shortcut_of` builds from `Keystroke::pressed`/KeyEvent through nsh, not by hand.
- Tests that assert label text are updated to the new order.

Type is now AFK.

## Acceptance

- [x] `Mod`, `mods_label`, `key_name`, `shortcut_label`, `stroke_label` deleted from palette_ui.rs; one `kit::shortcut_label(stroke, platform)` = `Keystroke::parse_with(..)` + `.pressed(!apple).label(os, apple)`; `palette_ui::key_label` is its current-platform wrapper (kept so the 71 call sites stay).
- [x] `stroke_of` writes the plus key as `plus` (nsh rejects `mod++`); `keymap.json` untouched.
- [x] `settings::glyphs` = `stroke_of` + `kit::shortcut_label`; `view_bar::shift_enter` and `marks.rs` use it.
- [x] Tests in palette_ui.rs and marks.rs updated to the new order (⇧⌘H, ⌥⌘1, ⇧↩, ⎋), written, not run.
- [ ] Run `cargo test` of palette_ui, marks and the `tests/` that show shortcut text.

## Comments

- `settings.rs shortcut_of` (KeyEvent → log_core `Shortcut`) is left: nsh-core 0.10.1 has no `KeyEvent` → `Keystroke` conversion, and the Keymap's model is log_core's `Shortcut` (shared with log_gpui). Only its label goes through nsh now.
- Hand-drawn Enter hints `hint("↵", …)` (palette_ui, font_ui, theme_ui, view_bar button) are not shortcut labels; left as is (HIG would be ↩).
- Needs a test run: nsh `Keystroke::parse` may reject a stroke the old parser took (falls back to showing the text as written).
