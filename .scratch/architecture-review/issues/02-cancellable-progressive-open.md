# 02: Opening a Log Space cannot be cancelled and shows nothing until done

**Type:** task

**Status:** needs-triage

**Blocked by:** None. Touches the same code as 07 and 09; do 07's design note first if both are picked up together.

## Problem

- `index/indexing.rs:469 run(.., cancel, tx)` has one caller, `index_all_utf16` (`:162-169`), which passes `&AtomicBool::new(false)` and a channel whose receiver `_rx` nobody reads. `IndexOptions` (`:45-62`) has no cancel. `IndexedFile::index_now` (`index/file.rs:189`) is the entry point.
- `log_nsh/src/space.rs:519-534` indexes the files of a Space one after another; nothing shows until all are done.
- `view_rows::Merger` (`view_rows.rs:140-147`) is built to advance as files finish, but both callers pass `done: true` after full indexing (`space_view.rs:535`, `:618`).

Closing the tab or changing the Scope during a multi-GB open keeps every core busy until the end. The `Progress` and `Outcome::Cancelled` code paths are dead.

## What to build

- `cancel: Arc<AtomicBool>` in `IndexOptions`; Indexing runs on a handle that cancels when dropped (as `pattern::scan` already does).
- Read the progress channel: the tab shows progress, and the first rows as soon as the first blocks land (`Indexed` already shares each block).
- Feed `Merger` as files finish instead of after all of them.

- [ ] Closing a tab during indexing stops the workers within one block
- [ ] A Space shows rows before every file is indexed
- [ ] Progress is shown from the real channel
