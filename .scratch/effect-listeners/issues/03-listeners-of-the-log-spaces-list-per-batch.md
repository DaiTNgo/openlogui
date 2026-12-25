# 03: Seven listeners of the Log Spaces list run on every Live batch

Status: wontfix (point 2, by measure); point 1 can go with any change to `right_dock.rs`

**Blocked by:** none

## What happens

`put_loaded` (`spaces/show.rs:136`) changes one entry's `loaded` through `update_entries`, and `Signal::update` always notifies. So every reader of `w.spaces` wakes with each batch, for something almost none of them reads:

| Where | Work per batch |
|---|---|
| `shell/right_dock.rs:165` Scope counts (panel open) | `w.spaces.get()` clones the whole list (views, Bookmarks, Highlights, sources) only to subscribe |
| `spaces/highlights.rs:82` | clones the Highlight state of every Log Space, compares it |
| `highlight/of_view.rs:42` | clones the shown one's Highlight state, makes its rules, compares them |
| `files/index_cache.rs:15` | a `String` for the path of every file of every open Log Space |
| `live/lifecycle.rs:367` `tell_devices` | the Devices of every Live file, sorted, then two signals |
| `shell/start_spaces.rs:71` | compares every saved field of every entry |
| `marks/kept.rs` `sync_inputs` | clones the sources of every Static entry |

Also woken, too small to move: `shell/title.rs:226` and `:230` (one name each, new), the names of the tab bar, and `palette/places.rs:53` (new; only while the palette is open with something typed: Recent × Log Spaces).

None is heavy alone. Together they grow with Log Spaces × files × Bookmarks, not with the batch. Measured below: small.

## Measured

2026-12-25, this Mac, dev build of the tests, `tests/perf/effect_cost.rs`: all seven together, per batch, **0.03 ms with 1 Log Space and 0.055 ms with 20** (the Scope panel open). That is under the 0.2 ms set below, so only point 1 is worth doing. The 19 others had one file each and no Bookmarks or Highlights of their own; many of those would cost more.

## What to build

1. Now, on its own: `right_dock.rs:165` uses `with(|_| ())` in place of `get()`, for `w.file` too.
2. A counter `w.sp.entries_rev`, raised by `update_entries` and `set_entries`, and not by a `put_loaded` that changed only `loaded` of an entry already there (same name, names, format, Scope and Highlights). Listeners that read no line follow it in place of `w.spaces`: all of the above except the Scope counts. For `index_cache` and `tell_devices` a file that comes or goes must raise it.

The risk is a listener that misses a change. Move them one at a time, each with a test.

## Done when

- [ ] A probe says how long these take per batch with 1 and with 20 Log Spaces, before and after. If it is under 0.2 ms with 20, do only point 1 and close this.
- [ ] A batch that only adds lines runs none of the moved listeners (`tests/perf/live_batch_ui_work.rs`).
- [ ] Still seen: a file added by a Live Glob, a rename, a new Log Format, a Highlight rule changed, a Log Space closed.
