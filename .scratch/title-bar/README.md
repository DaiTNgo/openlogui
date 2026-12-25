# The title bar says where the user is and what they can do there (2026-12-25)

Today the title bar shows the Project (or the app's own name), the Log Space, `static` / `live`, a `⇧⌘P` button and the gear. The two names light up under the pointer and do nothing when pressed.
Research, with sources: `docs/research/title-bar-content.md`.

| Ticket | What | Blocked by |
|---|---|---|
| 01 | The title follows the tab shown; no app name, no `static` | none |
| 02 | A press on the Log Space's name opens its menu | 01 |
| 03 | The Command Palette finds Log Spaces and Recent Opens; its button gets an icon | none |
| 04 | Transfers show in the title bar while their own place is out of sight | 01 |
| 05 | The percentage starts over; a failure is hidden while another runs | none |
| 06 | The Transfers item belongs to `devices/`, one chip for both bars | 05 |
| 07 | The palette's places with less machinery; a renamed Archive listed twice | none |
| 08 | The title can name the wrong Project; crumbs built twice; thin tests | none |
| 09 | Rename… from the title bar edits the name in place (ADR 0054); in main (3639cd6d) | none |

01 to 08 are in main (cbb13d3a), 09 too (3639cd6d). 05 to 08 come from its review of 2026-12-25. Left: dragging the window by hand (02), and a look at the title bar in the app, light and dark.

01, 02 and 04 all change `shell/title.rs`: one after another. 03 is mostly `palette/`; its button is one edit in `title.rs`.

## What goes where

| Place | Answers | Holds |
|---|---|---|
| Title bar | Which log is open, what can be done to the whole of it | Name, Rename…, Log Format |
| Top bar of the log tab | Which lines are looked at | Search, Go to time |
| Status bar | How things stand now | Errors, Static / Live (a press on the Live state opens Sources), Follow |

## Not in this work

- Sources: it stayed under ⋯ on the top bar (2026-12-23) until 2026-12-25, when it moved to the Live state in the status bar. The state is its summary, people open it mostly when a connection is lost, and ⋯ held nothing else.
- **No wide search field in the middle.** Microsoft asks for a 48 px title bar with one (ours is 34 pt), Apple puts search at the trailing edge, and it would sit right above the log's own Search. Look again only if people still do not find the palette after 03.
- No error counts, Follow, dock buttons or agent state: each has its place already.
- No Back / Forward: the app keeps no history of places.

## Holds for every ticket

- The title bar stays `TITLE_BAR_H` high. Empty parts of it still drag the window, also on Windows with the caption buttons on the right.
- Nothing moves on hover. Nothing is cut or overlaps at the window's least width, 720 pt.
- Components from `kit/`, sizes and colors from tokens. Check light and dark.
- Run only the related tests, and `scripts/check_layout.sh`.
- The ticket that changes a behavior changes its sentence in `openspec/specs/` and `CONTEXT.md`.
