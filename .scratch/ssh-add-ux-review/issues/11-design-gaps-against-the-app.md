# 11: The design canvas leaves out what the app already does

**Status:** done — Route, Port forwards, Name in Edit (Rename…), Esc order and failure wording are in the app (028fc133, e8536907); it was a canvas check, not app work [code read 2026-12-23, not built or tested]

Found 2026-12-21 by comparing the canvas "Add Device SSH: layout, states and errors" with `settings/route.rs`, `jump_new.rs`, `forwards.rs`. The canvas must be fixed before it is used as the spec for 01, 07, 08, 10.

## Route (artboard 7 and 6)

- The Jump Server menu has two extra items today, "None (direct)" and "Add new Jump Server…" (a Device "a new SSH Device"); rows show name and `user@host[:port]` in mono. The canvas shows only the second, and names without the address in the route line.
- A Device that would loop is listed but disabled with the reason ("this Device", "goes through this Device"). Not drawn.
- The filter shows only with more than 8 SSH Devices (`ROUTE_MENU_ROWS`); the canvas always shows it. The menu scrolls at 8 rows.
- The route line is built from addresses, follows a chain of Jump Servers from the outermost, shows "(host)" faint while Host is empty, says "SOCKS5 proxy.corp:1080" and "via command" for the other two. The canvas shows names and one hop.
- New Jump Server panel has Host *, Port *, User * (placeholder: the local login name), Name (optional, "Its host, if empty"), Sign in (ssh-agent / Key file / Password, with Browse for the key), an error line, the note "Saved as its own Device…" and buttons "Add and use" / Cancel. The canvas has Host and User only. It keeps its own Name field: it saves a Device without the Name dialog of 08 (decide: keep, since the host is the default).
- Proxy command tokens: %h %p %r %n %% (canvas: three). Placeholder `ssh -W %h:%p gw.corp`.
- Esc closes, in order: the Jump menu, the New Jump Server panel, the dialog.

## Not designed at all

- Port forwards: Add rule, each rule (Local / Remote / Dynamic, Listen on + Port, To + Port, Label, Delete), the warning "Anyone on your network can use this tunnel", and the rule errors.
- Keepalive, Tags and Agents sections (Main stops above them).
- The scrolled form: index marking, red dots on Network and Device entries.
- Edit mode (Device Settings): Test beside Revert and Save in the head, Source ("Imported from ~/.ssh/config", Refresh from config), Remove, and the Name field there (08 leaves it open).
- "Device asks more questions" turned on (its warning line) and the sign-in "Change…" opened; agent-socket errors.

## Questions

- A host-key or secret question that comes from a Jump Server or a Proxy must say which hop asks ("bastion asks…"); the canvas shows only the final host.
- Errors for Network fields (empty Jump Server, proxy host, command, forward rule ports) and for Sign in (key file) are drawn in artboards 6 and 7 only; artboard 2 shows Address alone.
- The other kinds (ADB, Serial, Telnet, Browser) have no design; the segment "Connect with" leads to them.
