# 19: Off macOS the app's Ctrl shortcuts do nothing while a terminal has the keyboard

Status: resolved (tests pass on macOS, not run on Windows)
Priority: medium

**Problem:** nsh's `Terminal` takes Ctrl+A…Z (not Ctrl+Q) while it has the keyboard, and the newest binding wins (`nsh-base` `term/keys.rs`, `bind_keys`). On macOS the app's keys are ⌘, so ⌘J, ⌘B, ⌘W, ⌘F, ⌘P, ⌘K and ⌘I work from inside a Device's Shell or the Log Terminal. On Windows the same Commands are Ctrl+J, B, W, F, P, K and I, and go to the shell. Ctrl+Shift+…, Ctrl+Alt+…, F-keys and Ctrl+` still reach the app.

Some must stay with the shell: Ctrl+C, D, R, Z, L, A, E, U.

**To decide:** VS Code, which ADR-0053 follows, has a list of commands that skip the shell (`terminal.integrated.commandsToSkipShell`). Proposal: check its Windows defaults and use the ones this app has too; everything else stays with the shell. The price: those keys no longer reach the program (Ctrl+W deletes a word in bash, Ctrl+B is tmux's).

- [x] The list is decided and written in ADR-0053
- [ ] Those keys run the app's Command from a terminal off macOS; macOS unchanged

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Decided 2026-12-25 (ADR-0053, amendment):** VS Code's default list, read in its source. Ctrl+P skips the shell in the Device Shell and the Log Terminal, Ctrl+W in the Device Shell only (`killEditor` is for a terminal in the editor area), Ctrl+J and Ctrl+F in the Log Terminal only (on a Device's tab those Commands do nothing). Ctrl+B, K, I, G and O are not on VS Code's list with a Ctrl+letter key, so they stay with the shell.

**Written 2026-12-25:** `log_core::keymap::over_terminal` chooses (unit tests take the platform as a parameter); `palette/keys.rs` binds them over the terminal that has the keyboard (`Palette::watch_terminal`). Headless tests with Windows keys: `device_shell_keys`, `terminal_log_space_keys`. Not run on Windows: the second box needs that.

**Seen on the way, not changed:** nsh 0.11.0's `Terminal` also binds F1–F12 (not F11 off macOS), Ctrl+PageUp / PageDown and Alt+letter, so contrary to what is said above F1, F3, F5, F8 and Ctrl+PageUp / PageDown go to the shell too (read in the source). VS Code's list has the commands of some of them.

**Changed 2026-12-25 by the user:** Ctrl+W goes to the Device Shell again (it deletes a word; closing the tab would end the session). Ctrl+P, J and F stay as decided. ADR-0053 says why it differs from VS Code.
