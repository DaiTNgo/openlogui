# 02: Opening a Log Space cannot be cancelled and shows nothing until done

**Type:** task

**Status:** (a) cancel and (b) progress: code done worktree-agent-a4066211869de2f43, tests not run; (c) rows before the end: not started, see "What (c) needs"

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

## Done

**(a) Cancel.** `IndexOptions::cancel` is looked at before each block is read and before each is parsed. `IndexedFile::index_now` fails when it was set (it used to give the lines read till then as the file), so `index_cache` writes nothing, and `Space::open_in_with_progress_ordered` gives `ErrorKind::Interrupted`. Unpacking an Archive shares the flag (`files::archives::Progress::cancel`).

`log_nsh/src/spaces/reads.rs` keeps the reads of Static Log Spaces under way and stops one when:

- its tab closes (a read again of a Log Space: its last tab), or its Log Space is removed;
- a read like it takes its place: the same Log Space opened or read again, or another Log Space opened while the first keeps its tab (which stays a Dormant Tab).

A read that brings a change the entry does not keep yet (files added, a new name) is never stopped: the change would be lost. An agent's read stops only with its Log Space.

Not stopped: the merge once every file is indexed (09), a file Shown Alone read by itself (`Space::alone`), and a read whose tab is still open when a tab that is read already is chosen.

**(b) Progress.** The tab being read has the loading bar (`kit::live_loading_bar`) along its bottom edge, from the bytes indexed (`IndexOptions::progress`). The bar under the whole tab strip is left for a read that has no tab yet. The `Progress` channel nobody read is gone: the byte counter was the real progress already.

Tests: `log_core` `index::indexing::tests::a_cancelled_indexing_stops_within_a_block_and_gives_no_file`, `index_cache::tests::a_read_that_was_stopped_gives_no_file_and_writes_no_cache`, `space::tests::an_open_that_was_stopped_is_no_log_space`; `log_nsh` `spaces::reads::tests`, `--test views stopped_reads`.

## What (c) needs

Not done: a `Space` is whole by contract, and everything that takes one believes it. Handing out a partial one would let these work on part of the lines as if it were all of them:

- `SpaceEntry::read_from` and the kept Bookmarks (`marks/kept.rs`), which look for their lines once and count one not found as gone; the entry is then saved;
- Filter, Search, Patterns, Scope counts and the LEVEL counts, which would say "no match" of lines not read;
- the Main View's row numbers and place, which move each time a file's earlier lines come in;
- an agent (MCP), which reads the rows and is told nothing is missing.

So, in this order:

1. **A state "still reading" on the Log Space**, not a `Space` that looks whole: who shows it says so, Filter and Search say their result is of what is read so far, and saving, Bookmarks and agents wait for the end.
2. **Indexed lines shared while they are built.** `index_now` keeps its `Indexed` to itself and gives a file at the end. The builder of the rows needs the `Indexed` from the start (07 decides who owns it).
3. **A `Merger` that lives across steps.** Both callers make one, pass `done: true` and drop it. It must be kept, with the locks taken for a short time only (09), or Indexing waits for the merge.
4. **All files indexed together, or little is won.** They are indexed one after another, and in Time order no row can come out until every file has given a line or ended: the last file holds back the first. (In File order the first file's rows could come at once.) Files with no timestamp come last whatever is read.
5. **Rows that keep their place**, as a Live batch does: rows only added at the end keep the lineage (`Space::appended_in`); the final build must give the same rows, or the view, the selection and the line at the top must be moved as `format_switch::take_in` does.

A single file read alone already grows step by step (`Space::alone_stepwise`): the same for a Log Space of one file is the small first step, and needs only 1 and 2.
