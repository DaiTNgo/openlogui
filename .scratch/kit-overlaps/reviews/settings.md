# Component props review: settings/, formats/, commands/, palette/, mcp/, diagnostics/

Read only. Paths are under `crates/log_nsh/src/`. Line numbers are from today's tree and may move. `diagnostics/` draws no UI. `mcp/` draws only `settings_block.rs`.

## A. A prop or a kit component already gives the look

| # | Place | Now | Should be | Visible change |
|---|---|---|---|---|
| A1 | settings/page.rs ~120-141, `settings-search` | Hand box: h CTRL_H (28), `rounded_md`, border, icon + `bare_field` | `field_box_on(focused)` around icon + `bare_field`, as compare/picker and the OTel list do | 30 pt, `rounded_lg`, gains the focus ring |
| A2 | palette/card.rs ~269, `cmd_row` shortcut; commands/dock.rs ~431, `cmds-row-*` key | Palette: hand-built key box (`rounded_md`, ruler ground). Dock: `mono().muted` | `key_hint(..)` (kit: "a row's key beside its label") | Palette loses the box; dock key goes faint |
| A3 | palette/card.rs ~277, `pal-rebind-*` | `.hover(bg(accent).opacity(1))`, literal `0.35` | `.in_row()` for the hover; `alpha::FAINT` for idle (see B6) | None or slightly stronger hover |
| A4 | formats/plugins_page.rs ~422, `plugin-menu-*` | `ibtn(Ellipsis).size(Row).icon_color(fg_2).in_row().no_tip()` | `more_btn(..).size(BtnSize::Row)`; drop `in_row` (the row has no hover) | Filled dots like other ⋯ buttons |
| A5 | commands/dock.rs ~436, `cmds-more-*` | `ibtn(Ellipsis)` | `more_btn(..).size(Xs).icon_color(faint).in_row()` | Filled dots |
| A6 | commands/tab.rs:322, `cmd-dock` + `cmd-dock-link` | Icon button and link side by side, same action (two Tab stops) | `link_btn(..).icon(Lucide::ListVideo)` | One control |
| A7 | settings/font_picker.rs ~222, `MONOSPACE` / `OTHER FONTS`; palette/card.rs ~227, `Row::Head` | `ui(..).text_xs().SEMIBOLD.faint` by hand | `cap(..)` | Muted in place of faint |
| A8 | formats/editor/page.rs:608, `format-preview-pick` | `select_trigger` + OS `popup_menu` (one of many) | `dropdown(name, id, items).value(..).on_change(..)` (new `kit/dropdown.rs`) | Kit menu in place of the native one; label in sans |
| A9 | commands/dock.rs:98, `cmds-new` | `.icon_color(primary).appearance(Secondary).icon_size(ICON_SM)` | `.appearance(Secondary).tone(BtnTone::Accent)` | Edge turns accent; icon 14 pt |
| A10 | settings/formats_page.rs:31, `format-new` | `"+ New Log Format"` as text | `btn("New Log Format", ..).icon(Lucide::Plus)`, as `cmds-add-set` does | Icon in place of "+" |
| A11 | settings/appearance.rs ~400, `theme-picker` card | Hand `view()` with `rounded_lg`, border, sep | `dialog_surface(THEME_W)`, as the font picker and palette. Check it still repaints on theme preview (the closures may be why) | None |

## B. A prop or kit component is missing

