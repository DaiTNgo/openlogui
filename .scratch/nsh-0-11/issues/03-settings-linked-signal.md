# Settings rows: `linked_signal`

Status: resolved

`src/settings/row.rs` (Number, Text and Command kinds) does `let typed = signal(..); effect(move || typed.set(..))` so the field follows the setting. NSH 0.10's `linked_signal(f)` is that in one value. A cleanup; no change in behavior.

## Done when
- The three pairs are `linked_signal`; `commit_number` and the handlers still compile against its type.
- Tested: a rejected number keeps what was typed, a reset replaces it (`tests/views/settings.rs`).

## Comments

2026-12-24: Done; tests pass. A rejected number shows the kept value and quotes what was typed, as before.
