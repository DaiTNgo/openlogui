Status: needs-triage

# PRD: One icon, one meaning

Source: icon review of 2026-12-20 (read of `crates/log_nsh/src`, nothing measured at runtime, no code changed).

## Problem Statement

The app draws about 70 icons from six places, and the same picture is used for different meanings while one meaning is drawn by several pictures. A person who learns "this icon opens Commands" meets it again as "Options" and as "Command Palette". Two icons are literally the same path. Three different eyes mean three different things.

## Where icons live today

| Place | What | Count |
| --- | --- | --- |
| `kit.rs` `ic` | the shared set | 33 (1 unused: `EXPAND`) |
| `devices/files.rs` `tic` | Files toolbar | 17 |
| `devices/dock.rs` `kic` | connection kinds | 4 (+ SSH uses `ic::DEVICES`) |
| `live/ui.rs` consts | Live strips | 6 (`PAUSE PLAY CLEAR MORE LOST BIN`) |
| `bottom/view.rs` consts | Bottom View | 4 (`SPLIT DOCK PLACE EXPORT`) |
| other files | one-offs | 8 (`KEYBOARD PROMPT` palette_ui, `PRETTY_ICON` inspector, `GLOB ZIP` picker_ui, `DROP_ICON` + `TERMINAL` start, `BOTTOM_VIEW` status_bar) |
| text glyphs used as icons | `▾ ▸` patterns_tab, `✓` picker_ui, `×` and `›` terminal | 5 |

## Inventory

Use counts are call sites in `crates/log_nsh/src`.

### Shared set (`kit::ic`)

| Icon | Looks like | Uses | Meanings today |
| --- | --- | --- | --- |
| `SPACES` | folder | 3 | Log Spaces dock |
| `FOLDER` | folder (**same path as SPACES**) | 7 | a folder in lists; Open Folder…; Files panel button; picker dir rows |
| `DEVICES` | server rack | 13 | Devices dock; the SSH connection kind; picker rows for saved Devices and "Connect to user@host"; Import hosts from ~/.ssh/config |
| `COMMANDS` | three sliders | 7 | Commands dock (status bar, Device tab, Terminal button, Commands tab button); **Command Palette** (Start page); **Options** toggle (picker) |
| `GEAR` | gear | 3 | Settings (title bar, Start page); Settings of this Device |
| `SEARCH` | magnifier | 5 | Search field; Settings search; Devices filter; Files "Filter names" |
| `FILTER` | funnel | 4 | Filter panel; Find Filter toggle; Find Filter marker on a Focus Tab; "Filter paused" chip |
| `HIGHLIGHTS` | highlighter | 2 | Highlights panel; Search Highlight toggle |
| `COLUMNS` | three panes | 2 | Columns panel; Files list column menu |
| `EYE` | eye | 3 | **Scope** panel; **Watch** (tab bar and Live bar); (a second eye, `tic::HIDDEN`, means Show hidden files) |
| `RIGHT_DOCK` | box, right strip | 4 | show/hide right dock (main window); show/hide Files/Transfers dock (Device tab) |
| `COMPARE` | two panes | 1 | Compare tab |
| `FILE` | page | 12 | a file; Open Files…; tab file mark; Live sources row |
| `STATIC` | lidded box | 2 | a Log Space of many files; picker "several paths" |
| `COMPUTER` | monitor | 1 | Browse this computer |
| `TERMINAL` | `>_` | 2 | Terminal row in picker; Live Terminal |
| `AGENT` | four-point spark | 3 | "made by an agent" (Bookmarks, Log Spaces, tab group) |
| `PIN` | pin | 3 | pin a command to the Terminal; pinned filter |
| `PLAY` | triangle | 3 | Run a command; **"Result" view toggle** in the command editor |
| `PEN` | pencil | 1 | Edit view toggle in the command editor |
| `PLUS` | + | 13 | add / new tab / Quick Connect / Add Device / bookmark a line in the gutter |
| `CLOSE` | × | 19 | close tab; remove item; clear a field; **hide** a dock group; the "Hide" state of a value; close dialog |
| `CHECK` | tick | 17 | checkbox mark; selected mark |
| `CHEV_DOWN` | v | 16 | open section; drop-down caret; **a Break strip in Live** |
| `CHEV_RIGHT` | > | 10 | closed section |
| `UP` | arrow up | 9 | go to parent folder; **"older lines left the window"** strips in Live |
| `BACK` | arrow left | 1 | Back in the picker |
| `COPY` | two sheets | 1 | copy Focus Tab lines |
| `GRIP` | six dots | 2 | drag handle |
| `DOTS` | three dots | 1 | More on a command row |
| `CLOCK` | clock | 1 | Go to time |
| `HISTORY` | clock with arrow | 1 | Search History |
| `EXPAND` | corners out | **0** | unused |

