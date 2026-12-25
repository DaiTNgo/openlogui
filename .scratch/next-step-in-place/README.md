# The next step shows where the user is looking

Review of 2026-12-25. Owner's principle: when the user acts on a place and a next step needs them, that step appears at that place. The eye does not travel to another part of the window to find it.

Scope: `crates/log_nsh/src`: every centered dialog, every popover, and the notes said through `Ws::say` / `say_with` / `did` / `did_and`. Read in the code only: the app was not run, no distance was measured, and notes were read by their call sites, not one by one in use. `log_gpui` is ignored.

## The main finding

There are two default places for a next step, and neither follows the user:

- **The status bar note** (`ws/toast.rs`, drawn by `shell/status_bar.rs` `toast_view`): the bottom edge of the window, small text, one at a time, gone after 6 s. It carries plain results, but also validation errors, refusals and buttons for the next step.
- **The centered dialog** (`kit/dialogs.rs` `dialog`): 64–120 pt under the window's top, centered across, whatever was pressed.

The app already has the right pieces: `kit::overlay::popover_at`, `kit::notes::message_slot`, inline rename. They are not used everywhere.

## The rule (written down in ADR-0054)

| The next step | Where it goes |
|---|---|
| A short question about one thing (delete it? end it?) | A popover at the control or row pressed |
| A new name | In place of the name |
| What is wrong with something typed | Under that field; the text stays |
| Why a press did nothing, and how to go on | At the control pressed, with the button that goes on |
| A result already visible where the user acted | Nothing more (Undo may stay in the status bar) |
| A result not visible there | Near the control, with its next step (Show in Finder) |
| A form of many fields, or a preview to read | A centered dialog is right |
| Something the user did not start (a Device asks for a password, a background failure) | A dialog or the status bar is right |

"Where the user is" means the pressed control, the row whose menu was opened, or, for a shortcut, the focused element or selected line. A Command run from the palette has no place: there a dialog is right.

## Tickets

| # | What | Severity | Status |
|---|---|---|---|
| 01 | Write the rule down; one kit piece for a note at a control | high | done |
| 02 | Errors of a field said in the status bar | high | ready-for-agent |
| 03 | "Show Traces" and ⌃` with nothing to show answer in the status bar | medium | done |
| 04 | "Use ‹format› for every file?" opens far from the format menu | high | done |
| 05 | Ending a shell asks at the top of the window | medium | done |
| 06 | Rename opens a dialog instead of editing the name | medium | done |
| 07 | Notes that name a next step but give no button | medium | ready-for-agent |
| 08 | M, H and Color… with no text selected | low | ready-for-agent |

02, 04, 05 and 06 need nothing else first. 03 and 08 use the piece of 01.

## Already right: copy these

- Delete Device: a popover at the row or button (`devices/delete_ask.rs`), Cancel focused.
- Rename in Device Files (`devices/fileops.rs` `start_rename`) and of a Highlight Template (`highlight/format_templates.rs` `begin_rename`): in place, the error beside it.
- "Save as new template" (`highlight/panel.rs` `save_card`): the card opens in the panel, with its error under the field.
- "Run /restart on prod-2?" in the Terminal (`live/console/panel.rs` `confirm_row`): takes the prompt's place and the focus.
- A failed transfer: Retry on its own row; a finished download: Show in Finder on its own row (`devices/files/transfers.rs`).
- Test in Add Device: status beside the button, details in a popover above it (`devices/settings/test_foot.rs`).
- No telemetry inside the Traces tab: `empty_view` has the button in the middle of the empty tab.

## Looked at and left alone

- Undo in the status bar after Bookmark, Marker, Filter and Highlight changes. The result shows where the user acted, Undo is optional and ⌘Z does it. CONTEXT.md rule 49 says so for Bookmarks.
- "Focus on pattern" from the details stays on Patterns with a note and Undo: confirmed by the owner 2026-12-25 (`patterns-ux`).
- "Name this Device" after Add: owner's layout (2026-12-21); it opens over the form being filled.
- Edit Remote File, Edit Live Glob, Edit Logcat, Compare, Copy / Paste View Settings: forms or previews.
- Sign-in, host key, multi-line paste: security questions that must interrupt.
- Delete, name clash and edit conflict in Device Files: a card in the middle of the Files panel, so inside the region being used.

## What the sources say

- NN/g, [Change Blindness](https://www.nngroup.com/articles/change-blindness-definition/): people miss changes away from their focus of attention, errors and notifications included. Put the new element next to that focus.
- NN/g, [Fitts's Law](https://www.nngroup.com/articles/fitts-law/): put a control near where the pointer most likely is; a contextual menu opens at its label.
- NN/g, [Errors in forms](https://www.nngroup.com/articles/errors-forms-design-guidelines/): the message goes beside the field, and not only in a tooltip.
- GitHub Primer, [Accessible notifications](https://primer.style/accessibility/toasts/): advises against toasts. Far from the trigger, the link between the two is lost, and on a large or magnified screen the toast may be out of view.
- Microsoft, [Flyouts](https://learn.microsoft.com/en-us/windows/apps/design/controls/dialogs-and-flyouts/flyouts): attached to a control, closed by a press outside.
- WAI-ARIA, [Modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) and WCAG [2.4.3](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html): the focus enters the dialog and returns to what opened it. They cover keyboard order, not visual place.
- Our own `nsh-design-guides`: "show the result near the object that changed", "place help or validation next to the field it describes", "show the result near the action".

Apple's HIG page on popovers could not be read (title only), so nothing here rests on it.

## Skills on GitHub

None of the five looked at is about this principle.

| Skill | What it has on it |
|---|---|
| [design-ux](https://github.com/sickn33/antigravity-awesome-skills/blob/main/skills/design-ux/SKILL.md) (MIT) | The closest: "controls sit near where the task leaves the cursor"; an object's properties beside it, not in a far panel |
| [design-critique](https://github.com/webiscorp/designskill-open/blob/main/skills/design-critique/SKILL.md) (MIT) | Fitts's Law sign "important buttons far from current focus area"; inline in place of non-contextual modals |
| [ux-heuristics](https://github.com/wondelai/skills/blob/main/ux-heuristics/SKILL.md) (MIT) | Nielsen + Krug; that feedback exists, not where |
| [staff-designer](https://github.com/alantippins/staff-designer) (MIT) | Undo, feedback after async work; not where |
| [ux-audit](https://www.skills.sh/mblode/agent-skills/ux-audit) | For React / Next.js; only its introduction could be read |

Recommendation: install none. `nsh-design-guides` and `checklist-design` are already here, and the rule of ticket 01 is more exact for this app.
