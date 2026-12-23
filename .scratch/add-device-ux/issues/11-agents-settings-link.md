# 11: Agents: "Allow devices is off in Settings › Agents" is not a link

**Status:** done — link in Device Settings, plain text in the Add dialog (db189cc0) [code read 2026-12-23, not built or tested]

## What happens (screenshot 6)

Under "Agents may use this Device" the line says the global switch is off, but gives no way there. The user must close the dialog (losing the draft, since Esc/Cancel drop it) to open Settings.

## What to build

"Settings › Agents" is a link that opens Settings on the Agents page *without* closing the dialog's draft (or the dialog stays open on top and Settings opens behind / in its tab). If that is not cheap, the checkbox is still useful: say "Agents will see it once Allow devices is on in Settings › Agents" so the user does not think ticking it is useless.