| # | Proposal (Fluent v9 name) | Places | Visible change |
|---|---|---|---|
| B1 | `select_trigger` size: `Small` = `ROW_H` (Fluent `Dropdown size="small"`) | settings/appearance.rs:473 `set-theme`; settings/font_picker.rs:325 `set-dataFont` (both add `.h(px(size::ROW_H))`). Also gives C3 its fix | None |
| B2 | `message_bar(intent: Info / Warning)` (Fluent `MessageBar`) | commands/dock.rs:110 `cmds-banner`; commands/tab.rs ~964 `cmd-note`; formats/editor/page.rs ~258 `format-ask`; page.rs ~330 `format-origin`; commands/dock.rs:493 `cmds-add-panel` uses the same wash. Today: 4 grounds, 3 paddings, 2 corner sizes, edge or none or bottom line | Padding and edge become one |
| B3 | `popover_row` (a pressable action row in an inline card) | commands/dock.rs:358 `act` and ~342 set-project checkbox row; commands/tab.rs:562 `cmd-pick-*`, :576 `cmd-pick-cancel` (all `px_2 py_1p5 rounded_md`); the same shape with `py_1` in devices/settings/adb.rs, logcat.rs | None |
| B4 | `card` padding prop, or `inline_card()` (p_1) | commands/dock.rs:296 `cmds-set-menu`; commands/tab.rs ~605 `cmd-res-ask`, ~665 `cmd-res-confirm` (identical hand-built cards) | None |
| B5 | `bare_field` / `field` size `Large` (`text_sm`) (Fluent `Input size="large"`) | settings/appearance.rs:413, font_picker.rs:275, palette/card.rs:160; also title-size inputs commands/tab.rs:197 `cmd-name` and formats/editor/page.rs:387 `format-template` (hand `input()`, no focus ring) | The two hand inputs gain the ring |
| B6 | `ibtn` idle-faint reveal (e.g. `.reveal(on_row)`) using `alpha::FAINT` | palette/card.rs:277 (only user in these folders) | None |
| B7 | `text_area()` (Fluent `Textarea`) | commands/tab.rs ~283 `cmd-script` (hand `input().multiline`, no app border or ring) | Matches the fields above it |
| B8 | `spin_button` in the kit (Fluent `SpinButton`) | settings/row.rs `stepper_number`: hand `input_style` copies `field_sm` without ground or ring, and `btn_face` with hand `rounded_md`, `opacity` | Gains focus ring |
| B9 | `column_title(label)`, or `sort_title` without a sort signal, in `titles_row()` | settings/keymap_page.rs ~78 `keys-head`; formats/editor/page.rs:471 Fields head. Both hand `head` closures, faint | Muted, 26 pt row, as the other lists |
| B10 | A row-title text builder (Fluent `Body1Strong`: `text_sm` + MEDIUM) | settings/formats_page.rs:60, :94, :106; formats/plugins_page.rs:401; mcp/settings_block.rs:38; settings/row.rs `set-*-name` | None |

## C. One purpose, two looks

| # | Places | Now | Should win | Visible change |
|---|---|---|---|---|
| C1 | Buttons of cards, bars and rows: formats/editor/page.rs:237-277 (`format-revert`, `format-save`, `ask-*`), :665 (`custom-token-*`); formats/plugins_page.rs ~358-377 (`plugin-confirm-*`, `plugin-offer-*`); mcp/settings_block.rs `mcp-copy-config` | 24 (Medium default), 28 (Bar), while settings rows, commands confirm/run and most dialogs use 26 | `BtnSize::Row` (most used in the app for dialogs and rows). Page-head actions may stay `Bar` | +2 or -2 pt |
| C2 | formats/plugins_page.rs:360, :377 (`Cancel`, `Not now`); settings/formats_page.rs:100 (`Edit…`) | Secondary with `tone(Accent)` | Neutral, as every other Cancel and row button | Accent text and edge go |
| C3 | formats/editor/telemetry.rs:608 `pick_btn` against :587 `field_sm` in the same form | Dropdown 28, fields 26 | 26 (needs B1); or both 28 | 2 pt |
| C4 | settings/keymap_page.rs `keys-search` (`field`, 28) and `keys-only-changed` (Small, 22) against the other Settings controls (26) | 28 / 22 / 26 | `field_sm` | 2 pt |
| C5 | commands/tab.rs ~520 `run_on` uses `popover_card`; `ask_values`, `confirm_run` hand-build | Widths, padding differ | One card (B4) | Small |
| C6 | formats/editor/page.rs:687 `format-start-*` `px_2 py_1`; :709 `token-*` `px_2 py_1p5` | Two paddings in one aside | `py_1p5` (B3) | 4 pt taller start rows |
| C7 | settings/page.rs:150 nav rows (28, `primary_row`); settings/search_links.rs:76 (28); kit `list_row_on` (26, `primary_soft`) | Hand list rows | Kit row; `list_row_on` needs a ground choice first, since `primary_row` is what most lists use | 2 pt, ground |

