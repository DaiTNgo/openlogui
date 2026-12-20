# 03: A test for a Live batch that comes while a scan runs

Status: needs-triage

**Where:** `start`, `crates/log_nsh/src/search.rs` (`inflight`, `again`); tests in the same file.

**Problem:** the decision "a scan of the same Search over the same lineage is running: let it end, then append what came" lives inside the effect, tied to signals and a worker, so the 9 existing tests do not reach it. It was checked by reading only.

**What to build:** move the decision into a pure function (inputs: running scan's key, lineage and source; the new ones; `pending`; the length the last scan ended at and the Space's length), as `next_scan_step` is, and test it: same scan running → wait; other Search or lineage → restart; scan ended and Space grew → append from its length; ended and not grown → nothing.

- [ ] The four cases above pass.
- [ ] The effect calls the function; no behaviour change.
