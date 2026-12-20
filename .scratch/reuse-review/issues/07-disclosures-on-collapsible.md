# 07: Disclosures on `Collapsible` / `Accordion`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

Hand-made show/hide sections, none sets `expanded`:
- `Collapsible` (collapsible.rs:28): patterns_tab:760 ("Hidden by the Scope"), live/logcat_advanced_ui:284 ("Advanced…"), log_format_ui:2105 (Telemetry), format_templates_ui:326 (rules)
- `Accordion` with `multiple` (accordion.rs:45, `value: Vec<SharedString>`): right_dock:465 (`open_cols`), right_dock:800 (`fh.open`) — same shape as the app's state

- [x] Sites above on the components (code written, not built)
- [ ] Chevron look kept (needs a screenshot compare before/after)
- [x] Screen readers hear expanded/collapsed: `kit::disclosure_trigger` (Collapsible sites), `AccordionTrigger` (Accordion sites)
- Not here: trees (left_dock:298, otel_tab:1225, picker_ui:1071, tab_bar:506).

## Comments

- Written without building. Collapsible sites: new `kit::disclosure_trigger(head, open)` (role Button + `expanded` state) on the head; `collapsible().open(..).content(..).child(head)`. Accordion sites: `accordion().multiple(true)` with `kit::accordion_value` / `accordion_keys` bridging the app's `Vec<String>` signals (`open_cols`, `fh.open`) to `Vec<SharedString>`; each column island is an `accordion_item` (header + trigger + panel), panel content built lazily with `when(is_open, ..)`.
- Possible compile points: `.open(closure)` (format_templates_ui) assumes `Prop<bool>` takes a `Fn() -> bool`; builder methods (`.h`, `.flex_row`, `.hover_bg`, `.mt_1p5`) on `AccordionTrigger`/`Accordion`; `Memo` as the `value` prop.
- `Collapsible` content is not unmounted/rebuilt as the old code did; logcat Advanced body is still built lazily (`when`), Telemetry only when open.
- No `reveal` used (the old folds had no animation, looks must not change).
- Behaviour changes to check: the headings (role Header, level 3) the Accordion adds for screen readers; the Telemetry block gains one wrapper view; Space/Return on a trigger now press via nsh.
- Open: build, run the tests that touch `patterns-hidden`, `tpl-open-`, `format-telemetry-head`, `scol-`/`fcol-`, `*-advanced-toggle`; screenshots.
