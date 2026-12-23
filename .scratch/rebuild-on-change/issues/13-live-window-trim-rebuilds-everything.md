# 13: A Live Window trim reads the whole file again and makes everything from scratch

Status: steps a (Line Index keeps its lines) and b (trim's flush out of the lock) done; related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23. Step c (the answer "shifted") is designed below, not written: a build after a trim takes about 28 ms off the UI thread, so it can wait; numbers in `../PRD.md`

Found by reading the code (2026-12-23). 01–10 made a batch that only *appends* cheap; a trim is the case they all fall back from, and a fast Log Space trims for as long as it runs.

**Measured** (2026-12-23, `../rate_cost_probe.rs`, two files, Live Window 50,000 each, Received): 0.1-0.2 builds a second are from scratch, about 30 ms each at 100k rows, against 0.6 ms for an appending one. That time is the build alone, on the worker: indexing the file again in `pump` and what follows on the UI thread are not in it.

**When:** `LiveFile::keep_window` (`live/held/file.rs`) trims when a file holds more than 110 % of its Live Window, so once per `window / 10` new lines of that file. With the default 100,000 and 1,000 lines/s to one file: every 10 s. Each file trims on its own, so ten files at 100 lines/s each still trim about every 10 s in all. A smaller Live Window trims more often (10,000 lines: every second).

**What one trim costs:**
- `drop_oldest` → `set(Change::DropTop)` → `Self::index(self.text.source(), ..)`: the Line Index of every line still held is built again, inside `LiveSpace::pump`, so with the Log Space's lock held.
- `record` runs `arrived.retain` over every line of the Log Space.
- `rebuild = true` → `Plan::build` from scratch: rows, Filter index, levels, stats.
- A new lineage. So the Filter tests all rows, the Highlight Rules paint all rows, both ruler lanes count again, Search scans from row 0 after its 100 ms pause (`search/actions.rs`), the Focus's lines and its Find are worked out again, and the row cache is emptied.
- On the UI thread, scrolled up: `keep_place` → `rows_now` walks the rows with a hash lookup each.

**Seen as:** a hitch at a steady beat, not a constant slowness.

`.scratch/performance/issues/04-trim-without-rebuild.md` solved this for the old `log_gpui` app only (`FilterIndex::drop_rows`); log_nsh never got it.

**Do:**
1. Drop lines from the front of the Line Index instead of indexing again.
2. Give a build that only lost rows at known places the answer "shifted" beside "grown" and "again" (`filter/worked.rs`), so the passing rows, paints and Matches are cut and renumbered, not worked out again. With one file the lost rows are the first `k`; with several they are spread among the others.
3. A stopgap if 2 is large: more slack than 10 % makes trims rarer (each costs the same), for more memory.

**Done when:** in a probe that streams past the Live Window, a trimming batch costs near an appending one; rows, Filter, paints and Matches equal a build from scratch after each trim.

## Comments

**2026-12-23, branch `claude/rebuild-13-trim-33365d`. Written only: nothing was compiled, tested or measured (parallel-session rule).** `scripts/check_layout.sh` passes.

### Done

**a. The Line Index loses its first lines** (`index/file.rs` `leaving` / `without_first`, `filter_index.rs` `drop_front` / `retime` / `compact`; used by `LiveFile::set` for `DropTop`). The lengths, the metadata and the columns are cut; only the lines that go are read again (for their values), and the two that hold the earliest and latest time.

The file is still indexed whole when: the first line kept is a Continuation Line (its own level and values were never read as a line's own), the Scope left gaps in the source, or the source is not exactly the lines the index keeps (lines appended and not yet indexed).

Differences from a build from scratch, all until the file is read again:
- the widest value of a column (Auto-fit) does not shrink;
- a column that overflowed (more than 1,000 values) stays so;
- the fields keep the order they were first seen in, even when the line that made that order left.

**b. A trim writes `meta.json` out of the lock** (`remote/cache.rs` `drop_top_later`). The trim changes `meta` in memory; the pump's `take_checkpoint_saves` hands it out at once, flushed, and writes it after the lock is let go (no change in `pump.rs`). The files the trim left are removed by a later pump, only once a flushed `meta.json` without them is on disk. While files wait, every save handed out is flushed. A stop before the save: the old `meta.json` with all its files, so lines that left the window come back; none is lost or read twice. A trim that empties no segment does not flush: it is saved with the next checkpoint.

Still with the lock held in a trim: reading the segment that is cut in two (to find where the kept lines start), and the reading of the lines that go (a). Other changes of what is held (new Generation, prepend, Clear) still flush with the lock held.

**Tests written:** `live_space/tests.rs` `a_trimmed_line_index_builds_what_one_from_scratch_builds` (random batches; one and two files; memory and Remote Cache; Received, Time, File), `index/file.rs` `an_index_without_its_first_lines_is_an_index_of_the_rest`, `tests/remote_cache_test.rs` `a_trim_stopped_between_its_steps_loses_or_repeats_no_line`. Paints and Matches are not compared: a trim still gives a new lineage, so they are worked out again as before.

**To check:** `cargo test --lib live_space::`, `cargo test --lib index::file::`, `cargo test --lib filter_index`, `cargo test --test remote_cache_test` (in `log_core`).

**To measure** (`../rate_cost_probe.rs`, two files past their Live Window): time in `pump` on a trimming tick against an appending one; no flush under the lock; `settle_reads` never waits.

### Left: c, the answer "shifted" (design)

Not written: it changes what a build answers in `log_core` and three per-row structures at once, and a wrong renumbering shows wrong rows with no error. It wants its own change with the tests run. After a and b, what a trim still costs is: the build from scratch (worker, about 30 ms at 100k rows), then, off the UI thread, the Filter over all rows, all paints, Search from row 0 after 100 ms, and on the UI thread the row cache and `keep_place`.

1. **`log_core/live_space`: tell a trim apart.** A trim sets `trimmed`, not `rebuild`. `Plan` keeps the last build (`base`) when the only other change is new lines. The build stays from scratch.
2. **After that build, find the shift** (`Plan::build`): walk the base's rows by `row_key`; a row whose place is below its file's `first` went (collect it, ascending); the others must be the new build's rows `0..m` in the same order. Give up (no shift) otherwise, and when the first line kept of a cut file is a Continuation Line or has no time of its own (those rows change parent, level or time). With one file in Received the rows gone are `0..k`; with several they are spread. In Time and File order a late line can break the order: then no shift.
3. **`Space`** keeps `shift: Option<(u64 /* old lineage */, Arc<RowSet> /* old rows gone */, usize /* m */)>` and answers it only to `rows_shifted_from(lineage)`. `rows_shared_with` stays None for it, so a reader that does not ask starts over: the safe default.
4. **`Shift::cut(&RowSet) -> RowSet`** (drop the gone, subtract from each the number gone below it) and `Shift::cut_vec` for the paints. Test both against a plain model.
5. **Readers:** `filter/worked.rs` gets `Answer::Shifted`; `view/filter_run.rs` cuts the passing rows and tests from `m` (a relative Time Range still tests all, as now); `highlight/grow.rs` cuts the paints and paints from `m`, with a new `base`; `search/actions.rs` cuts `last_done` and scans from `m`, and cuts a scan under way before it shows (a second trim while it runs: start over); `view/grid/cache.rs` may simply empty; `live/pump.rs` `keep_place` can subtract instead of looking rows up. The ruler lanes, the Focus and `live/anchors.rs` keep starting over until they ask.
6. **Tests:** after each trim, passing rows, paints and Matches cut by the shift, plus the rows from `m` worked out, equal those worked out from scratch; random batches, one and several files, the three Row Orders, Continuation Lines at the cut.

Later, if the 30 ms build still shows: cut the last build (`Space::dropped`) instead of building again.