### Files toolbar (`tic`)

`UPLOAD`, `DOWNLOAD`, `TRANSFERS`, `NEW_FOLDER`, `NEW_FILE`, `DELETE`, `REFRESH`, `HOME`, `BACK` (chevron), `FORWARD` (chevron), `UP` (**same path as `ic::UP`**), `HIDDEN` (eye), `FOLLOW_CWD` (**same path as `kic::TELNET`**), `SHELL_HERE` (folder + prompt), `LINK` (symlink badge **and** Switch to Wi-Fi), `INSTALL` (package: Install APK), `BUG` (Take bug report).

### Connection kinds (`kic`)

`ADB` phone, `SERIAL` chip with pins, `TELNET` window with prompt, `BROWSER` window with title bar; SSH = `ic::DEVICES`.

### Live strips (`live/ui.rs`)

`PAUSE`, `PLAY` (**a second play triangle, a different path from `ic::PLAY`**), `CLEAR` (circle with slash), `MORE` (arrow up to a bar: Load more), `LOST` (broken line), `BIN` (trash: lines freed; **a near copy of `tic::DELETE`**).

### Bottom View (`bottom/view.rs`)

`SPLIT_ICON` (box with a middle divider: Back to the Bottom View; **looks like RIGHT_DOCK**), `DOCK_ICON` (window over window: group is in its own window), `PLACE_ICON` (four corners: place menu; CONTEXT.md calls it "a maximize sign that resizes nothing"), `EXPORT_ICON` (arrow up out of a tray: Export bookmarks).

### One-offs

`KEYBOARD` (palette shortcut rows), `PROMPT` (**same path as `ic::TERMINAL`**, palette input), `PRETTY_ICON` (braces), `GLOB`, `ZIP`, `DROP_ICON` (file with arrow down: Start hero), start's own `TERMINAL` (**third copy of `>_`**), `BOTTOM_VIEW` (box with a bottom strip).

## Findings

### A. Identical pictures with different meanings (exact path match)

1. `ic::SPACES` = `ic::FOLDER`. A Log Space and a folder are the same icon in the same list (picker, Start page, docks).
2. `kic::TELNET` = `tic::FOLLOW_CWD`. The Telnet kind and "Files follows the Shell's folder" are one picture.
3. `ic::TERMINAL` = `palette_ui::PROMPT` = `start::TERMINAL`. One prompt, three definitions; the Command Palette's input shows the Terminal icon.
4. `ic::UP` = `tic::UP`. Same path defined twice.

### B. One icon, several unrelated meanings

