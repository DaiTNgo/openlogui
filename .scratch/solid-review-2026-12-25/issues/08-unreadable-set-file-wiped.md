# 08: A Set file that cannot be read is overwritten or deleted

**Type:** task (bug, data loss)

**Status:** done, tests pass, on `claude/solid-review-bugs`, not merged

**Blocked by:** None. Same kind as `architecture-review/04`, other files.

## Problem

`commands.toml` and the files in `command-sets/` are written by hand as well as by the app. When one exists but cannot be read (not UTF-8, as an editor on Windows may save it; no permission; held by another program), the app takes it for an empty file:

- `read_doc` (`log_nsh/src/commands/store.rs:33`) and `add` (`:116`) use `read_to_string(f).unwrap_or_default()`. `put` then writes a file with only the new command: **every other command is gone**.
- `write_once` (`commands/android.rs:39`) does the same when an ADB Device is saved, with no action of the user on Commands and no Undo.
- `snapshot` (`commands/actions.rs:57`) keeps an unreadable file as `None`, which `restore` (`:62`) reads as "there was no file" and **deletes it**. So Undo, or a change that failed, removes the user's file.
- `model::load` reads such a file as an empty Set and says nothing, so the user sees no commands and may well add one.

A file that reads but is not valid TOML is refused, which is right. Found by reading; not reproduced.

## What to build

- One read in `store.rs`: `Ok(None)` only for `NotFound`, `Err` for any other failure. `read_doc`, `add`, `write_once`, `snapshot` and `load` use it.
- A change on a file that cannot be read is refused before anything is written, with the reason where the user acted (ADR-0054).
- `snapshot` failing stops the change: without it there is no Undo.
- `load` adds the reason to `errors`, as for bad TOML.

- [x] Tests with a file of invalid UTF-8: add, edit, remove, saving an ADB Device, and Undo leave its bytes as they were
- [x] The Commands dock says why the Set is empty

## Done

`store::read_text` is the one read; only a missing file is empty. A change, Undo, and the Android commands leave a file that cannot be read as it is and say why (the Android ones in the log, tried again at the next start). Copy as text no longer puts an empty text on the clipboard for such a file. A Set whose file cannot be read cannot be deleted in the app either: Undo could not bring it back.
