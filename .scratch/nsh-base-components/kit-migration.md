# Moving the features onto the kit (one agent per group of folders)

Repo: the worktree `/Users/dnt/workspace/log_gpui/.claude/worktrees/kit-components`, branch `claude/kit-components`, crate `crates/log_nsh`. Never touch the
main checkout. Read first: `kit-api.md` beside this file, then the code in `crates/log_nsh/src/kit/{buttons,chips,cards,check_rows,fields,headings,notes,overlay}.rs`
(it compiles; it is the truth), then tickets 10, 11, 13-18 here and `.scratch/ui-behaviors/issues/03-*.md` for the places named in your folders.

## What to do in every `.rs` file of your folders
1. A text button drawn by hand, and every `devices::tab::button` / `button_live` / `button_face` -> `btn(..)` (`.size(BtnSize::Row)` keeps their height). A press that checks `if can` -> `.enabled(..)`. A Save that is only painted off -> `.enabled(..)` too.
2. An icon button by hand (`box_btn`, `inner_box_btn`, `field_btn`-like, bare `view()` with an icon and `on_press`) -> `ibtn(..)` or `mark_btn`. Text characters used as icons (`↺ × + − ▾ ✓ ←`) -> Lucide, only names already listed in the Icons section of `CONTEXT.md` (a test checks); none fits: leave it and report.
3. `input()` by hand -> `field()`, `field_sm()`, `bare_field()` with `.error_when` / `.words()`; keep value, handlers, label, placeholder, test id, width. A field with a purpose-made height or paint (Terminal prompt, the query field with paint under its text, a text area) stays, with a one-line reason in its comment.
4. Chips -> `choice_chip`, `action_pill`, `removable_chip`, `pill`, `chip`.
5. Small text by hand (`text(..).font_family(sans()).text_xs()`, `ui(..).whitespace_normal().text_xs()` in a hint color) -> `note` / `note_line` with a tone; local `hint` / `caption` / `note` / `line` helpers go. Hints become `NoteTone::Hint`. A line that must keep its room -> `message_slot`. "Nothing here" -> `empty_state`.
6. Headings, label left / over a control -> `heading`, `dialog_title`, `section_head`, `labelled_row`, `labelled`.
7. Cards, popover cards, dialog cards -> `card`, `popover_card`, `dialog_card`, `dialog_foot`; local `CARD_W/CARD_PAD/BACKDROP_TOP` that equal a `size::DIALOG_*` go; widths near one (400 -> `DIALOG_MD`) take it.
8. A row with `switch_in_row` / `checkbox_in_row` + `press_of` / `run_of` -> `switch_row` / `tick_row` / `tick_row_in`. If the control is not first in its row, keep the shape but add `.focusable(false)` to the row and drop the row's own role and state.
9. A dropdown's trigger -> `select_trigger`; a menu's choice rows -> `menu_choice_row`.
10. Remove local constants and `// token-ok` marks that nothing needs any more. Add none.

## Rules
- Behaviour, texts, test ids and labels stay exactly as they are (headless tests find things by them). Look may change only by a point or two, or where a ticket asks for one look instead of several.
- A test id must stay on an element a test can press. `on_press` of the kit builders takes `Fn()`; a handler that needs `PressEvent` for the pointer position uses `on_press_at`.
- Do not wrap a whole form in a `dynamic` just to pass a plain bool. `enabled` / `on` are closures: read signals in them.
- Leave: the log grid, Column Header, rulers, Ruler Lens, Trace waterfall bars, sidebar tree shape, Bottom View drag, tab bar tabs, Terminal, QR code, `segments`, nsh-base components already in use, list rows with their own content.
- Edit only files in your folders. Not `kit/`: when the kit lacks something, leave that place as it is and report it (what, where, how many places). A local builder other folders use (grep) keeps its name for now: make its body call the kit, and report it so the lead can remove it.
- Several names here (`note`, `field`, `card`, `heading`, `line`) may clash with local functions: a local item wins over the `kit::*` glob silently, so remove or rename the local one, and check that no file has a second glob with the same name.
- Remove imports you no longer use. No reformatting, no unrelated change. Comments in plain English, short, only the why.
- Do NOT run cargo (no build, check, test): other agents work in the same worktree and the lead compiles afterwards. So check every signature in the kit source, and types: builders return `View`; `field()` returns `Input` (chain Input's methods before turning it into a child).
- Commit only your files, by explicit path (`git add <paths>`; never `-A`, never stash, never switch branch): one or two commits, message `log_nsh <area>: built from the kit (nsh-base-components 10-18)`, last line `Co-Authored-By: Claude <noreply@anthropic.com>`. Index locked by another agent: wait and retry. Do not push.
- Do the whole list for the whole of your folders; do not stop at the easy ones.

## Report (short)
What the kit lacked (place, need); what you left by hand and why; local builders kept for other folders; compile doubts with file:line.
