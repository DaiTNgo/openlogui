# 16: Readers of `ThemeState::generation` read the tokens instead

**What to build:** Every place that re-runs on a Theme change by reading `generation` reads `tokens()` instead, so `set_tokens` alone drives them and `generation` is no longer bumped by `show`: `lib.rs` 390 (root text color) and 394 (`main`'s dynamic), `filter_hl.rs` 363/381 (two effects; `rule_colors()` is not cached, only a light↔dark tone flip restarts a paint run), `agent_group.rs` 451, `bottom/view.rs` 774, `theme_ui.rs` 230/253 (`live()`, the list's own colors) and 346 (the backdrop closure). `theme_ui::show`'s same-theme guard (88, `generation > 0`) becomes a check of `shown`.

**Blocked by:** 14

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] No reader of a Theme reads `generation` any more (grep is empty except the font rebuild of ticket 17)
- [ ] The Theme preview (arrow keys in the list, Esc restores) still shows each theme on the whole window, including the list itself (`tests/themes.rs`)
- [ ] Highlight Rules (`filter_hl.rs`) and Agent Group colors follow a switch; the Highlight Palette tone flips with light/dark
- [ ] `ansi.rs` `parse_cached` still keys on the colors (self-invalidating), Value Colors and Syntax colors (resolved `u32`s) are recomputed after a switch: one test each
- [ ] Preview step on a 10,000-line file stays at or under today's ~18 ms engine time
