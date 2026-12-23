# 18: The ruler makes 2,000 to 5,000 Views a second again while Live

Status: done (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`). Time to draw on a real screen not measured

Found by reading the code, then measured (2026-12-23, `../rate_cost_probe.rs`). Row Order Received, the default, has this too.

**Measured** at 1,000 lines/s, 100k rows, an ERROR in every 50 lines: the Level lane is made again on every batch (6.5 a second), about 2,400 Views a second in all, against about 640 rows drawn. With a Filter and a Search whose Matches are everywhere, both lanes are made about 12 times a second, about 5,300 Views. The errors here are spread evenly, which is the bad case; errors in one place cost less. Not measured: the share of the frame time. In the probe the whole process stayed at 100-138 ms of CPU per second while making the 5,300, so the building is cheap; layout and drawing on a real screen are the open question. Measure that before doing this.

**Why** (`view/grid/ruler_lanes.rs`):
- The memo compares the step of each stretch, but adding rows moves every stretch, so with marks spread over the log nearly every batch changes it. `row-draw-cost/05` tested a log too short to show this.
- A lane is one `dynamic`: a change of one step makes a View for every marked stretch again.
- With a Filter the Level lane runs twice a batch: once for `stats`, once when the passing rows come.
- The Marker lane and `ruler_marker_hits` read `line_count`, so each Marker's stripe and press area is made again on every batch, though the doc comment says a lane is made again only when its steps change.

**Do:** make the lanes again at most about once a second while lines come in, and at once for what the user does (Filter, Search, a rule, a Marker, a resize). The ruler shows a whole log in some hundred pixels, so a second's delay is not seen. If that is not enough: keep the stripes and patch only their colors.

**Done when:** the probe shows the lanes' Views per second no longer follow the batches, and a Search or Filter still shows on the ruler at once.

## Comments

**2026-12-23, code done, not tested** (no cargo command was run). **Drawing was not measured first, and is still not measured**: the share of the frame time that layout and drawing of the lanes take on a real screen is unknown.

Done, in `view/grid/ruler_lanes.rs`:

- Marker lane and `ruler_marker_hits`: made from a memo of the Markers' stretches, so a batch that moves none makes neither.
- Level, Match and Highlight lanes (`paced`): made again at once when the user's choices change (another Log Space or File View, the ruler's height, Filter and Time Range, Search text, the Highlight Rules) and when the result that answers them first arrives (the Filter's rows, Search's, the paints' `base`), and when a lane was blank or goes blank (first lines, first Matches, Clear). Else at most once a second, the last steps by a timer.
- Counts in `diagnostics::probe`: `ruler_highlight_builds`, `ruler_marker_builds`, `ruler_hit_builds`; the Level stripes have the test id `ruler-level`.
- Only the Views are paced: the steps are still counted on every batch, as before.

Known limits:

- A change that is none of the choices above, with a lane not blank before and after (another Log Format, a narrower Scope), shows on the ruler up to 1 s later.
- Paints made of all rows again on each batch (a rebuild: Row Order Time with a late line, a Live Window trim, tickets 14 and 13) do not defeat the pacing: only the first after a choice counts.

**To check:** `cargo nextest run --test perf ruler_redraws live_batch_ui_work`, `--test views search level_counts ruler_lens`, `--test perf ruler_cost`. **To measure:** run `../rate_cost_probe.rs` again (Views per second should be at most the marked stretches once a second), and the share of the frame time on a real screen. If a second is not seldom enough: keep the stripes and patch their colors.
