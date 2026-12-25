# 0054. The Next Step Appears Where The User Acted

## Context

A press made the app ask something, or say why nothing happened, and it did so far from the press: a dialog near the top of the window, or small words in the status bar that go after 6 seconds. People miss changes away from where they look (change blindness), and the way there and back costs time (Fitts's law).

## Decision

What needs the user next shows where they acted: at the control pressed, the row whose menu was opened, the field typed in, or the pointer for a context menu with no row.

| The next step | Where it goes | Kit |
|---|---|---|
| A short question about one thing (end it? every file?) | At the control or row | `question_at`, `question_card` |
| A new name | In place of the name: Enter and a press elsewhere keep it, Esc puts the old one back | a field in the row |
| What is wrong with something typed | Beside that field; the text stays | `message_slot` |
| Why a press did nothing, and how to go on | At the control, with the button that goes on | `note_at` |
| What to know while typing | Under the field | `hint_at` |
| Why a Command of the palette has nothing to do | Under its row, the palette stays open | `Command::refuses` |

- **A question's safe button has the focus.** Enter pressed by mistake loses nothing; Esc and a press outside are the safe answer too.
- **A note takes no focus and moves nothing.** With no button it goes after 6 seconds; with one it stays until Esc or a press outside.
- **Said once.** What is said at the control is not said in the status bar too.

These stay as they are:

- A centered dialog for a form of many fields, a preview to read, or a sign-in.
- A dialog or the status bar for what the user did not start: a Device asks for a password, a background failure.
- The status bar for Undo of a result already visible where the user acted.
- A dialog when a Command has no place of its own: run from the Command Palette or by an agent.

## Consequences

- An action that asks takes its place (`Place`, `EndFrom`, an `ElementRef`) from the caller.
- An `ElementRef` is not tracked: a row that may be made again draws its question inside itself.
- A refused field says why under itself, in a line whose height is kept.
- A note in the status bar that names a next step has the button that does it. One about work that can be lost stays until it is seen to (`Ws::say_until`).
