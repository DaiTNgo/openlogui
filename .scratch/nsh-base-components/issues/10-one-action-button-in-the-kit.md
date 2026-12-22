# 10: One action button in the kit

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** None. From the review of 2026-12-22.

`kit::action_btn` / `action_btn_state` (on nsh-base `Button`) has 13 calls. The same primary/secondary text button is
drawn by hand, as `view().on_press(..)`, in 11 other places, with 5 heights:

| Where | Height |
|---|---|
| `devices/tab.rs` `button`: 72 calls, also from `live`, `settings`, `spaces`, `view` | `ROW_H` |
| `commands/tab.rs` `btn` | `ROW_H` |
| `spaces/ask.rs` `go_btn` (primary or danger) | `ROW_H` |
| `commands/tab.rs` `cmd-try` (Run) | `SMALL_BAR_H` |
| `files/picker/parts.rs` `go_button` (can / cannot, `⏎` hint) | `SMALL_BAR_H` |
| `formats/editor/page.rs` `btn` closure | `BTN` |
| `live/console/panel.rs` `button` closure | `BTN` |
| `live/console/panel.rs` button closure of `term-confirm` | `BTN` |
| `live/ui.rs` `act` | `BTN_SM` |
| `terminal/input.rs` `stop_button` (`focusable(false)`: keep) | `BTN_SM` |
| `formats/plugins_page.rs` `button` | `CTRL_H` |

Off states are only paint: `go_button`, `cmd-try` and `ask-save` check `can` inside the press, so the button still takes
focus and screen readers do not hear that it is dimmed. nsh-base `Button::disabled` says it.

- [x] `action_btn` covers: size (small / regular / row), danger, disabled, an icon, a key hint, not focusable
- [x] The 11 above call it; `devices::tab::button` is gone (a kit part must not live in a feature)
- [x] Heights stay as they are now; making them fewer is a separate look decision
- [x] Test ids unchanged

## Comments

2026-12-22, after the Settings and Add Device merges: `devices::tab::button` grew two siblings, `button_live` (a label that follows a signal) and
`button_face` (a menu's trigger, no press), and has about 76 call sites. `action_btn` must cover both. In Device Settings, Save passes
`changed && !blocked` as `primary`: it looks disabled but is not.
