# 02: Tooltips, popups, menus and dialogs on nsh-base

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None (04 resolved).

Tooltips are `.tooltip(tip(..))` with a home-made dark box (`start.rs`), popups place themselves with `Placement`
in 6 files, dialogs are `dialog_surface(width)` (9 uses). nsh-base has `Tooltip` (300 ms grace, focus-triggered),
`Popover`, `Menu`/`ContextMenu`, `AlertDialog`, `Sheet`.

- [ ] One tooltip builder over `nsh_base::Tooltip`; keyboard focus shows it too
- [ ] Context menus (`tab_bar`, `patterns_tab`, `terminal`) keep nsh_core menus unless `ContextMenu` gives arrow keys and type-ahead for free: decide by trying one
- [ ] Confirm dialogs (delete, wrong secret, undo-not-confirm rule from Selection UX) stay "undo, not confirm" where decided; only the ones that confirm use `AlertDialog`
- [ ] Esc / outside click / focus return behave the same everywhere
