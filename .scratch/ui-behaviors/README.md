# ui-behaviors

Found by reading ui-sdk's behavior model against nsh-base and log_nsh (2026-12-22). The map of every behavior is the skill `.agents/skills/nsh-behaviors/` (`references/behaviors.md`). Only the two gaps below are worth a ticket now; the other candidates (change stream, undo only the agent's changes, stable refs, batched steps) are in the skill's `references/agent-ready.md` and need a user decision first.

| # | Ticket | Status |
|---|---|---|
| 01 | Reorder by keyboard, with an announcement | needs-triage |
| 02 | Focus goes to a neighbor when a row is removed or undone | needs-triage |
| 03 | One Tab stop per switch or checkbox row | needs-triage |
| 04 | Visible keyboard focus and a pressed state (look decided 2026-12-25) | ready-for-human |
| 05 | Buttons that open a menu say so | needs-triage |

## Second pass, 2026-12-22 (kit and screens against the skills `nsh-behaviors`, `nsh`, `nsh-design-guides`)

Read from source; no build, test or run. Already covered by other tickets, so not repeated here:

- Palette, Theme, Data Font and History lists handle only ↑/↓ by hand (no Home/End/PageUp/PageDown, the highlighted row is not announced): `reuse-review/04` (`Command`). History is not in that ticket's checkboxes: add it.
- Delete questions are not `AlertDialog`: `reuse-review/03`.
- Buttons that only look disabled: `nsh-base-components/10`. Bare pressable views: `nsh-base-components/12`.

Not a ticket, a choice: the Design Guides want the default cursor on buttons and the pointing hand on links only; log_nsh sets `cursor_pointer()` at about 120 places.
