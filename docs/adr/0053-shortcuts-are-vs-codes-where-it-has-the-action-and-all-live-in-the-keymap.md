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
- Off macOS, Ctrl+P and Ctrl+B are the app's (in a terminal, see the amendment below).

## Amendment 2026-12-25: which keys skip the shell

Off macOS the app's keys and a shell's are both Ctrl. An nsh `Terminal` binds Ctrl with every letter while it has the keyboard, so all of them went to the shell. **We follow VS Code here too**: a Shortcut is kept from the shell when its Command's action is in VS Code's default `terminal.integrated.commandsToSkipShell` **and** VS Code's key for it on Windows and Linux is Ctrl with one letter. Every other Ctrl+letter goes to the shell.

| Key | Command | VS Code's command | Where |
|---|---|---|---|
| Ctrl+P | Open Files… | `workbench.action.quickOpen` | Device Shell, Log Terminal |
| Ctrl+W | Close Tab | `workbench.action.terminal.killEditor` | Device Shell |
| Ctrl+J | Bottom View: Show / Hide | `workbench.action.togglePanel` | Log Terminal |
| Ctrl+F | Find in Log | `workbench.action.terminal.focusFind` | Log Terminal |

- **Ctrl+W depends on where the terminal is.** `killEditor` has its key only for a terminal in the editor area; `workbench.action.closeActiveEditor` is not on the list, so in VS Code's terminal panel Ctrl+W deletes a word. The Device Shell is what its tab shows, so it is the first; the Log Terminal floats over the log, so it is the second. (On Windows VS Code shows Ctrl+F4 first and has Ctrl+W as well.)
- **Ctrl+J and Ctrl+F stay with the Device Shell**: those Commands do nothing on a Device's tab, and a key that does nothing is better sent.
- **Not on VS Code's list, so the shell's**: Ctrl+B (`toggleSidebarVisibility`), Ctrl+G (`gotoLine`) and Ctrl+O (`files.openFile`), though the app has these actions. Nor Ctrl+K (here the Command Palette, whose key there is Ctrl+Shift+P) and Ctrl+I (the Inspector, which VS Code does not have). Ctrl+C, D, R, L, Z, A, E and U are no Command's default Shortcut.
- **The user's key counts, not the letter**: a Shortcut given to one of these four Commands skips the shell, and a default taken away goes to the shell again. A key that types a character is always typed.
- **macOS does not change**: the app's keys are ⌘ there and the shell's ⌃.
- The Bottom View Terminal is the app's own field, not an nsh `Terminal`: nothing changes there.

The choice is one function, `log_core::keymap::over_terminal`, with the platform as a parameter.

Source, read on 2026-12-25 at commit `f5b2b95f` of `microsoft/vscode`: `DEFAULT_COMMANDS_TO_SKIP_SHELL` in [terminal.ts](https://github.com/microsoft/vscode/blob/f5b2b95fc58245ca7c5f0b3f99eca15ae33e18fe/src/vs/workbench/contrib/terminal/common/terminal.ts), with `defaultTerminalFindCommandToSkipShell` in [terminal.find.ts](https://github.com/microsoft/vscode/blob/f5b2b95fc58245ca7c5f0b3f99eca15ae33e18fe/src/vs/workbench/contrib/terminalContrib/find/common/terminal.find.ts). The keys are in `quickAccessActions.ts`, `panelActions.ts`, `terminalActions.ts`, `terminal.find.contribution.ts`, `layoutActions.ts`, `gotoLineQuickAccess.ts` and `workspaceActions.ts` of the same commit.
