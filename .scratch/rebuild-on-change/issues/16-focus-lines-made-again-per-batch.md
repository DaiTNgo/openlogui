# 16: The Focus's lines are made again from all passing rows on every batch

Status: done (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`)

Found by reading the code (2026-12-23). 07 made the *test* of the Filter cost the batch; what the Focus Tab does with the result still costs every passing row.

- `list_lines` (`focus/tabs.rs`) reads `file`, `found` and `passing`. Per batch these are set at different moments (the build, then the pass, then Search twice: the compiled Search and its rows), so it starts up to four times, each run a whole `RowSet::to_vec` or `intersect`, then `with_traces` over the result (8 bytes a row, on a worker).
- A run is not stopped by a newer one: only its result is dropped (`list_seq`), so the work is done anyway.
- `publish_listed` compares the whole old and new lists on the UI thread.
- It runs with the Focus Tab out of sight or the Bottom View closed.
- Find in the Focus (`find_hits`) scans the text of **all** listed lines again whenever a line is listed, after a 100 ms pause. If lines are listed faster than pause + scan, its hits would never be written (from reading only, not seen).

**Do:** one run per build (wait for the pass of this build), stop the older run, add only rows after the last listed one when the lineage and inputs hold (`filter/worked.rs`; a stack trace cut between batches must go on), scan only new listed lines for Find as Search does, and do nothing while no Focus Tab is in sight.

**Done when:** N batches give the same lines and hits as one full run, and a count of listed rows worked per batch does not grow with the rows that pass.

## Comments

2026-12-23, branch `claude/rebuild-16-focus-1842dc`. Written, **not compiled, not tested**.

Done (`focus/tabs.rs`):
- `list_lines`: signals written together start one run, which reads its inputs when it starts. A newer run stops the older one (flag looked at in `with_traces`, every 1024 rows) only when the Log Space's key or lineage, the Search text or the Filter / Time Range changed; else it waits and runs again after it, so a fast stream cannot stop every run.
- After a lineage change of the same Log Space it waits for the pass of this build (`pass_seq`). It does not wait for Search (a fast stream could keep it pending for ever), so a Search can cost two full runs after such a change.
- `list_step`: builds on the run before while the base set (Search ∩ Filter) only grew past its last row: it works the last trace and the new rows. The test is on the sets themselves, not on the typed inputs, so a relative Time Range that drops old rows works everything again. Comparing with the old list is on the worker.
- Find: `Listed::chain` says the lines only grew; the same Find scans only the new ones and adds the hits. A scan under way goes on. An append does not show "Searching…".
- Runs only for the shown View, with the Focus group in sight **or the Find field holding text** (Focus Find: Next / Previous work with the group hidden).

Readers while hidden (they work the lines out themselves over all rows): Copy All Lines, Export Lines…, Bookmark All Lines (`shown_now`, on the UI thread, which reads those lines anyway); MCP `read_rows` with `focus_tab` (`mcp/rows.rs`, off the UI thread); `view_testing::seen`. So MCP reads of an Agent Tab not on screen now cost a `with_traces` over all its rows per call. The tab menu's Bookmark all lines / Export lines wait 300 ms when the group was hidden.

Touched outside `focus/`: `view/tab_view.rs` (1 line, four `FocusView` fields), `mcp/rows.rs`, `mcp/view_testing.rs`.

Left:
- Compile; run `--lib list_tests find_tests`, and the tests `focus_pane`, `bottom_view`, `agent_tab_views` (nextest).
- Measure with `../rate_cost_probe.rs` (Search `api`, ~102k rows, 1,000 lines/s) against 443-489 ms CPU per second; then close or keep 19.
- Still per batch, in all rows but cheap: the set intersection (only with both Search and Filter), and copying the listed rows into the new list on the worker (also Find's hits when a batch adds some).
- Not covered by a test: the run scheduling (stop / wait / gate) and Find's effect.
- Not handled: the lines of a Live trim still cost all rows (ticket 13).
