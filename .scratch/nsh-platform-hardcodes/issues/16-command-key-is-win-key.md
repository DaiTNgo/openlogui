# 16: A Terminal Command's ⌘ key becomes the Win key on Windows

Status: resolved (unit tests pass, not run on Windows)
Priority: medium

**Problem:** `commands/model.rs` `to_stroke` turns `⌘1` into `cmd+1`, and `cmd+1` as written stays so. nsh reads `cmd` as the Win key off macOS; only `mod` is ⌘ or Ctrl. The app's Keymap reads `cmd` as Ctrl off macOS. So a `commands.toml` shared by a project, written on a Mac, binds Win+1 on Windows, which Windows keeps for the taskbar: the key does nothing in the app.

**What to build:** `⌘`, `cmd`, `command`, `super` and `mod` in a command's key mean `mod`, as in the Keymap. The file is not rewritten.

- [x] `⌘1` and `cmd+1` run on ⌘1 on macOS and Ctrl+1 elsewhere, and the label says so
- [x] `⌃1` stays ⌃1 on macOS and Ctrl+1 elsewhere; a file with both `⌘1` and `⌃1` is reported off macOS, not silently one of them
- [x] Unit tests for both platforms

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `⌘`, `cmd`, `command`, `super` are read as `mod`; two commands that become one key are said with the Set's other errors (`key_clashes`). Unit tests take the platform as a parameter; nothing was run on Windows.
