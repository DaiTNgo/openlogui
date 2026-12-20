# 17: The data font keeps its own rebuild signal

**What to build:** `settings.rs` 145 bumps `ThemeState::generation` when `data_font` changes. A font is not a token color. Give it its own signal (`FontState::generation` or fold it in the font setting) that the window root also reads, and rename what remains of `generation` so it no longer claims to be about themes. Nothing else about fonts changes.

**Blocked by:** 16

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] Changing the data font family or size still rebuilds the window (a test)
- [ ] `ThemeState` no longer has a `generation` field, or it is clearly the font's
