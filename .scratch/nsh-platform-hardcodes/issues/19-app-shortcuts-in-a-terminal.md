# 19: Off macOS the app's Ctrl shortcuts do nothing while a terminal has the keyboard

Status: needs-info
Priority: medium

**Problem:** nsh's `Terminal` takes Ctrl+A…Z (not Ctrl+Q) while it has the keyboard, and the newest binding wins (`nsh-base` `term/keys.rs`, `bind_keys`). On macOS the app's keys are ⌘, so ⌘J, ⌘B, ⌘W, ⌘F, ⌘P, ⌘K and ⌘I work from inside a Device's Shell or the Log Terminal. On Windows the same Commands are Ctrl+J, B, W, F, P, K and I, and go to the shell. Ctrl+Shift+…, Ctrl+Alt+…, F-keys and Ctrl+` still reach the app.

Some must stay with the shell: Ctrl+C, D, R, Z, L, A, E, U.

**To decide:** VS Code, which ADR-0053 follows, has a list of commands that skip the shell (`terminal.integrated.commandsToSkipShell`). Proposal: check its Windows defaults and use the ones this app has too; everything else stays with the shell. The price: those keys no longer reach the program (Ctrl+W deletes a word in bash, Ctrl+B is tmux's).

- [ ] The list is decided and written in ADR-0053
- [ ] Those keys run the app's Command from a terminal off macOS; macOS unchanged

Found by reading the source on 2026-12-25; not reproduced on Windows.
