# Review: live/, files/, compare/, search/, spaces/, terminal/ (read only, not run)

Paths are under `crates/log_nsh/src/`. Line numbers may move.

## A. A prop or kit component exists

| place | now | should be | visible change |
|---|---|---|---|
| compare/picker.rs:384 `side_view` (`compare-{tag}-keyword`) | `field_box_on(\|\| false)` around `bare_field()`: never ringed | `field()` (mono, rings itself), or give `field_box_on` a real focus state (see B1) | the Start Keyword field gets the focus ring it lacks today |
| live/follow_browser.rs:287 `overlay` (`fb-follow`) | `view().opacity(DIM)` around a button switched to `primary(!off)`, still pressable | `.primary(true).disabled(move \|\| blocked.get())` | off: dimmed filled button at the kit's 0.55, no press, screen readers hear it |
| live/follow_browser.rs:218 `destinations` (`fb-into-*`) | hand rows with "●"/"○" text as radios | `segments("Into", ..).shape(Shape::Circular)` | pills like the picker's "Into"; real radios for screen readers |
| files/picker/parts.rs `options_button` (`pk-options`) | `.tone(if adv.get() { Accent } else { Neutral })` | `.checked(move \|\| adv.get())` (or `.expanded`) | soft accent ground and edge while open; state is spoken |
| live/ui.rs:136 `load_more_button` (`live-load-more-menu`) | `btn("", id).icon(ChevronDown)` with an empty label | `ibtn(ChevronDown, name, id).appearance(Primary).no_tip()` | square 22 pt instead of about 34 pt wide |
| live/open_picker/start.rs:108 `start_list` (`recent-edit-{i}`) | `pressable()` 26x30 + `more_dots` in `hint` | `more_btn("Change before opening", id)` inside the same slot | hover box 22x22; dots `fg_2` |
| search/history.rs:450 `list` (`{id}-remove-{i}`) | hand button: BTN_XS, rounded_md, hover_in_hover, icon `10.0` | `ibtn(X, "Remove from history", id).size(Xs).icon_size(size::ICON_XS).icon_color(muted).in_row().no_focus().no_tip()` | none |
| live/terminal_panel.rs:250 `panel_holder` (`log-terminal`) | hand card: rounded_lg, border, BG | `popover_card(width).p_1p5().gap_1()` | none |
| live/console/cmds.rs `comp_list` footer, console/panel.rs slash footer | keys as plain text ("↑↓ choose") | `key_cap` + text, as compare/view.rs `legend` | keys boxed (minor; skip if the quiet text is wanted) |

## B. A prop is missing

