# Recording a shortcut that is already bound may run the command

Status: needs-triage

Unverified, found while looking at ticket 04. The recorder (`src/settings/keymap_page.rs`) uses only `capture_keys(KeyCapture::All)`, and NSH's `KeyCapture` doc says an eligible app shortcut keeps its priority. `ShortcutInput` avoids this with `nsh_core::element::suspend_shortcuts()`.

## Done when
- A test records a shortcut already in use and shows whether it is recorded or run.
- If run: suspend shortcuts while recording.
