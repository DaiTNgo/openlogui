# Style review: shell/, view/, bottom/, focus/, filter/, highlight/, marks/, inspector/, otel/

Paths are under `crates/log_nsh/src/`. Read from code only (no app run). Other agents were editing (`view/bar.rs`, `shell/start.rs`, `kit/` are modified), so check the test id or function if a line has moved.

## A. A prop or kit component exists

| # | Place | Now | Should be | Visible change |
|---|---|---|---|---|
| A1 | otel/traces/list.rs:25, 80 `head` (`otel-filter`) | `bare_field` in `field_box_on(move \|\| false)`, `.h(BTN)`, own mono font | `field_sm()` (mono) with `.flex_1().max_w(..)` | gets a focus ring (now it can never show one); 24 -> 26 pt, corner lg -> md |
| A2 | view/bar.rs ~157 `go_to_field`, the ctrl+g cap | `view().px_1().rounded_sm().border_1()` + faint mono | `key_cap(key_label("ctrl+g"))` | dock-gray fill, muted instead of faint text |
| A3 | marks/bookmarks.rs:70 `target_strip` ("Esc"); shell/left_dock.rs:561 `open-files` (mod+o) | `mono(..).text_xs().text_color(faint)` | `key_hint(..)` | none |
| A4 | focus/patterns.rs:1032 `patterns-since-menu` | `pressable()` + primary text | `link_btn("Since…", ..).popup(..).on_press_at(..)` | gets the 22 pt box and side padding |
| A5 | filter/panel.rs:147-160 `filter-by-column` | hand row: `.on_press` view, plus icon, primary text; no hover, no pointer role | `link_btn("Filter by column", ..).icon(Lucide::Plus)` | hover ground; the + moves off `ADD_X` |
| A6 | view/grid/header.rs:74 `{id}-hidden` | `pressable().h(BADGE_H).px_1p5().rounded_md()` | `link_btn(..).size(BtnSize::Xs)` | 18 -> 20 pt |
| A7 | shell/status_bar.rs ~143 `log-format`; filter/panel.rs:488 `filter_chip` (`filter-chip`) | `pressable()`/`row_btn()` with `px_2 py_0p5 rounded_md` | `btn(..).appearance(Subtle).size(Xs)` (chip: `.tone(Accent).icon(Funnel)`) | side padding 8 -> 6 pt; paused chip fg_2, not faint |
| A8 | shell/right_dock.rs:353-356 `scope-name` | `field_sm().border_color(theme().ring)` (always lit), mono | `field_sm().words().auto_focus(true)` (as the Highlight Template name fields) | gray edge when not focused; sans |
| A9 | otel/traces/waterfall.rs:41 `otel-no-trace`; shell/bottom_view.rs:759 `window-*-none` | `ui(..)` faint with `p_2p5`/`p_4` | `empty_state(.., NoteTone::Hint, id, vec![])` | centered, hint color |
| A10 | view/focus_lines.rs `empty_notice` (`fp-notice`) | hand column (note + button at `NOTICE_TOP`) | `empty_state(..)` with the button | centered in the pane (optional) |
| A11 | shell/tab_bar.rs:206 loading dot | `view().w_1p5().h_1p5().rounded_full().bg(primary)` | `dot(theme().primary, size::DOT_SM)` | none |
| A12 | otel/traces/waterfall.rs:152 `otel-span-*` | `list_row_on(..).px_2().gap_1p5()` | delete both: they are the defaults | none |

## B. A prop or preset is missing

