# Adopting NSH 0.10 and 0.11 improvements in log_nsh

Review of 2026-12-24 (release notes of 0.10.0, 0.10.1, 0.11.0 against `crates/log_nsh`). The review built nothing; the tickets were implemented the same day (tests pass, not tried in the app).

## Tickets

| # | What | Status |
|---|---|---|
| 01 | Middle click closes a tab (`on_aux_click`) | resolved |
| 02 | Add Device dialog: `fading_edge_length` for the hand-made edge fades | resolved |
| 03 | Settings rows: `linked_signal` for signal + effect | resolved |
| 04 | Keymap page on `ShortcutInput` | wontfix |
| 05 | Reconnect a Live Log Space when the network returns | resolved |
| 06 | Drop NSH features the app does not use | needs-info |
| 07 | Look at the SSH route Select's popup width | resolved |
| 08 | Whole-interface text size (`set_font_scale`) | resolved |
| 09 | Recording an already-bound shortcut may run its command (unverified) | needs-triage |

## Comes with the version bump, nothing to do

Lower CPU and memory, faster selection and list switching, zstd `.nshpkg` payloads, the Windows and Android fixes. Not measured in log_nsh.

## Already done or already used

- `file_dialog()` (in the uncommitted upgrade), inputs with corrections off (`kit::text_input`).
- Drag and drop between views, `on_file_drop`, `reveal_path`, `fileTypes` with `next_open_files`.

## Looked at, not proposed

- `TerminalPalette`: it sets the default colors and 16 ANSI colors; `kit::ansi::Lit` also darkens 256 and 24-bit colors until they read, so it stays.
- `on_load_more_at_start`: would turn the Load more button into automatic loading, a change of behavior.
- `<Loading>` / `resource`: the `spawn` calls seen are mostly dialogs. Not checked further.
- Package patches, `--previous-package`: no update code was found in the app. Relevant once it ships updates.
- `DataTable`, `NavStack`, shared elements, `MediaSession`, gradient text, `clipPath`, variable fonts, GPU views: no place for them was found.
- `open_path`, `move_to_trash`: no use found that calls for them.

## Not checked

- Whether 0.11's `nsh_base::Tab` now forwards context menu, tooltip and test id (`src/shell/tab_bar.rs` works around it).
- Shipping `log_mcp` inside the app package through `assets` (depends on ADR-0051, still proposed).
