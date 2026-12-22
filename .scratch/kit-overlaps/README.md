# Kit builders with the same purpose (review 2026-12-22)

Tickets `nsh-base-components/10`-`19` moved every look into `crates/log_nsh/src/kit/`. They kept the old short forms beside the new
builders, so the kit now has several ways to one thing. See them side by side: `log_nsh --widget-book` (debug build), "Only overlaps".

Method: source read at `1e5178ea`, call sites counted by grep outside `kit/` (can be off by a few), and the Widget Book looked at on
screen in the light Theme. Tickets 01-06 are done (2026-12-22, two boxes of 03 open); 07 is not started. The numbers below are from before.

**Decision (2026-12-22): one component with props.** Another look is a prop; only another behaviour is another component. Four components
take the place of about 23 builders; their props are in `api.md` (accepted 2026-12-22):

| Component | Takes the place of (calls) | Why it is its own | Ticket |
|---|---|---|---|
| Button | `btn` 143, `ibtn` 33, `text_btn` 47, `bar_btn` 12, `accent_link` 9, `soft_toggle` 9, `text_btn_in` 7, `choice_chip` 6, `icon_btn` 5, `action_btn` 4, `action_btn_state` 4, `small_icon_btn`, `mark_btn`, `action_pill` 1 each | one action, or itself on or off | 01, 02, 03 |
| Segments | `segments` 14 (stays) | takes a list, one is on, arrow keys move it | 03 |
| Switch | `switch_row`, `switch_btn`, `switch_in_row` 3 each | its own role; the text beside it is pressed too | 04 |
| Checkbox | `tick_row` 13, `checkbox` 3, `tick_row_live` 2, `checkbox_in_row` 2, `tick_in_row` (kit only) | the same | 04 |

The rest:

| Purpose | Today | Ticket |
|---|---|---|
| Menu row | `menu_row` 11, `menu_choice_row` 3, `menu_check_row` 1: on one base | 05 |
| Surface, bar, heading | `card` / `popover_card` / `dialog_surface`, `small_bar` / `small_toolbar`, `heading` / `dialog_title`: one base each | 06 |
| In features | one-line wrappers and second copies | 07 |

Not doubles, though they look close: `note` (wraps), `note_line` (one line) and `message_slot` (keeps its room); the three hover grounds
(a control, a dense list, a control in a row that has its own hover); `more_btn` and `chevron_btn` (presets of Button);
`note_btn` (reports the keyboard focus).

Order: 01, then 02 with 03; 04, 05 and 06 stand alone (05 uses the box of 04); 07 is last. 03 changes what users see; the others should not
move anything by more than 2 pt.
`tests/views/widget_book.rs` fails if a builder is missing from the book; take a removed builder out of `src/kit/book/pages.rs` too.
