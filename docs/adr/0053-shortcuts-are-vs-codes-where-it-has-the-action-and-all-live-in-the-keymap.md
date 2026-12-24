# 0053. Shortcuts Are VS Code's Where It Has The Action, And All Live In The Keymap

## Context

The app's users work in VS Code. Several shortcuts did something else here than there, or nothing: ⌘P and ⌘B were on the Keymap page without a Command behind them, ⌃Tab did not exist, ⌘W on Settings closed the log under it. Many working shortcuts were written in the code and so were missing from the Keymap page, and tooltips named keys the user had changed.

## Decision

- **Same action, same key as VS Code.** Command Palette ⇧⌘P and F1, Open ⌘O and ⌘P, left sidebar ⌘B, right sidebar ⌥⌘B, Log Spaces ⇧⌘E (its Explorer), Bottom View ⌘J, Terminal ⌃`, Close Tab ⌘W, next and previous tab ⌃Tab, tab by number ⌘1–⌘9 (9 is the last), Next Error F8, Go to Time ⌃G (its Go to Line), Find ⌘F, Next Match F3 and ⌘G, Regex ⌥⌘R, text size ⌘= ⌘- ⌘0.
- **⌘K still opens the Command Palette**, for those who know it. The letters of the Main View (M, H, B, U, W, R) stay.
- **The Keymap is the only place** a Command's default Shortcut is written. The key binding, the palette, the tooltips and the Keymap page all read it. Every Command of the Keymap has one in the palette; a test holds that. Terminal Commands keep their key in `commands.toml`.
- **All Shortcuts of a Command work**, the first is the one shown.
- **Each system keeps its own keys** (`mod` is ⌘ or Ctrl). Off macOS: tabs are Alt+1–9 and Ctrl+PageUp/PageDown, and Ctrl+G is Go to Time only, so Next Match is F3 alone.
- **A page in front takes the keys.** While Settings or another page covers the log, a Shortcut that acts on the log does nothing, and ⌘W closes the page.

## Consequences

- No two-stroke Shortcuts (⌘K ⌘S): NSH binds one stroke. Keymap, Devices and Commands have no default Shortcut and are run from the Command Palette.
- ⌘E and ⇧⌘E no longer jump between errors. A Shortcut the user set in `keymap.json` stays as it is.
- Off macOS, Ctrl+P and Ctrl+B are the app's.