| place | now | proposed | visible change |
|---|---|---|---|
| B1. live/open_picker/dialog.rs:72 `field_bar`; compare/picker.rs:384 | dialog.rs builds its own field box (FIELD_H, rounded_md, px_2p5, `focus_within` primary); compare passes `false` | `field_box_on` rings by `focus_within` itself (drop the `focused` argument, keep an `appearance`/error input). Also otel/traces/list.rs:80 | picker frame: corner and ring color follow the kit |
| B2. picker list rows: open_picker/start.rs `row`, local.rs `file_row`; live/picker.rs `body` (`pk-device-*`, `pk-logcat`, `pk-dir-*`, `pk-rfile-*`); live/android.rs:290 and :433 | each writes `h(FIELD_H) gap_2 px_3p5`, the three text styles and the selected ground; live/picker.rs:661 and :735 repeat `row()` outright | kit list row with `size` (`Small` 26 = today's `list_row_on`, `Medium` 30) and `selected`; until then call `open_picker::row` | none |
| B3. checkbox/switch as a list row: live/sources.rs:445 (switch), :536; live/picker.rs:774; open_picker/local.rs:231; android.rs:319 `kernel_tick`; logcat_edit.rs:188 | `.h(..).px_2p5().hover_soft()` / `.gap_1().px_1p5().py_1()` / `.hover_row(..)` after `on_change` (kernel_tick has a hover ground, logcat_edit's tick has none) | `size` on `Checkbox`/`Switch` with a label (Fluent has `size`): `Small` = inline tick (one padding, one hover), `Row` = ROW_H row, `Medium` = FIELD_H row | the two inline ticks look alike |
| B4. search/history.rs `list`; live/console/panel.rs:207 slash rows; live/console/cmds.rs:249 `comp_list` | three hand "suggestion option" rows with `primary_row` as the highlight | one kit option row (Fluent `Option`): `active`, height ROW_H, pad, hover | see C3 |
| B5. disabled field: open_picker/names.rs:150 (`pk-space-name-off`); live/picker.rs `name_row` (`pk-opt-name-off`) | same hand box twice: SMALL_BAR_H, px_1p5, border, DISABLED, mono with no `text_xs()` (so data font size) | `field().disabled(true)` (Fluent `Input.disabled`) | text no longer shifts 2 pt or changes size between on and off |
| B6. `.pt_1()` on `dialog_foot`: live/edit.rs:878, logcat_edit.rs:246, follow_browser.rs:290, spaces/ask.rs:180 and :189 | every caller adds it | `dialog_foot` has it itself (check the callers outside these folders) | dialogs without it get 4 pt more above the buttons |

## C. One purpose, two looks

| place | now | should win | visible change |
|---|---|---|---|
| C1. compare/picker.rs:333 `card` (`compare-cancel`, `compare-open`) | `Medium` (24) | `BtnSize::Row` (26): all 5 other dialogs here (edit, logcat edit, browser, sign-in, ask) and the app's other confirm dialogs use it | buttons 2 pt taller |
| C2. compare/view.rs:144 toolbar | Previous/Next/Swap `Medium`, "Only differences" `Small` | all `Medium` | toggle 2 pt taller |
| C3. search/history.rs:35 `ITEM_H = 28`, its "Clear history" ROW_H, empty row FIELD_H; console slash rows `py_1p5`, completion rows `py_1` | four heights for popup rows | `size::ROW_H` (menus use it) | rows move by 1-4 pt |
| C4. live/terminal_panel.rs:168 `button` vs live/sources.rs:385 `button` | twin status-bar buttons, both hand built; hover `theme().accent` vs `hover_bg()` | one look (D1) | hover ground the same |
| C5. live/picker.rs:953 `OPT_FIELD_SM_W = 150` vs live/edit.rs:33 `FIELD_SM_W = NAME_SM_W` (170) | the same "A time…" / glob field at two widths | `size::NAME_SM_W` | picker's field 20 pt wider |
| C6. live/android.rs:384 (`pk-android-follow-*`) | greyed by `opacity(DIM)` 0.45; dims when not ready yet still presses | the kit's disabled alpha (`alpha::DISABLED`); the press-says-why behaviour is deliberate and stays | slightly less faint |

## D. Hand built

| place | now | should be | visible change |
|---|---|---|---|
| D1. live/terminal_panel.rs `button` (`live-terminal`), live/sources.rs `button` (`live-sources`) | `view()` toolbar button: BTN, px_2, gap_1p5, rounded_md, icon + text; open shown by soft ground | `btn(label, id).icon(..).appearance(Subtle).width(..).popup(..).checked(open)`; needs a trailing slot for the Sources count and a warning state for the amber blink | checked text turns accent; popup state spoken |
| D2. compare/picker.rs:301 `card`, live/open_picker/dialog.rs `picker_dialog` | own dialog surface: `rounded(theme().radius)`, edge `border` | `dialog_surface(width).overflow_hidden()` (rounded_lg, edge `sep`) | edge color as every other dialog; corner may move by a pt or two (not verified) |
| D3. live/console/panel.rs:294 `pins_row` (`term-pinned-*`) | `row_btn()` drawn as a pill on the sidebar ground | `btn(..).shape(Circular).size(Small)`; needs parts after the label (spec, key) | ground becomes the page's (low priority, one place) |

## E. Own number

| place | now | should be | visible change |
|---|---|---|---|
| live/ui.rs:21 `STRIP_ICON = 13.0` | 13 | `size::ICON` | 1 pt |
| live/ui.rs:363 `status_chips` | `dot(color, 7.0)` | `size::DOT` | none |
| search/history.rs:468 | `10.0` | `size::ICON_XS` (gone with A) | none |
| search/history.rs:35 `ITEM_H = 28.0` | 28 | `size::ROW_H` (C3) | 2 pt |

## Summary

- OK (placement, a prop, or a stated reason): 25 of the machine list's places in these folders.
- A: 9, B: 6, C: 6, D: 3, E: 4.
- Matter most: (1) Compare's Start Keyword field never shows focus; (2) the picker's rows and the checkbox rows are restyled at every use (B2, B3); (3) buttons of the same purpose differ: Compare's dialog and toolbar, and the twin Terminal/Sources buttons that are hand built.

## Not done

Nothing was run or seen (light or dark). Grid/Terminal drawing code and tests were not reviewed. files/ has UI only in files/picker/parts.rs; spaces/ only in ask.rs was looked at; devices/files/ is not in this brief.
