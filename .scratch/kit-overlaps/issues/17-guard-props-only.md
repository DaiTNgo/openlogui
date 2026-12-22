# 17: A guard: components are set by props only

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

Without it the styles come back. Can start now with today's counts; the ceilings go down with each ticket.

Blocked by: nothing.

- [x] A test beside `no_own_looks.rs`: in a chain that starts at a kit component, only props and placement are allowed (`flex_1`, `flex_none`, `flex_shrink`, `min_w(0)`, `self_*`, `w_full`, margins). `reviews/scan_style.py` finds the chains; 276 places on 2026-12-22, about 150 of them placement
- [x] Ceilings per file that only go down, as in `no_own_looks.rs`
- [x] The rule in ADR 0047 and `docs/agents/add-a-feature.md`

`tests/views/props_only.rs`, every ceiling 0. A one-off says why with `// style-ok: reason` (18 on 2026-12-22).