| # | Proposal | Places | Visible change |
|---|---|---|---|
| B1 | `remove_btn(name, id)` preset (like `more_btn`), or make an `Xs` icon button default to `ICON_XS`. All write `.size(Xs).icon_size(ICON_XS)` (most also `.no_tip()`) | filter/panel.rs:137, 269, 330; marks/bookmarks.rs:192, 215; marks/markers.rs:813; highlight/panel.rs:813, 822 | none |
| B2 | `checkbox`/`switch` with a label: a `row` prop (ours; Fluent has none), values `Row` (26) / `Small` (22): height, `rounded_md`, hover ground, gap | shell/right_dock.rs:57-62, 186-191, 271-276; filter/panel.rs:469-473 `value_row`; view/share.rs:559 `part_row` | none if the values match today |
| B3 | A dock dot-button preset `dock_btn(icon, name, id, on)` = `.size(Medium).appearance(Transparent).checked(on).no_tip()` | shell/status_bar.rs:47, 68 (the closure `dock` is written twice), 163, 172; shell/right_dock.rs:118, 132; also devices/, live/ (other screens) | none |
| B4 | `select_trigger` size (Fluent `Dropdown size`: `small` = `BTN_SM`, `medium`) | highlight/panel.rs:108 `hl-template` (see C1) | 28 -> 22 pt |
| B5 | Field size `small` (`BTN_SM`) and an "active" edge (Fluent `Input size`) | filter/panel.rs:65-83 `time_field` (see C2) | none |
| B6 | `btn` `icon_position: Before \| After` (Fluent `iconPosition`), for a text button with a trailing chevron | shell/right_dock.rs:324 `scope-saved` (`row_btn`, primary text + chevron) | hover box only |
| B7 | A flush (no side padding) `link_btn`: both override `.px_0p5()` | shell/right_dock.rs:86 `cols-show-all`; view/bar.rs ~451 `scope-chip-drop` | none |

## C. One purpose in two looks

| # | Places | Difference | Should win |
|---|---|---|---|
| C1 | highlight/panel.rs:108 + :554 (panel head of Highlights) | template picker is `SMALL_BAR_H` (28), "New rule" beside it is `BTN_SM` (22), in a 32 pt head | 22: the head's buttons use it |
| C2 | filter/panel.rs:65 `time-from`/`time-to` vs focus/patterns.rs:1023 `patterns-since` and every `field_sm` | same time input: hand `input()` 22 pt, error edge `destructive`, **no focus style**; kit: 26 pt, `error_edge()`, ring on focus | kit: `error_edge()` and ring (keep the lit edge while set) |
| C3 | marks/bookmarks.rs `card_line`/`card_head` vs shell/bottom_view.rs:310-328 (tab ×) vs shell/tab_bar.rs:240 `close_box` | tab ×: tab bar is `ibtn` 18 pt box, 8 pt faint glyph; Bottom View is hand built (D1) 16 pt, 9 pt muted glyph, `rounded_sm` | `close_box` (the kit button) |
| C4 | filter/panel.rs:298-364 `fisland-*` vs shell/right_dock.rs:370-411 `sisland-*` | the same column island written twice: `mt_1p5` vs `mt_1`, head line when open vs none, name `min_w(0)` vs none | one kit/shared component, the Filter's look (D2) |
| C5 | Cards in the right dock: filter islands, right_dock islands, filter/panel.rs:164 `filter-pick`, highlight/panel.rs:251 `hl-diff-panel` vs highlight `hl-new`/`hl-save-card` (`card()`) | `rounded_md` vs `rounded_lg`; `sizes.rs` says cards and menus are `rounded_lg` | `rounded_lg` (give `card()` a compact, unpadded form) |
| C6 | filter/panel.rs:174, 202 `fpick-*`, :251 `{prefix}-pattern-*` | list rows of 24 pt (`BTN`); the other dock rows are `ROW_H` 26 | `ROW_H` |
| C7 | shell/right_dock.rs:69 `col-time`; highlight/panel.rs:281 `hl-diff-*`, :756 `hl-row-*`; marks/markers.rs:796 `hl-text`; focus/patterns.rs:780 `patterns-hidden-*`; otel/traces/detail.rs:157, 170, 194 | hand-built 26 pt rows: inset `mx_1p5`/none, `rounded_md`/square, `px_2`/`pl_1 pr_1p5`/`pl_3p5`, `gap` 1.5/2 | a kit `row()` (not selectable, grows with `min_h`) beside `list_row_on`, with its look |
| C8 | Section captions: marks/markers.rs:789 `hl-texts` and shell/right_dock.rs:173 `cols-detected` (faint), filter/panel.rs:244 "Patterns" (foreground), highlight/format_templates.rs:181 (`cap`) | three looks | `cap()` |
| C9 | Inline "Cancel": highlight/panel.rs:439 (accent) vs highlight/format_templates.rs:253 (`tone(Neutral)`) | two looks | Neutral for Cancel |
| C10 | Rule color mark: highlight/panel.rs (square 12 pt, D3) vs highlight/format_templates.rs:~285 (`dot`, 7 pt) | two shapes for a Highlight Rule's color | the square |
| C11 | Empty-dock hint inset: highlight/panel.rs:575 (`HINT_X` 18, `pt_2p5`) vs shell/left_dock.rs:266 (`px_3p5 pt_2p5`, 14) | two insets | 14 (step builder) |

