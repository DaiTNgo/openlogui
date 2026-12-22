# Review: components in `crates/log_nsh/src/devices/`

Read only. Paths are under `devices/`. Lines are of the working tree while other agents were editing it (`add_dialog.rs`, `browser.rs`, `files/dialogs.rs`, `logcat_advanced.rs` had uncommitted changes), so go by function / test id.

## A: a prop or kit component already gives the look

| place | now | should be | visible change |
|---|---|---|---|
| `dock.rs:274` `ask_delete` `dev-delete-go`; `settings/meta.rs:103` `remove` `set-delete-go`; `files/dialogs.rs:105` `ask_delete` `dev-delete-go` | `.primary(true)`: a destructive confirm is accent blue | `.appearance(Primary).tone(Danger)`, as the Widget Book, `formats/editor/page.rs` `ask-discard` and `spaces/ask.rs` do | button turns red |
| `tab.rs:500` `status_bar`, `toast` | own `ui()` text with the toast's words only | `shell/status_bar.rs` `toast_view(w)` (make it `pub(crate)`) | the device tab gains the note's button (Undo), and focus/hover hold |
| `tab.rs:396`, `:484-499` `status_bar`; `files/mod.rs:127-138` `footer` | hand copy of the dock buttons and of the bar box (h SMALL_BAR_H, muted, top line) | shell `docks_bar` / `small_toolbar(true).bg(muted)`, as `shell/status_bar.rs:40` | padding/gap of the shell bar; one Tab stop with arrows |
| `tab.rs:304-346` `shell`, `dev-shell-menu` | own menu: `popover_card` + `row_btn().h(SMALL_BAR_H).px_3()` over a hand-made full-size catcher | `context_menu` + `menu_list` + `menu_row` (as `files/menus.rs` `ctx_menu`) | rows 28 -> 26, px 12 -> 10, arrows and Escape work |
| `settings/adb.rs:143` `adb_section`, `set-adb-found-*` | `row_btn().gap_2().px_2().py_1().rounded_md().bg(soft_ground(on))`; `row_btn` hover turns the selected row gray | `list_row_on(on).rounded_md()` | 24 -> 26 high; selected row keeps its tint under the pointer |
| `files/rows.rs:110` `dev-more-*`; `files/logcat.rs:30` `dev-more-logcat` | `ibtn(Ellipsis).icon_size(ICON)` | `more_btn(label, id).in_row()` | filled dots in fg_2; no tooltip |
| `files/menus.rs:43` `cols_menu`, `dev-cols` | `btn_face(BTN_SM, BTN_XS).rounded_md()` + icon | `ibtn(Columns3, "Columns", "dev-cols")...face()` (a `box_size(BTN_XS)` if it must stay low) | square instead of 22 x 20 |
| `files/path.rs:309-318` `dev-path-suggest` | own card: `py_1 rounded_lg border_1 border bg` | `popover_card(SUGGEST_W)` | none (width becomes fixed, not minimum) |
| `files/transfers.rs:29-45` `head` | hand copy of the panel head (TAB_BAR_H, pl_3, pr_2, cell_line) with `heading` (14 pt) | `panel_head("Transfers", sum, action)` (needs an id for `dev-xsum`) | title 14 -> 12 pt, like the Filter / Columns / Highlights panels |
| `browser.rs:619-634` `Note::color`, private `Tone`; used by `settings/connect.rs:105`, `settings/test_foot.rs:128,207` | `note(.., Hint).text_color(n.color())` | `Note::tone() -> NoteTone`, `note(.., n.tone())` | none |
| `tab.rs:112-120` `off` | `ui(..).text_color(fg_2)`, no title | `dialog_title` + `note(.., Muted)`, like the Browser's `off`, `reads`, `unsupported` | gets a title; text muted and wraps |
| `dock.rs:78-85` `panel`, "No Devices yet" | `note().px_3p5().pt_2p5().pb_1p5()` + buttons with `.mx_2().mb_1()` | `empty_state(.., "dev-empty", vec![..])` | centred instead of top left |

## B: a prop is missing

