# Preview Tab: looking at something does not leave a tab behind

Status: ready-for-agent
Found: 2026-12-25, by the user; the source read at 69215aa8. Nothing was run or measured.

## What goes wrong

Every press in the left dock adds a tab that stays. Looking through ten Log Spaces, Devices or Commands leaves ten tabs to close.

- A Log Space or one of its files: `spaces::show::activate` inserts a tab when there is none for it.
- A Device: one click opens its tab on Settings (`devices::conn::open_settings`).
- A Command: one click opens its editor (`commands::actions::open_tab`).

VS Code answers this with a preview tab: one at most per editor group, its name in italics, replaced by the next thing looked at (`docs/research/file-picker-mobaxterm/peer_apps.md`).

## Decisions

The user, 2026-12-25: a Preview Tab for logs, Devices and Commands.

The rest was set while writing these tickets, following VS Code where it has the case:

- **One Preview Tab for the whole tab bar**, whichever kind it shows. A Device looked at replaces a log looked at.
- **Only a press on a row of the left dock previews.** Open Files, a drop, Follow, Recent Opens, the Command Palette, something just created, a link in a page and an agent open a kept tab, as today.
- **What already has a tab shows that tab**, kept or preview, and the Preview Tab stays where it is.
- **It becomes a kept tab** by a double click on the tab, a double click on the row, a drag, "Keep Tab", or by work done in it (tickets 02–04).
- **Replacing never loses or stops anything, and never asks.** A Preview Tab that holds work when it is about to be replaced is kept instead, and the new one opens beside it. This guard stands besides the triggers above.
- **A Live Log Space always opens kept**, its File Views too: opening it starts reading, and closing its last tab stops it.
- **The double clicks of the dock stay**: a Device connects, a Command runs. Both keep the tab.
- **Settings, a Log Format and a Compare are never previews.**
- **No setting to turn it off**, in line with the trimmed Settings. Look again if someone asks.

## The price, taken knowingly

A Static Log Space replaced in the Preview Tab lets its lines go, as a closed tab does; today it stays a Warm Tab. Going back reads it again (from the Index Cache when that is on). Ticket 01 measures this.

## Turned down

- **Double click to open, as JetBrains does by default**: a double click on a Device or Command already means connect or run, and one click would then show nothing.
- **One Preview Tab per kind**: up to three italic tabs, and no rule a user could guess.
- **Asking before a replace**: a question for a look at something.

## Tickets

01 the Preview Tab, for logs · 02 work in a log keeps its tab · 03 Devices · 04 Commands · 05 every tab has a right-click menu.
01 and 02 go into main together: with 01 alone, a replace drops a Search and Focus Tabs. 05 needs nothing and can go first. 03 and 04 need 01 and 05, and can be done side by side.
