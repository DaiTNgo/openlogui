# 02: Move the callers to Button, remove the old builders

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22, rewritten the same day: one component with props (`../README.md`). **Blocked by:** 01.

What each becomes: `../api.md`, "Button".

| Goes | Calls | Becomes |
|---|---|---|
| `action_btn`, `action_btn_state` | 8 | `btn` + `primary` + `disabled` |
| `text_btn` | 47 | `link_btn` |
| `text_btn_in` | 7 | `link_btn` with a `tone` |
| `accent_link` | 9 | `link_btn` |
| `icon_btn` | 5 | `ibtn`, `Medium`, `checked`, `no_tip` |
| `bar_btn` | 12 | `ibtn`, `Medium`, `Transparent`, `checked` |
| `small_icon_btn` | 1 | `ibtn`, `box_size`, `icon_size`, `in_row`, `no_tip` |
| `soft_toggle` | 9 | `btn`, `Subtle`, `checked`, or what 03 says |
| `choice_chip` | 6 | `btn`, `Circular`, `checked`, or what 03 says |
| `mark_btn` | 1 | `btn(".*", id)`, `mono`, `Subtle`, `box_size`, `checked` |
| `action_pill` | 1 | `btn`, `Accent`, `Circular` |

- [x] Every builder in the table is gone, with `icon_btn_popup`, `bar_btn_popup` and `text_btn_popup`, which nothing uses
- [x] Links have one height. Today they have three (`py(1)`, `py_0p5`, `BTN_SM`): check that panel heads and bars do not move
- [x] `accent_link` presses a `row_btn()`, not an nsh-base `Button`; after this its callers get the keyboard focus ground too
- [x] Test ids and labels stay
- [x] The table in `docs/agents/add-a-feature.md` ("Widgets") names Button and its props
