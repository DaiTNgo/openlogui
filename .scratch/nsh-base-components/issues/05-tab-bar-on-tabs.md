# 05: Tab bar on `Tabs` / `Tab`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None. From 03 (row 1).

Wrap each `log_tab` in `nsh_base::Tab` and the strip in `Tabs` (orientation horizontal, an accessibility label). Keep the `scroll().horizontal()` around it, the chips, sign slot, ✕ with its kept room and group band. No indicator (`indicator_class` unset).

- [ ] First: does `Tab` forward `.on_context_menu`, `.tooltip`, `.element_ref`, `.test_id`? If not, the content view carries them and `Tab` carries press/selected
- [ ] Left/Right/Home/End move between tabs and show the tab (scrolls into sight, as `reveal`)
- [ ] `selected` is the shown tab; screen readers say it
- [ ] No width change on hover, Agent Tab ✕ keeps its room, looks identical
- [ ] Tab-bar tests in `tests/views` pass
