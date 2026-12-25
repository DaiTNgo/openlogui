# 0053. Shortcuts Are VS Code's Where It Has The Action, And All Live In The Keymap

## Context

The app's users work in VS Code. Several shortcuts did something else here than there, or nothing: ⌘P and ⌘B were on the Keymap page without a Command behind them, ⌃Tab did not exist, ⌘W on Settings closed the log under it. Many working shortcuts were written in the code and so were missing from the Keymap page, and tooltips named keys the user had changed.

## Decision

- **Same action, same key as VS Code.** Command Palette ⇧⌘P and F1, Open ⌘O and ⌘P, left sidebar ⌘B, right sidebar ⌥⌘B, Log Spaces ⇧⌘E (its Explorer), Bottom View ⌘J, Terminal ⌃`, Close Tab ⌘W, next and previous tab ⌃Tab, tab by number ⌘1–⌘9 (9 is the last), Next Error F8, Go to Time ⌃G (its Go to Line), Find ⌘F, Focus Find ⇧⌘F (its Find in Files: a list of what was found), Next Match F3 and ⌘G, Pause / Resume of a Live log F5 (its Continue), Regex ⌥⌘R, text size ⌘= ⌘- ⌘0.
- **⌘F and ⇧⌘F take the text selected in a line**, and ⌘G goes through the field used last, Search or Focus Find.
- **⌘K still opens the Command Palette**, for those who know it.
- **Single letters are only for what VS Code does not have**, under the left hand while the right one has the mouse: E, W, R and V jump (⇧ goes back), Q is the Inspector, B adds a Bookmark. M, H and U stay. A letter for a sidebar or Search was turned down: VS Code's own key is known already.
- **The Keymap is the only place** a Command's default Shortcut is written. The key binding, the palette, the tooltips, the Keymap page and the macOS menu bar all read it. Every Command of the Keymap has one in the palette; a test holds that. Terminal Commands keep their key in `commands.toml`.
- **All Shortcuts of a Command work**, the first is the one shown.
- **Each system keeps its own keys** (`mod` is ⌘ or Ctrl). Off macOS: tabs are Alt+1–9 and Ctrl+PageUp/PageDown, and Ctrl+G is Go to Time only, so Next Match is F3 alone.
- **A page in front takes the keys.** While Settings or another page covers the log, a Shortcut that acts on the log does nothing, and ⌘W closes the page.

## Consequences

- No two-stroke Shortcuts (⌘K ⌘S): NSH binds one stroke. Keymap, Devices and Commands have no default Shortcut and are run from the Command Palette.
- A New Focus Tab has no default Shortcut: + and the Command Palette make one.
- ⌘E and ⇧⌘E no longer jump between errors. A Shortcut the user set in `keymap.json` stays as it is.
- Off macOS, Ctrl+P and Ctrl+B are the app's.
