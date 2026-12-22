# 06: Read errors and stale filters return partial results as if complete

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

- Read errors are swallowed in `log_core/src/index/file.rs`: `:469` and `:529` (`scan_raw`, `scan_selected_raw`: `let Ok(bytes) = … else { return }`), `:345` (`entries_in`), `:388` (`parse_uncached` → `unwrap_or_default`), `:411` (`raw_block` → 0), `:425` (`raw_lines`). `pattern/scan.rs:57` builds on `parse_uncached`.
  When a network drive or USB disk drops, or a file is truncated, Search, Patterns and Telemetry return part of the answer and the UI shows it as complete. The user is investigating an incident: a silently missing match is the worst failure for this app.
- `filter.rs:589-593`: `time_active = … && !stale`. While the index is stale (indexing, live growth) the Time Range is ignored and column ids fall back to text, with no signal to the caller.

## What to build

- The scan and read APIs return `Result`, or an outcome with `Partial { error }`; the job passes it up.
- Search, Patterns, Telemetry and Focus Tabs show "incomplete: <reason>" when it happens.
- Filter returns a `stale` flag, or evaluates the Time Range from `LineMeta` directly so it never needs to skip it.

- [ ] An I/O error during a scan is shown, not hidden
- [ ] The Time Range is applied, or the result says it is not yet
- [ ] Test with a `ByteSource` that fails mid-file