## D. Hand built, repeated (the kit should have it)

| # | What | Places | Visible change |
|---|---|---|---|
| D1 | Overlay list row: `view().h(FIELD_H) .. rounded_md .bg(primary_row or background).hover(..)` | palette/card.rs:246 `cmd_row`, :293 `set_row`; settings/appearance.rs ~370 `theme-*`; settings/font_picker.rs ~232 `font-*`. Left padding is 10/10/10 pt, right 6 or 10. None says `selected` to screen readers | None (gains a11y) |
| D2 | Overlay foot and key hint closure `hint(k, label)` | palette/card.rs:185-206; appearance.rs:398, :430-443; font_picker.rs:253, :292-306 (copied character for character) | None |
| D3 | Overlay field bar: `h(FIELD_BAR_H) .. px_3p5 border_b` + large `bare_field` | palette/card.rs `field_bar`; appearance.rs ~410; font_picker.rs ~272 | None |
| D4 | Disclosure head: `disclosure_trigger(row_btn()..)` + chevron + title | formats/editor/telemetry.rs:481; devices/logcat_advanced.rs:271; focus/patterns.rs:772; highlight/format_templates.rs:242 (Fluent `AccordionHeader`; looks not all compared) | To compare |
| D5 | Set picker pill: hand `view()` h ROW_H `rounded_full` + chevron | commands/tab.rs:804 `cmd-set` (one place; `select_trigger` is the kit look) | `rounded_md` if it becomes `select_trigger` |

## E. Own number equal or near a token

| # | Place | Now | Token | Visible change |
|---|---|---|---|---|
| E1 | formats/editor/form.rs:26 `NAME_W`; telemetry.rs:35 `TEL_INPUT_W`; commands/tab.rs:71 `ARGS_W`; settings/row.rs `NUMBER_W * 2.0` (4 uses) | 220 | `size::NAME_W` | None |
| E2 | settings/page.rs:31 `CHANGED_DOT` | 6 | `size::DOT_SM` | None |
| E3 | commands/tab.rs:79 `CHEV`, commands/dock.rs:58 `PLAY_ICON` | 9 | `size::ICON_XS` (10); both have a comment, but the reason is thin | 1 pt |
| E4 | commands/tab.rs:63-65 `BOX_PAD_X/Y` (:274, built-in example box) | 11 / 9 ("kept as it was") | `sp::LG` / `sp::MD`, or `field()`-like box | 1 pt |
| E5 | commands/tab.rs:56 `NAME_W` = 190 | between `NAME_SM_W` 170 and `NAME_W` 220 | `size::NAME_W`, or rename so it does not shadow the token | +30 pt if changed |

## Counts

OK placement: about 50 of the 116 machine candidates in these folders are placement only. A: 11. B: 10. C: 7. D: 5. E: 5.

## Three that matter most

1. C1 + C2: action buttons come in 24, 26 and 28 pt, and some Cancel buttons are accent. Make cards and bars use `BtnSize::Row`, neutral Cancel.
2. D1-D3: the Command Palette, Theme list and Font list are one overlay written three times (row, field bar, foot). One kit component would hold it and add `selected` for screen readers.
3. A1 + B5/B7/B8: hand-built inputs (Settings search, name, template, script, number stepper) have their own box, several with no focus ring in the app's code.

## Not covered

- Text colors set on `ui()` / `mono()` (`fg_2`, `faint`, `ghost`) were not listed one by one; a `NoteTone` for body text (`fg_2`) may be worth a separate pass.
- Page layout constants (max widths, page padding, column widths) were taken as content widths.
- Nothing was run or seen on screen; "visible change" is read from the code. Whether nsh draws a default focus look on a bare `input()` was not checked.
- `devices::adb_server::controls`, shown inside Settings, was not reviewed (another folder).