## D. Hand built

| # | Place | Should be | Visible change |
|---|---|---|---|
| D1 | shell/bottom_view.rs:310-328 `tab_of` close × | `ibtn(X, "Close tab", id).box_size(..).in_row().no_tip()` (then `.drag_value`), as `close_box` | as C3; gets a focus ground and kit hover |
| D2 | filter/panel.rs:298-364 and shell/right_dock.rs:370-411 | one accordion island component | none / as C4 |
| D3 | Color square `view().w(ICON_SM).h(ICON_SM).rounded_sm().bg(c)`: highlight/panel.rs:288, 643, 695; marks/markers.rs:808 | kit `color_mark(color)` beside `dot` | none |
| D4 | Drop insertion line `absolute().left_1().right_1().h_0p5().bg(primary)`: highlight/panel.rs:833; shell/left_dock.rs:411, 439 | kit `drop_line(below)` | none |
| D5 | Drag previews: shell/left_dock.rs:74 `space_preview`, highlight/panel.rs:631 `rule_preview`, shell/bottom_view.rs:123 `drag_preview` (`rounded_sm`, `py_1`, opacity .95; the others `rounded_md`, `ROW_H`) | kit `drag_card(content)` | the Bottom View one matches the others |

## E. Own numbers

| # | Place | Now | Token | Visible change |
|---|---|---|---|---|
| E1 | focus/patterns.rs:1046, 1050 `head` | `ROW_H + 2.0`, `ROW_H + 6.0` | `SMALL_BAR_H` (28), `TAB_BAR_H` (32) or a padding step | none |
| E2 | marks/bookmarks.rs:32 `GAP_ROW_H` | 16.0 | `size::LINE_XS` | none |
| E3 | filter/panel.rs:34 `TIME_ROW_H` | 28.0 | `size::SMALL_BAR_H` | none |
| E4 | shell/right_dock.rs:16 `ON_DOT` | 5.0 (comment: smaller than `DOT`) | `size::DOT_SM` (6) | 1 pt larger |
| E5 | view/bar.rs ~145 `go-to-time-go` | `.opacity(0.6)` | `alpha::INACTIVE` | none |

## Counts

A 12, B 7, C 11, D 5, E 5. OK placements: about 30 of my 74 lines in `style-hits2.txt` (margins, `flex_1`, `min_w(0)`, `w_full`, button box/icon size props on tabs and fields); approximate, not tallied line by line.

## The three that matter most

1. Two hand-built fields set no focus style, so no ring: the Traces filter (A1) and the Filter's From/To time fields (C2).
2. The Bottom View's tab × is hand built and differs from the tab bar's (C3, D1).
3. The right dock's column island is written twice with differences, and its cards use two corner radii (C4, C5, D2).

## Not covered

- Drawings skipped as told: grid rows, gutter, rulers and lens, waterfall bars and lanes, spark lines, export pictures.
- Only searched, not read through: `view/` actions, cmds, nav, columns, agent_groups; `focus/tabs.rs`; `focus/patterns.rs` above line 640; `marks/` markers, export, actions, selection (except the Text Highlights section); `bottom/` (no screen drawing found there).
- Not checked in the running app; `search/`, `live/`, `settings/` widgets that these screens embed are another screen's.
- Kit note: `ui(..).text_xs()` is redundant in many places here (`ui` is already `text_xs`), and inspector/band.rs adds `.font_family(sans())` to `ui`; harmless today.
