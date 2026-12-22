# 11: A text field in the kit

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** None. From the review of 2026-12-22.

The kit has no text field: only the box `field_box_on` (3 calls). `input()` is called at 61 places outside `kit/`, and
features keep field builders of their own: `devices/settings/fields.rs` `field_hint`, `devices/settings/forwards.rs`
`rule_field`, `devices/logcat_advanced.rs` `text_field`, `devices/adb_app.rs` `app_field`, `devices/files/filter.rs`
`filter_field`, `view/bar.rs` `field` + `query_field`, `view/focus_lines.rs` `find_field`.

- [x] First list the 61 by look (form field, field in a bar, bare input in a card, prompt); only looks used more than once get a builder
- [x] `kit` field: height, padding, border, error edge, focus ring, font, label, placeholder. Value and draft logic stay in the feature
- [x] Terminal prompts and the query field (paint under the text) stay, with the reason written there
- [x] No layout shift on focus or error

## Result, 2026-12-22

Ten `input()` stay by hand, each with its reason beside it (paint under the text, a title, a text area, a prompt).
