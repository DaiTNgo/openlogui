# 16: The Focus's lines are made again from all passing rows on every batch

Status: needs-triage

Found by reading the code (2026-12-23). 07 made the *test* of the Filter cost the batch; what the Focus Tab does with the result still costs every passing row.

- `list_lines` (`focus/tabs.rs`) reads `file`, `found` and `passing`. Per batch these are set at different moments (the build, then the pass, then Search twice: the compiled Search and its rows), so it starts up to four times, each run a whole `RowSet::to_vec` or `intersect`, then `with_traces` over the result (8 bytes a row, on a worker).
- A run is not stopped by a newer one: only its result is dropped (`list_seq`), so the work is done anyway.
- `publish_listed` compares the whole old and new lists on the UI thread.
- It runs with the Focus Tab out of sight or the Bottom View closed.
- Find in the Focus (`find_hits`) scans the text of **all** listed lines again whenever a line is listed, after a 100 ms pause. If lines are listed faster than pause + scan, its hits would never be written (from reading only, not seen).

**Do:** one run per build (wait for the pass of this build), stop the older run, add only rows after the last listed one when the lineage and inputs hold (`filter/worked.rs`; a stack trace cut between batches must go on), scan only new listed lines for Find as Search does, and do nothing while no Focus Tab is in sight.

**Done when:** N batches give the same lines and hits as one full run, and a count of listed rows worked per batch does not grow with the rows that pass.
