# 01: Open picker: a dropdown that filters the start list by section

**Status:** needs-triage

Decided by grilling 2026-12-22. The Open picker's start list (`crates/log_nsh/src/files/picker/start.rs`, `start_list`) is one vertical scroll of sections: Recent (one row per open), Devices (4 + "+N more", Quick Connect), This Mac (Open/Follow switch, Terminal…, Follow a browser…, Browse), Android devices. With a long Recent, This Mac and Android sit far below and the user scrolls. The user wants to pick quickly *what Log Space to make*.

## Decisions

1. **Filters, not jumps.** The dropdown shows only the chosen section; default **All**.
2. **Placement**: under the path field, above the list, on the start screen.
3. **Entries** (named by the task, not the code): All · Recent · Files · Terminal & Browser · Servers · Android.
   - Files: "Browse this Mac…" and the Open as they are / Follow as they grow switch (the switch stays in this section, not in the dropdown).
   - Terminal & Browser: Terminal…, Follow a browser….
   - Servers: Devices (+N more), Quick Connect….
   - Android: Android devices (greyed with its reason, as now, when none).
4. **Recent in All** shows the first 5 rows and a "Show all recent" row; Recent as a filter shows all.
5. **Remembered** for the next opening of the picker; **reset to All** when the user types in the path field (typing means searching everywhere).
6. **Not in scope**: a ▾ on the left dock's Open Files button (the comment at `shell/left_dock.rs` "Open Files has every way to open in its own dialog" stays true); no new Commands or Keymap entries.

## Done when

- The dropdown exists with the six entries, filters as above, is remembered and resets on typing.
- Each entry has a `test_id`; a test in `crates/log_nsh/tests/devices_files/open_picker.rs` covers: filter shows only its section, All shows 5 Recent rows + "Show all recent", typing resets to All, choice survives close/reopen.
- `CONTEXT.md` needs no new term (Open picker, Recent, Devices, This Computer exist); add one line on the filter to the Open picker's entry if one is found.
- `scripts/check_layout.sh` passes. Run only `cargo test --test <name>` for the related tests, never `cargo build`.

## Open (small)

- Names of the dropdown entries are the assistant's proposal; rename freely.
- Whether Terminal & Browser should be two entries.
