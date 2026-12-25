# 01: A Search is compiled again and announced as new on every Live batch

Status: done

**Blocked by:** none

## What happens

`search/actions.rs:102`, the Search effect, follows `file` while there is a Search. On each batch it:

1. calls `Compiled::compile` (a regex build, on the UI thread) for text that did not change;
2. sets `found` with the new `Arc<Compiled>` before the scan. `Matches::eq` (`log_core/src/search.rs:106`) compares by pointer, so this is a change though no row and no Search changed;
3. sets `found` again when the append scan ends.

So each reader of `found` runs twice a batch. The one that costs: `inspector/panel.rs:85`, the body `dynamic`, reads `w.search.found()` directly (line 96). With the Inspector open it reads up to 2,000 lines of the block again, works out Pretty, Syntax Color, Highlights and Matches for each, and makes the views again. By `signal-placement/01` a second run of this body also drops the text selected in it; `block` was made a memo for that, but this read goes around it. Not seen in the app yet.

Since the OTLP records work there is a second reader of the same kind: `inspector/around.rs:109` (`part`, run inside the `dynamic` at line 89) reads `found()` directly too. For a Record Row it lays out and paints the JSON of the resource and of the scope again, twice a batch, and their text can be selected as well.

The rows of the lists are safe: they read through a memo of `SameSearch` (`view/grid/list.rs:70`).

## Measured

2026-12-25, this Mac, dev build of the tests, `tests/perf/effect_cost.rs`, 1,000,000 lines, 10 batches of 100. The Inspector's body per batch:

| Block | No Search | With a Search | One run, median (worst) | Per batch |
|---|---|---|---|---|
| 1 row | not measured | 2 runs | 0.04 ms (0.09) | 0.08 ms |
| 300 rows | **0 runs** | **2 runs** | 0.75 ms (0.89) | 1.4 ms |
| 2,000 rows | not measured | 2 runs | 5.2 ms (7.0) | 10.5 ms |

No batch added a line to the block, so every one of these runs is for nothing. The time is that of making the views; laying out and drawing them comes on top and was not measured. `around` (a Record Row) was not measured. Compiling the Search is 0.005 ms: it matters only because it gives a new `Arc`.

**After** (same probe, 2026-12-25): the body runs **0 times** a batch at 1, 300 and 2,000 rows, and the Search is not compiled again. Tests: `live_batch_ui_work.rs` (text, selection, resource and scope), `views/search.rs` (tone). Focus Find was left: its list already reads through `SameSearch`.

## What to build

- Inspector: read the Search through one `computed(|| SameSearch(..))`, as `view/grid/list.rs:70` does, for the body and for `around` (given to it by `body`).
- Search effect: keep the last `Arc<Compiled>`; when `compiled_from(text, regex)` holds and the tone is the same, use it again. Then step 2 is an equal write and notifies no one.
- Look at `focus/tabs.rs:1019` (Focus Find), which compiles on each new `listed` the same way.

## Done when

- [ ] A counter in `diagnostics::probe` for the Inspector body: with a Search on and the Inspector open, a batch that adds no line to the block runs it zero times, and `around` too for a Record Row (`tests/perf/live_batch_ui_work.rs`).
- [ ] Text selected in the Inspector stays selected over such a batch.
- [ ] A change of the Theme's tone still changes the Search's colors.
- [ ] Run: `cargo nextest run --test perf live_batch_ui_work`, and the Search and Inspector tests.