| place | now | proposed prop | visible change |
|---|---|---|---|
| 68 `.size(BtnSize::Row)` in `devices/` (also live, spaces, view): every text button of a form, card or dialog | each screen says the size; the default `Medium` (24) is used by almost none | make `btn` default `Row` (or `dialog_foot`/form row sets it). Fluent `size` | none |
| `tab.rs:269-284` `dev-lost`; `browser.rs:422-433` `dev-browser-lost` (also `formats/editor/page.rs:265`) | hand-built warn banner: warn_soft, warn_edge, rounded_md, px_3 py_2; margins differ | `message_bar(intent: Warning/Error, text, actions)` (Fluent `MessageBar`) | one look |
| `dock.rs:229-240` device row; `files/rows.rs:132-142` `file_row`; `files/logcat.rs:42-52` `logcat_row` | h ROW_H, pl_2p5, `primary_row` on / `sidebar` off, left edge (1 pt in dock, 2 pt in Files), pr 2.5 vs 1.5 | `list_row_on` + `appearance: Sidebar` (edge bar, `primary_row`) | edge and right padding become one |
| `dock.rs:128-143` `add_menu` `item`, `MENU_ITEM_H` 40 | own `menu_item` copying `menu_item_base`, two lines | `menu_row(..).description(text)` (Fluent `MenuItem subText`) | none |
| `files/rows.rs:298,305` `.opacity(alpha::MUTED)` on a disabled item (route select uses `disabled:opacity-50`) | screen dims by hand | `menu_row` `.disabled(bool)` dims itself | dim amount becomes one |
| `files/rows.rs:126`, `files/logcat.rs:40` `dots.bg(primary_soft())` while the menu is open | painted on the Button by hand | `Btn::popup(open)` paints the open ground | none |
| `settings/logcat.rs:53` (`.gap_1().px_1p5().py_1().rounded_md().hover_bg()`); `browser.rs:558` (`px(14).py(6).bg(..).hover_bg()`); `files/dialogs.rs:150` (`.hover_bg()`) | three paddings, two label gaps for one pressable checkbox row | `checkbox(..).appearance(Row)`: padding, corner, hover, `checked` tint in the kit | logcat gap 4 -> 8; one padding |
| `settings/meta.rs:33` `set-tag-new` | own `input()` styled whole, 22 high | `field` size `Small` (BTN_SM) (Fluent `Input size`) | none |
| `files/filter.rs:17-33` `filter_field` | own field box at ROW_H + `bare_field().h(ROW_H-2).font_family(mono)` (also `otel/traces/list.rs:80` overrides `field_box_on` height) | `field_box_on` with a size (`Small`/`Medium`) | radius md -> lg unless the size sets it |
| `form_index.rs:232` `list_row_on(..).rounded_md()` | corner set by the screen (A row 2 above would add a second) | `list_row_on` is rounded, or a `shape` prop | none |
| `add_dialog.rs:241-276` head and foot; `settings/form.rs:301-312` `foot_bar` | a bar with `py_2p5`, border line, own side padding, round `dialog_foot` or by hand | `dialog_head` / `dialog_foot_bar` (side padding one token) | 24 vs 28 pt becomes one |
| `browser.rs:513,530`, `adb_app.rs:94`, `settings/connect.rs:37` | hand-built "label then control" rows, gaps 6 / 8 / 8 / 10 | `labelled_row` with the label at its own width (`label_w: Option`) | one gap |

## C: one purpose, two looks

