# 13: count gives the numbers of a field (p95 and the like)

**Type:** HITL (is it wanted?). **Status:** needs-triage. **Blocked by:** 04 (shows whether agents need it).

`count` only counts rows. "How slow is /v1/checkout, and since when?" needs every row read, or `awk`, which an agent with no shell does not have.

## Suggested

- `count` takes `stats`: the name of one field. Each group then also gives min, p50, p95 and max of it, with how many rows had a number.
- It goes with `by`, so p95 a minute or by module is one call.
- The field is a Detected Field or one named by the template. A number inside free text (`in 80ms`) needs a template that names it.
- A unit after the number: `80ms` and `1.2s` in one field must not be mixed as 80 and 1.2. `log_core/src/duration_fmt.rs` and `units.rs` are the places to look first.
- Rows without a number are counted and said, never taken as 0.

## To decide

- [ ] Is it wanted, or is `grep`/`awk` enough for this?
- [ ] An argument of `count` (cheaper in fixed text) or a tool of its own. Suggested: the argument.
- [ ] Exact percentiles, or estimated ones above some number of rows (and said so).
