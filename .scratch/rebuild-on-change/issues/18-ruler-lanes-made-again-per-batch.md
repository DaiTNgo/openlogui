# 18: The ruler makes 2,000 to 5,000 Views a second again while Live

Status: needs-triage

Found by reading the code, then measured (2026-12-23, `../rate_cost_probe.rs`). Row Order Received, the default, has this too.

**Measured** at 1,000 lines/s, 100k rows, an ERROR in every 50 lines: the Level lane is made again on every batch (6.5 a second), about 2,400 Views a second in all, against about 640 rows drawn. With a Filter and a Search whose Matches are everywhere, both lanes are made about 12 times a second, about 5,300 Views. The errors here are spread evenly, which is the bad case; errors in one place cost less. Not measured: the share of the frame time. In the probe the whole process stayed at 100-138 ms of CPU per second while making the 5,300, so the building is cheap; layout and drawing on a real screen are the open question. Measure that before doing this.

**Why** (`view/grid/ruler_lanes.rs`):
- The memo compares the step of each stretch, but adding rows moves every stretch, so with marks spread over the log nearly every batch changes it. `row-draw-cost/05` tested a log too short to show this.
- A lane is one `dynamic`: a change of one step makes a View for every marked stretch again.
- With a Filter the Level lane runs twice a batch: once for `stats`, once when the passing rows come.
- The Marker lane and `ruler_marker_hits` read `line_count`, so each Marker's stripe and press area is made again on every batch, though the doc comment says a lane is made again only when its steps change.

**Do:** make the lanes again at most about once a second while lines come in, and at once for what the user does (Filter, Search, a rule, a Marker, a resize). The ruler shows a whole log in some hundred pixels, so a second's delay is not seen. If that is not enough: keep the stripes and patch only their colors.

**Done when:** the probe shows the lanes' Views per second no longer follow the batches, and a Search or Filter still shows on the ruler at once.
