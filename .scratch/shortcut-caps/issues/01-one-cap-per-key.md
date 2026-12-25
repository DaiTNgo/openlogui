# 01: A Shortcut is drawn with one cap per key

Status: done
Type: task
Blocked by: none

**Problem:** the Keymap page puts a whole Shortcut in one box (`key_cap(glyphs(sc))`, `settings/keymap_page.rs`), in small muted monospace: `⇧⌘F` reads as one word. VS Code's Keyboard Shortcuts, which the user knows and ADR-0053 follows, gives every key its own cap. Read in the code; not looked at in the app.

**What to build:**

- One kit part (`kit/shapes.rs`) that takes a stroke and draws one cap per key: `⇧` `⌘` `F`; off macOS `Ctrl` `Shift` `F`.
- A cap is at least as wide as it is high, its character centred, in the UI font (not monospace) and the normal text color. Its edge and ground stay as `key_cap` has them.
- Keys of one Shortcut are closer together than two Shortcuts of one Command (`⇧⌘P`  `F1`  `⌘K`), so they never read as one.
- In a cap, `⎋`, `⇥` and `↩` are written `Esc`, `Tab`, `Enter`. Arrows, `⌫` and the modifiers stay glyphs. Menus and tooltips do not change.
- The keys come from the stroke, not from splitting the label (`Ctrl+=` and a `+` key would break).
- Used where `key_cap` is today (Keymap, Go to Time in the View Bar, Compare's legend), in the Command Palette's rows (asked for by the user), and shown in the Widget Book.

**Not changed:**

- Modifier order stays `⌃⌥⇧⌘` (Apple HIG, the macOS menu bar). VS Code writes `⌃⇧⌥⌘`.
- Menus, tooltips and the quiet lists that use `key_hint` (Start page, Bookmarks) stay plain text.

**Watch out:**

- The accessible name and what tests read stay the whole Shortcut (`⇧⌘F`); tests read the text under `key-{id}-keys`.
- `KEYS_W` / `KEYS_STACKED_W` (`settings/page.rs`): the longest default Shortcut must fit the narrow page without breaking between its keys.
- Sizes are Tokens, in the kit (`docs/design-system.md`).
