# 07: Test in the foot; its questions in a dialog

**Status:** done — Test in the foot, questions in a dialog (028fc133); in Device Settings it is in the foot bar, not the head [code read 2026-12-23, not built or tested]

## What happens

Test is a section below Route, Keepalive and Port forwards (`settings/test_row.rs`), away from the fields it tests, and it asks questions (host key, one-time code, passphrase) in an inline panel under the button.

## What to build

- Add Device dialog: Test is a secondary button at the left of the foot; its result ("Signed in as deploy · 42 ms", or the failure) sits beside it, in the slot that holds the error line today (`settings::error_line`).
- Edit (the Device tab, no foot): Test sits beside Revert and Save in the head, result on the same row.
- Remove the Test section and its index entry.
- When Test needs an answer, a small modal dialog opens over the form: "Trust this host?" with the host and its key fingerprint, Refuse / Trust; a secret or one-time code has one masked field, Continue / Cancel. Esc is Refuse / Cancel. This replaces the inline `set-test-hostkey` and `set-test-ask` panels; the reply channels in `TestReplies` stay.
- Test runs the reach check as today (`check_reach`) and uses the draft's Route.

## Notes

- Test saves nothing. Keep working while a Test runs; a second press does nothing (as now).
- Add-device-ux/02 and /04 apply: no reserved empty line for the result.
