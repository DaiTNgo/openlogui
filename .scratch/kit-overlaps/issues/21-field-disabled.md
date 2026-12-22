# 21: A field can be off

**Type:** AFK. **Status:** done 2026-12-22. From the look at what ticket 10 left, 2026-12-22.

Two boxes imitate a field that is off (`pk-opt-name-off` in `live/picker.rs`, `pk-space-name-off` in `live/open_picker/names.rs`). Screen readers do
not hear a field there. Fluent `Input` `disabled`.

Blocked by: nothing.

- [x] `FieldLook::off(when)`: dimmed, no typing, heard as disabled
- [x] Both callers use the real field with it

## As built

`FieldLook::off()` takes no condition: both callers make another field when it is off.
