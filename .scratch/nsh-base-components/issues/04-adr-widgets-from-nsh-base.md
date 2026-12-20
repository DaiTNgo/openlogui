# 04: ADR: widgets come from nsh-base unless a ticket proves it cannot

**Type:** HITL (the owner decides). **Status:** resolved (2026-12-20, ADR-0047). **Blocked by:** None.

Twin of the token decision (2026-12-20): same principle for components. The kit keeps the **look** (tokens, sizes,
Lucide icons), nsh-base gives the **behaviour** (focus, keys, a11y, tooltip timing). A hand-written widget needs a
named gap in nsh-base, recorded where it is (`grid`, `col_resize`, Bottom View). Ask nsh for what is missing
instead of rebuilding it (as for `nsh-core`).

- [x] Owner confirmed: use nsh-base for widgets (no narrowing)
- [x] ADR-0047 written; point `kit.rs` header to it when ticket 01 lands
