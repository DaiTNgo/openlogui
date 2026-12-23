# 08: Name this Device after Add; no Add and Connect

**Status:** done — name dialog after Add, Add and Connect removed, Rename… in the Settings head (028fc133) [code read 2026-12-23, not built or tested]

## What happens

Name is a field of the form and an empty one takes a default. Add and Connect (add-device-ux/12, option B) is a second foot button.

## What to build (decided 2026-12-21)

- Remove the Name field from the form (SSH, and the other kinds) and from the index.
- Add runs the checks; when they pass it opens a small dialog "Name this Device": one field, filled with the default (`Store::default_name`: SSH/Telnet the host, `free_name` if taken; Browser `browser-<port>`; ADB the model or serial) and selected. Enter or Save writes the Device (`save_device_from`); Esc or Back returns to the form with everything typed.
- A name already taken is said in that dialog, under the field, and offers the free one.
- A typed name is never replaced.
- The foot is Test, Cancel, Add. Remove "Add and Connect", its key ⌘/Ctrl+Shift+Enter and `add_and_connect`; ⌘/Ctrl+Enter is still Add. After saving the dock flashes the row as now; to connect, the user double-clicks the row.
- In Edit (Device Settings) the name stays editable: a Device is renamed from its tab (decide where: head row title, or its own field at the top of the form). Rename keeps `from` semantics of Duplicate.
- Duplicate opens the dialog with "<name> copy" as the default.

## Reverses

add-device-ux/12 (Add and Connect) and replaces add-device-ux/06 (Name placement and default). Mark both.

## Cost

One more Enter on every add. If it proves noisy, skip the dialog when the default name is free and the user did not ask for it, in a later change.
