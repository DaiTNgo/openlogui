# Drop NSH features the app does not use

Status: needs-info

`Cargo.toml` enables `shader, editor, emoji-picker, highlight, math, plot, rich-editor, term, websocket, updater, svg` on the three platform crates. A text search found no use of the rich editor, emoji picker, plot, websocket or updater. That is not proof: check each against the code and against what `nsh-base` needs.

## Done when
- Each feature has a reason to stay or is removed.
- Release binary size measured before and after (needs a release build: run it when the machine is free).

## Comments

2026-12-24: trimmed to `term` and `svg`; `nsh-base` has `default-features = false`. The wrappers `nsh package` / `nsh run` generate under `.nsh/rust/` seen here (stale, 0.10.1) enable every platform feature, so packaged builds may not shrink. Release size not measured.

2026-12-24: All tests pass with `term` and `svg` only. Left: release size before and after, and whether `nsh package` still enables every feature.