5. Sliders (`COMMANDS`): Commands dock, Command Palette, Options. Commands, Palette and Options are three different things in CONTEXT.md.
6. Eye: Scope panel (drops lines at ingest), Watch (keeps reading a tab), Show hidden files (`tic::HIDDEN`, a slightly different eye).
7. `tic::LINK`: a symlink badge on a file **and** the Switch to Wi-Fi button.
8. `PLAY` as "Result" in the command editor: it does not run anything, and the Run button next to it uses the same icon.
9. `UP` in Live strips: "older lines left the window", "Extended", "Generation"; and in Files, "go to the parent folder". `MORE` (arrow up to a bar) is Load more for the same strips.
10. `CHEV_DOWN` as the Live Break strip icon; elsewhere it only means open / drop-down.
11. `CLOSE` for hide (dock group header), remove (list rows), clear (fields), close (tabs, dialogs), and the "Hide" state of a value (a × inside a checkbox).
12. `RIGHT_DOCK` for two different docks (main right dock; the Device tab's Files/Transfers dock), and `SPLIT_ICON` (Back to the Bottom View) is nearly the same box.
13. `COLUMNS` for the Columns panel and for the Files list's column menu: fine, but the Bottom View's "equal columns" has no icon of its own and `COMPARE` is also "two panes".

### C. One meaning, several pictures

14. Play triangle: two paths (`ic::PLAY`, `live::PLAY`).
15. Trash: `tic::DELETE` and `live::BIN`.
16. Back: `ic::BACK` (arrow ←, picker) and `tic::BACK` (chevron, Files).
17. Right chevron: `ic::CHEV_RIGHT` and `tic::FORWARD` (same shape, other size).
18. Export vs Upload: `EXPORT_ICON` is an arrow up out of a tray (save to disk); `tic::UPLOAD` is an arrow up over a line (send to Device). Opposite directions of travel, near-identical pictures.
19. Place / maximize: `PLACE_ICON` is a maximize sign and `ic::EXPAND` (never used) is also "bigger". `PLACE_ICON` opens a Move/Split menu and resizes nothing.
20. History: CONTEXT.md says "the clock icon in the field" but the field uses `HISTORY` (clock with arrow); the clock proper (`CLOCK`) is Go to time. Two clocks, one doc sentence.

### D. Structure

21. Icons are defined in 6 places with 4 naming schemes (`ic::`, `tic::`, `kic::`, bare consts). Nothing stops a new duplicate.
22. Text glyphs `▾ ▸ ✓ × ›` act as icons and ignore icon size, stroke and color rules.
23. `ic::EXPAND` is dead.

## Proposed vocabulary

Rules:

1. One meaning, one icon; one icon, one meaning. A family (Files / Folder / New folder) shares a base and adds a modifier.
2. All icons live in `kit::ic`, grouped by role; no path string outside it. Connection kinds and Files tools are groups of it, not separate modules.
3. Chevrons and × only mean what the table says; they never stand in for another meaning.
4. No text glyph is an icon (`▾ ▸ ✓ ×` become `CHEV_DOWN CHEV_RIGHT CHECK CLOSE`). Key labels (`↵ ⌘ ⇧ ↑↓`) stay text, they are key names.
5. A test fails when two icons share a path.

### Objects (what a thing is)

| Meaning | Icon | Change |
| --- | --- | --- |
| Log Space | **new**: stacked sheets | `SPACES` stops being a folder |
| Folder | `FOLDER` | only folders |
| File | `FILE` | keep |
| Static (many files) | `STATIC` | keep |
| Archive | `ZIP` | keep, move into `ic` |
| Glob / pattern path | `GLOB` | keep, move into `ic` |
| Device (category) | `DEVICES` rack | keep |
| Device, SSH kind | **new** `SSH` | `kind_icon(Ssh)` stops being the category icon |
| Device, ADB / Serial / Telnet / Browser | `ADB SERIAL TELNET BROWSER` | keep |
| This computer | `COMPUTER` | keep |
| Agent-made | `AGENT` | keep |
| Compare | `COMPARE` | keep |

### Docks and panels (where it lives)

| Meaning | Icon | Change |
| --- | --- | --- |
| Log Spaces dock | the new Log Space icon | |
| Devices dock | `DEVICES` | |
| Commands dock | **new**: list with a play mark | `COMMANDS` stops being sliders |
| Command Palette | **new** (a box with a search bar; not ⌘, Windows users) | no longer `COMMANDS` |
| Settings | `GEAR` (title bar, Start, Device tab) | |
| Options / Advanced | `OPTIONS` = the sliders | the sliders move here (picker Options) |
| Right dock (Filter, Highlights, Columns, Scope) | `RIGHT_DOCK` | only the main right dock |
| Files / Transfers dock of a Device | **new**, or a labeled text button | not `RIGHT_DOCK` |
| Bottom View | `BOTTOM_VIEW` | move into `ic` |
| Panel Scope | **new**: a window / bracket pair (what stays in) | not `EYE` |
| Panel Filter | `FILTER` | keep |
| Panel Highlights | `HIGHLIGHTS` | keep |
| Panel Columns | `COLUMNS` | keep |

### Actions (verbs)

| Meaning | Icon | Change |
| --- | --- | --- |
| Search | `SEARCH` | keep |
| Filter / Find Filter | `FILTER` | keep |
| Add / New | `PLUS` | keep (also the gutter's bookmark add) |
| Close tab / dialog | `CLOSE` | keep |
| Remove / clear a field | `CLOSE` (xs) | keep: same glyph, only the tab/dialog case differs by place |
| Hide a group | `HIDE` (eye-off) or text button | not `CLOSE` |
| Delete (file, bookmark) | `DELETE` (one trash) | `live::BIN` goes |
| Clear lines | `CLEAR` | keep |
| Copy | `COPY` | keep |
| Pin | `PIN` | keep |
| Edit | `PEN` | keep |
| Run a command | `PLAY` (one path) | `live::PLAY` goes |
| Show the command's Result | **new** (page with lines) or just the "Edit / Result" words | not `PLAY` |
| Pause / Resume | `PAUSE` / `PLAY` | resume uses the shared `PLAY` |
| Refresh | `REFRESH` | keep |
| More (menu) | `DOTS` | keep |
| Drag handle | `GRIP` | keep |
| Upload to a Device | `UPLOAD` | keep |
| Download from a Device | `DOWNLOAD` | keep |
| Export to a file | **new** (tray with arrow out, to the side) or `DOWNLOAD`-over-tray | must not look like `UPLOAD` |
| Install APK / Bug report | `INSTALL` / `BUG` | keep |
| Place / Move this group | `PLACE` (four arrows or a grab-and-move icon) | not a maximize sign; `EXPAND` deleted |
| Group in its own window | `DOCK_ICON` renamed `WINDOW` | keep |
| Back to the Bottom View | **new** (window arrow back into box) | not `SPLIT_ICON` |

### Navigation and state

| Meaning | Icon | Change |
| --- | --- | --- |
| Open / closed section | `CHEV_DOWN` / `CHEV_RIGHT` | also replaces `▾ ▸` |
| Drop-down caret | `CHEV_DOWN` | keep |
| Back / Forward (picker and Files) | one pair: arrow ← → | `tic::BACK/FORWARD` chevrons go, or the picker takes them; pick one |
| Parent folder | `UP` (one path) | `tic::UP` goes |
| Home folder | `HOME` | keep |
| Older lines / top of the Live Window | **new** `TOP` (arrow up to a bar) | not `UP`; replaces the Live strips' `UP` and `MORE` |
| Load more | `MORE` renamed `LOAD_MORE` | keep |
| Break in Live | **new** (a dashed line) | not `CHEV_DOWN` |
| Lost | `LOST` | keep |
| Checked / selected | `CHECK` | also replaces `✓` |
| Watch (a tab reads on) | `EYE` | keep for Watch only |
| Show hidden files | **new** `HIDDEN` (a dotted file) | not an eye |
| Symlink | `LINK` | keep |
| Switch to Wi-Fi | **new** (wifi arcs) | not `LINK` |
| Files follows Shell folder | **new** (folder with a link-to-prompt) | not `TELNET` |
| Open a shell in this folder | `SHELL_HERE` | keep |
| Go to time | `CLOCK` | keep |
| Search History | `HISTORY` | keep; fix CONTEXT.md ("the history icon") |
| Terminal / prompt | `TERMINAL` (one path) | `PROMPT` and start's copy go; the Palette uses its own icon |
| Keyboard shortcuts | `KEYBOARD` | keep |
| Pretty print | `PRETTY` | keep |

New pictures to draw: Log Space, SSH, Commands, Command Palette, Scope, Result, Export, Place, Back to the Bottom View, Top, Break, Hidden, Wi-Fi, Follow Shell folder, Hide, Files/Transfers dock. That is about 16; everything else is a move or a delete.

## Out of scope

- Redrawing the stroke style, weight or sizes (`ICON_XS/SM/ICON/LG` stay).
- App logo / OLUI mark.
- Tooltips and labels (a few icon buttons have none; that is a separate audit).

## Slices

1. `issues/01-one-icon-registry.md`: move every icon into `kit::ic`, delete the exact duplicates, add the uniqueness test. No visual change except the duplicates that merge.
2. `issues/02-separate-the-clashing-meanings.md`: draw and assign the new icons for sections A and B above.
3. `issues/03-text-glyphs-become-icons.md`: `▾ ▸ ✓ ×` become icons.
4. `issues/05-draw-icons-from-lucide.md`: the whole registry takes its shapes from Lucide (nsh has no icon set, the paths are hand-drawn).
5. `issues/04-write-the-icon-vocabulary.md`: the table above into CONTEXT.md (and an ADR), so new icons are chosen from it. After 05.
