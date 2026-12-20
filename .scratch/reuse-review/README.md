# Duplicate code and nsh features not reused (review 2026-12-20, after the nsh-base 01–09 and clean-01–04 merges)

Method: tally of every `nsh_base::` / `nsh_core::` item imported by `crates/log_nsh/src`, compared with the exports of
nsh-base 0.10.1 and nsh-core 0.10.1; four read-only passes (overlays, form controls, nsh-core services, internal
duplication); each finding re-checked by `rg` / reading the source. log_gpui skipped. Nothing built, no code changed.

## What log_nsh takes from nsh today

- nsh-base: `theme`, `Button`, `Switch`, `Checkbox`, `Toggle`, `Tabs/Tab`, `Tooltip`, `Popover`, `Select` (Jump Server
  only), `resize_handle`, `scrollbar`, `Terminal`.
- nsh-core: `element`, `prelude`, `keymap` (bindings only), `file_dialog`, `geometry`, `overlay`, `time`, `color`,
  `canvas`, `platform`, `keyboard`, `font_family`, `desktop` (clipboard, `popup_menu`, `reveal_path`), `drag`.
- Never used: `dialog()` (navigation), `Menu`/`ContextMenu`/`MenuButton`, `AlertDialog`, `Command`, `RadioGroup`/
  `ToggleGroup`, `Progress`, `Collapsible`/`Accordion`, `NumberInput`, `ColorSwatch`, `TitleBar`, `Toolbar`, `Toast*`,
  `keymap::Keystroke::label`, `element::next_open_files`.

## Already fine (checked, not ticketed)

Right-click menus are the OS menu (`desktop::popup_menu`, ~32 calls) — nsh-base `MenuButton` calls the same thing.
Clipboard, reveal/open path, drag and drop, background work (`spawn`/`blocking`) already use nsh. `chrono`, `fontdb`
(nsh's font list is private) and the app's own tokio runtimes are justified. `ByteSize` is not a human formatter.
Kept by ADR-0047: grid, Column Header resize, sidebar tree, Bottom View dock, column splitters. Go to time (free text,
ms, relative) does not fit `TimeField`; free-text suggestion fields do not fit `Combobox`.

## Tickets

| # | Ticket | Kind | Status |
|---|---|---|---|
| 01 | Modal cards on `nsh_base::dialog()` (13 overlays) | AFK | resolved (on branch, not built or tested) |
| 02 | Hand-drawn menus on `Menu` / `ContextMenu` | AFK | resolved (on branch, not built or tested) |
| 03 | Confirm questions on `AlertDialog` | AFK | ready-for-agent |
| 04 | Palette, Theme and Data Font lists on `Command` | AFK | ready-for-agent |
| 05 | Segmented choices (3 copies + Choice pref) on `RadioGroup` | AFK | ready-for-agent |
| 06 | Loading bar (2 copies) on `Progress` | AFK | ready-for-agent |
| 07 | Disclosures on `Collapsible` / `Accordion` | AFK | ready-for-agent |
| 08 | Settings number stepper on `NumberInput` | AFK | ready-for-agent |
| 09 | Rule color swatches (2 copies) on `ColorSwatch` | AFK | ready-for-agent |
| 10 | Title bar on `TitleBar`; Toolbar role (Tab order) | AFK | ready-for-agent |
| 11 | Status-bar note: kit buttons + read aloud | AFK | ready-for-agent |
| 12 | Shortcut labels from `Keystroke::label` | AFK | ready-for-agent |
| 13 | Files from Finder/Explorer: `next_open_files` + `fileTypes` | AFK | ready-for-agent |
| 14 | One cached per-format library store | AFK | ready-for-agent |
| 15 | Search compile in one place (log_core) | AFK | ready-for-agent |
| 16 | Otel Tab splitter, old Bottom View splitter, `sort_title` ×2 | AFK | ready-for-agent |
| 17 | Small helper copies (mechanical) | AFK | ready-for-agent |
| 18 | Thousands separator: 3 styles on screen | AFK | ready-for-agent |
| 19 | Packaged app writes no log file | AFK | ready-for-agent |

Order by value: 01, 02, 14, 15, 05, 04, 16, 17, then the rest. 01/02/03/11 touch `devices/files.rs`: one at a time.

2026-12-20: the HITL tickets (03, 10, 11, 12, 13, 18, 19) were decided by the rule "follow the widely adopted standard" (HIG, WAI-ARIA, WCAG, CLDR); each ticket has a Decision section. All 19 are ready-for-agent.
