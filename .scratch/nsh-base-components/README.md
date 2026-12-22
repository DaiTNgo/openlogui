# Does log_nsh use nsh-base's components? (review 2026-12-20)

Method: read `crates/log_nsh/src` (104k lines, 67 files mention `nsh_base`, 103 mention `nsh_core`) against
`nsh-base` 0.10.1 (`src/lib.rs`, `button.rs`, `tabs.rs`, `switch.rs`, `tooltip.rs`, `dock/`, `data_table/`,
`split_view.rs`). Nothing built or run (AGENTS.md).

## Answer

**Almost no.** From `nsh-base` the app uses only: `theme()` / `Theme` (tokens, 63 files), the scroll bar
(`scrollbar()` + `ScrollbarTheme`, grid and kit), and `Terminal` + `VtEmulator` (Log Terminal). Every widget
is drawn by hand from `nsh_core` elements (`view()`, `text()`, `.on_press`, `.hover_bg()`) in `kit.rs`
(`icon_btn`, `bar_btn`, `text_btn`, `switch`, `checkbox`, `segment_btn`, `field_box`, `list_row`,
`dialog_surface`, `chip`, `key_cap`…) and the screens. 0 uses of `Button`, `Tabs/Tab`, `Switch`, `Checkbox`,
`Select`, `Combobox`, `Menu/ContextMenu`, `Popover/Popup`, `Tooltip`, `Sheet`, `AlertDialog`, `Toast`,
`Tree`, `Slider`, `SplitView`, `ResizablePanel`, `DockArea`, `DataTable`, `Command`, `NumberInput`.

323 `.on_press` handlers; 17 lines mention accessibility or role.

## Why? No reason is written down

- No ADR, CONTEXT entry or ticket says "we chose not to use nsh-base components".
- `migrate-to-native-shell` spike (0.8.1): "every widget not in `nsh_base` is Rust code against thinly
  documented APIs"; it found no ready grid column resize. The grid (virtual list, Column Header, resize
  guide line) is a real exception, see below.
- The 2026-12-20 decision (`tailwind-builders/01`) is "use nsh-core builders and tokens, no home-made layer"
  but is about tokens only. The same principle was never applied to widgets.
- The kit grew from the first redesign canvas (82efd6fa, 2026-12-09), before nsh-base 0.10.

So it is history, not a decision.

## What nsh-base components are (important)

They are **headless**: "a press target with no look of its own" (`Button`), "tabs … with no look of their own"
(`Tabs`), a `Switch`, `Tooltip` with the app's look. They add behaviour the hand-written views lack:
roving keyboard focus and arrow keys in a tab list, `selected` / `busy` / `expanded` / `has_popup` state for
screen readers, `hit_slop`, tooltip grace period and focus-triggered hints, a disabled state, toggle
semantics. Look stays ours (tokens), so adopting them does not change the design.

## Where hand-written is justified

| Thing | Verdict | Reason |
|---|---|---|
| Log grid, Column Header, resize guide line (`grid.rs`, `col_resize.rs`) | keep | millions of rows, progressive index, aligned columns, guide-line-on-release (ADR/Column resize); `DataTable` is a generic table, not proven at this scale (spike: not built) |
| Overview ruler, Ruler Lens, Syntax Color, Value Colors | keep | domain painting |
| Bottom View columns, drag by tab, long press (ADR-0034), tab bar groups/Agent Groups | keep for now | `DockArea` cannot do equal columns, a long-press proxy, Agent Group chips; check once (ticket 03) |
| Log Terminal screen | uses `nsh_base::Terminal` already | fine |
| Field/segment/chip/key_cap look | keep the look, not the behaviour | pure visuals |

## Where it is probably just duplication

`switch`, `checkbox`, `icon_btn`/`bar_btn`/`text_btn`/`action_btn`, tooltips (`tip(..)` in `start.rs`),
`dialog_surface` (9 uses), popup placement (6 files with `Placement`), the Settings/Devices selects, the
sidebar tree. Tickets 01–03.

## Tickets

- 01 Buttons, switch, checkbox, toggle on nsh-base (keep `kit` look, gain a11y and focus)
- 02 Tooltips and popups: `Tooltip`, `Popover`, `Menu`/`ContextMenu`, `AlertDialog`/`Sheet` for dialogs
- 03 Tabs, Tree, Select, Dock: resolved, see its Answer; follow-ups 05 (Tabs), 06 (Select), 07 (ResizeHandle)
- 04 ADR: "widgets come from nsh-base unless a ticket proves it cannot" (the widget twin of the token decision)

# Review again, 2026-12-22 (after the moves)

Source read only; nothing built, run or tested.

**Yes, there is a component set now**: `crates/log_nsh/src/kit/` holds the look on nsh-base's behaviour: `Button`,
`Toggle`, `Switch`, `Checkbox`, `RadioGroup`, `ColorSwatch`, `Dialog`, `Popover`, `Tooltip`, `Menu`, `Toolbar`, `Progress`. It is a
module of `log_nsh`, not a crate. `Tabs`, `Accordion`, `Collapsible`, `Select`, `NumberInput`, `TitleBar`, `resize_handle` and
`Terminal` are used straight from the features.

**Not complete**: tickets 10 (action button), 11 (text field), 12 (pressable rows, guard); `reuse-review/03`
(`AlertDialog`) and `/04` (`Command`) are still open, 0 uses in the code.

Tickets 01, 02, 05, 06, 07 here still say `ready-for-agent`, but the code has their main change
(`kit/buttons.rs`, `kit/overlay.rs`, `shell/tab_bar.rs`, `devices/settings/route.rs`, `bottom/dnd.rs`). Check their boxes, then close them.
