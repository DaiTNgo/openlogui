# 13: Guard: only negative offsets may be literals; remove `kit` token modules

**What to build:** Update `crates/log_nsh/tests/no_literals.rs`: `px(n)`, `Points(n)`, `FontWeight(n)`, `const X: f32 = <number>` for a length, and hex color literals are refused everywhere except `// token-ok: negative offset` (a reason other than negative offset is refused). Remove `sp`, `radius`, `size`, `font` from `kit.rs`; `alpha` stays until ticket 03 decides colors.

**Blocked by:** 06, 07, 08, 09, 10, 11, 12

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] The test fails on a new `px(5.0)`, `Points(5.0)`, `const W: f32 = 300.0` used as a length, and `FontWeight(500)`; it passes on `.top(px(-4.0)) // token-ok: negative offset`
- [ ] `kit.rs` header comment and `CONTEXT.md` (if they describe `sp`/`size` as the design system) say the app uses `nsh-core`'s builders
- [ ] The test's file ceilings table stays empty
