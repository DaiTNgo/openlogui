# 01: `no_literals` is red on main

**Type:** AFK. **Status:** ready-for-human (fixed 2026-12-22, not committed). **Blocked by:** None.

`no_literals::ui_literals_stay_within_per_file_ratchet` fails: `devices/settings/fields.rs` `outlined` has `.mx(px(-3.0))` and
`.px(px(2.0))`, ceiling 0. They are a pair: the 1 pt border plus 2 pt padding that the margin takes back.

- [x] `kit::error_outline`, on nsh's own `outline` (takes no room) and `sp::XXS`: no margin, no constant, no `token-ok` in the feature
- [x] `cargo test --test views no_literals` green
