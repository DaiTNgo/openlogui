# 07: Disclosures on `Collapsible` / `Accordion`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Hand-made show/hide sections, none sets `expanded`:
- `Collapsible` (collapsible.rs:28): patterns_tab:760 ("Hidden by the Scope"), live/logcat_advanced_ui:284 ("Advanced…"), log_format_ui:2105 (Telemetry), format_templates_ui:326 (rules)
- `Accordion` with `multiple` (accordion.rs:45, `value: Vec<SharedString>`): right_dock:465 (`open_cols`), right_dock:800 (`fh.open`) — same shape as the app's state

- [ ] Sites above on the components; chevron look kept; screen readers hear expanded/collapsed
- Not here: trees (left_dock:298, otel_tab:1225, picker_ui:1071, tab_bar:506).
