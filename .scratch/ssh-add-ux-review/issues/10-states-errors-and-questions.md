# 10: States, error wording and questions of the Add dialog

**Status:** done — errors, Test results and outlines (e8536907, 028fc133); changed-host-key dialog (Refuse has the focus, Replace key is danger; only a Test asks, a connection and an agent refuse), wrong-code retry, "Keep it in the Keychain" unticked (kept once the Device is saved), index dot only for a wrong field's section below the fold

Design: the Claude Design canvas "Add Device SSH: layout, states and errors" (6 artboards, 2026-12-21). Applies 01, 07 and 08.

## Rules

- **Errors**: shown only after Add or Test, never while typing; typing clears that field's message. Under the field: red border, icon, one short line that says what to enter ("Enter a host", "Enter a user", "1 to 65535", "Choose a Jump Server", "No key at <path>"). The foot counts them ("3 fields need attention"). The first bad field takes focus and scrolls in; a bad field below the fold puts a red dot on its index entry. No button is disabled.
- **Test** checks only reach fields (host, user, port); Add checks the whole form. Test never saves.
- **Test results** (foot, beside Test; one line plus a Details link that opens the whole message in a popover, see 12): idle "Not tested yet"; running (button becomes Stop); success "Signed in as <user> · <ms> · <server>"; failures name cause and one step, and outline the section: unreachable (timeout after 10 s) → Host and Port; refused → Port; name not found → Host; sign in refused / agent holds no keys → Sign in; through a Jump Server fails → Route.
- **Questions** open as a small modal over the form; foot says "Waiting for your answer…": new host key (Refuse / Trust and continue; fingerprint shown), changed host key (warning; Refuse is default and Enter refuses; Replace key is a danger button), verification code (field keeps focus and is selected after a wrong code; "Answers are never stored."), passphrase or password (masked; "Keep it in the Keychain" unticked). Esc = Refuse / Cancel.
- **Name dialog**: default = host, selected; Enter saves; Back or Esc returns to the form with everything typed; a taken name is said under the field with the free name as one click; Save stays enabled.
- **Variants**: sign in (ssh-agent changed, Key file not found, Password) and route (Jump server none chosen, Proxy, Proxy command) keep their segments in place; only the part below changes.

## Needs checking in code

The wording of each failure must come from the real error kinds in `log_core::remote` (timeout, refused, DNS, auth, agent has no keys, jump failed); where one is not told apart today, the message is the general "Can't connect to <host>:<port>" plus the OS reason.
