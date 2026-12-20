# 18: Remove `pal::apply`, the `AtomicU32` statics and the computed helpers

**What to build:** When tickets 15 and 16 are done: delete `pal::Token`, `def_pal!`, the `AtomicU32` statics, `ANSI`, `ANSI_BG`, `FIELD_*`, `DARK`, `pal::apply`. Replace the helpers (about 45–50 uses) by nsh's own: `pal::tint`, `blend`, `hovered`, `overlay`, `hover_overlay`, `soft_hover_overlay`, `hover_in_hover`, `accent_a` become `Hsla`/`AdaptiveColor` (`blend`, `mix`, `opacity`, `darken`, `lighten`) and `.hover(|s| ..)`, `.active(..)`, `.selected(..)`, or a derived token written in the theme data. The result must look the same (out of scope: any color change). The `alpha` constants stay as blend ratios.

**Blocked by:** 15, 16

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] `grep -rn "pal::" src` finds nothing; `kit.rs` has no color store
- [ ] A missing token name fails loudly (no `pal` fallback)
- [ ] Hover, row-hover and "hover in hover" grounds are the same pixels as before on a light and a dark theme (spot-check list in the ticket)
- [ ] Platform controls (menus, alerts) follow `set_tokens` (nothing to do; confirm on screen)