| place | now | which should win | visible change |
|---|---|---|---|
| `files/dialogs.rs` `ask_delete` (103), `clash_box` (154), `edit_box` (191, 207), `big_box` (235) vs `name_dialog.rs:137`, `settings/test_foot.rs` dialogs | hand-made button row: left, primary first, gap_1p5 | `dialog_foot` (right, primary last, gap_2) | Files dialogs: buttons move right, order reverses |
| `tab.rs:161` `dev-trust`/`dev-distrust` vs `test_foot.rs:252` `set-test-refuse`/`set-test-trust` | same host-key question: "Trust, Don't trust" vs "Refuse, Trust" | the dialog's order, one pair of words (primary last) | order and word |
| `ssh_fill.rs:243-259` `key_row_in`, `preferred_key_row` | `field()` 28 high beside `btn` `Row` 26, bottom-aligned | `BtnSize::Bar` (28) beside a field | buttons 2 pt taller, edges line up |
| `adb_app.rs:77` app suggestions vs `settings/logcat.rs:242` `set-adb-app-pick-*` | hand-made borderless `row_btn` vs `btn(..).size(Small)` | the `btn` | edge around the suggestions; names no longer mono unless `.mono()` |
| `logcat_advanced.rs:322` Time `segments` `SegSize::Small` | every other segmented choice on Device Settings is `Medium` (kit doc: Medium is Device Settings) | `part()` takes the size: `Medium` on Settings, `Small` in pickers | 2 pt taller there |
| `tab.rs:188` `dev-answer` `field_sm` vs `test_foot.rs:263` `set-test-secret` `field` | the same secret prompt at 26 and 28 | `field` (then its button `Bar`) | 2 pt |
| `files/list.rs:42-70` `sort_head` vs kit `sort_title` (Patterns, Otel) | sorted column: fg_2 + arrow, `pressable`, `cap` | `sort_title`, given an arrow and right alignment | colour of the sorted title |
| `files/selection.rs:73` "Clear" (`btn` Accent Xs) vs `files/transfers.rs:43` "Clear finished" (`link_btn`) | edged accent button vs link | `link_btn` | Clear loses its edge |

## D: hand built

Covered above: shell menu, device status bar and dock footer, transfers head, found-device rows (A); warn banner, sidebar row, two-line menu item (B). Also:

| place | now | should be | visible change |
|---|---|---|---|
| `settings/route.rs:319,321` `set-route-list` | popup and item look written as CSS class strings (`disabled:opacity-50`, not `alpha::DISABLED`) | a kit `select_popup` / item style next to `menu_popup_style` | 0.50 -> 0.55 |
| `files/mod.rs:123` `dev-xdot` | own round view | `dot(theme().primary, size::DOT_SM).absolute()...` | none |

## E: own number

| place | own | token | visible change |
|---|---|---|---|
| `files/mod.rs:48` `XFER_DOT` | 6.0 | `size::DOT_SM` | none |
| `tab.rs:26` `STATE_DOT` (comment: "a notch bigger") | 8.0 | `size::DOT` | 1 pt smaller; keep only if that reason holds |
| `browser.rs:49` `ROW_PY` | 6.0 | `py_1p5()` | none |
| `browser.rs:51` `LIST_PAD_X` | 14.0 | `px_3p5()` / `sp::XL2` | none |
| `files/list.rs:30` `HINT_H` (one `note_line`) | 18.0 | `size::NOTE_LINE_H` | 1 pt |

## Totals

OK, placement: about 48 of the 69 machine hits in `devices/` (flex_1, min_w, self_start, margins between parts, percentage sizes of the Add Device card, `width` / `icon_size` props).

Counts (rows of the tables): A 12, B 12, C 8, D 2 of their own (more are listed under A/B), E 5.

## The three that matter most

1. The three Delete confirmations are accent blue, not `tone(Danger)` (`dock.rs:274`, `meta.rs:103`, `files/dialogs.rs:105`).
2. The Device tab's status bar hand-copies the shell's: its toast drops the note's Undo button (`tab.rs:500`).
3. The Files dialogs build their own button row, left-aligned with primary first, the reverse of every `dialog_foot` dialog (`files/dialogs.rs`).

## Not done

- Nothing was run or looked at on screen; heights and visible changes are read from the code.
- Not read line by line (no UI builders found by grep): `actions.rs` menu (native `popup_menu_at`), `bugreport.rs`, `cmds.rs`, `conn.rs`, `follow.rs`, `reload.rs`, `list.rs`, `edit.rs`, `xfer.rs`, `transfers.rs`, `shell.rs`, `state.rs`, `nav.rs`, `agent_*.rs`, `asks.rs`, `sign_in_ask.rs`.
- The Sign-in dialog that hosts `tab::sign_in` lives in `live/`, `commands/` (not mine).
- `browser.rs` lines 1-150 (connection code) not read.
