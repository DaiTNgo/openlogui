# Add Device (SSH): layout by importance, 2026-12-21

Reviews the SSH page of the Add Device dialog / Device Settings (`crates/log_nsh/src/devices/settings/mod.rs` `body`, `add_dialog.rs`). Builds on `.scratch/add-device-ux` and `.scratch/ssh-device-form`; does not repeat their open tickets. Design approved by the user 2026-12-21 (mockup v3 in the session).

Kept as decided: left section index, nothing collapsed (add-device-ux/05); SSH form follows MobaXterm / Termius / PuTTY (memory: ssh-route-and-tunnels).

## Decisions of 2026-12-21

1. A Device is only where the connection is set up: Default Logs and Variables leave the Device form everywhere, Add dialog and Settings (issue 06). Their new home is a later decision. Tags and Agents stay (decided).
2. Sections form three groups: Connection, Network, Device (01, 05).
3. Test moves from a section to the dialog foot, left; what it asks (host key, secret) shows in a small dialog (07).
4. Add and Connect is removed. Add opens a "Name this Device" dialog, the host as default. The Name field leaves the form (08). This reverses add-device-ux/12 (option B, 2026-12-18) and replaces add-device-ux/06.

## Criteria: where a thing goes

Per item, five questions; each "yes" moves it up:

1. **Frequency**: used in every add?
2. **Required**: does Add fail without it?
3. **Cost of a mistake**: wrong value breaks the connection or exposes something (an open tunnel, Telnet, an agent allowed)?
4. **Decides other fields**: does it reshape the form (Connect with, Route)?
5. **Reading position**: top-left and the first focused field are read first; the primary action is bottom-right.

Plus: the common path (Host, User, Sign in, Test, Add) fits the first screen without scrolling. Also: required first; grouped by the user's question; action next to its input; defaults carry the common case; advanced last but not hidden; same words as OpenSSH; stable layout; errors name the field; Create and Edit are one form.

## Order (SSH)

| Group | Section | Why there |
|---|---|---|
| (head row) | Connect with | Decides the form; SSH is the default, so one slim row |
| Connection | Address: Host (focused), User, Port (narrow, default 22, no `*`) | Every add, required |
| Connection | Sign in (ssh-agent one line, "Change…") | Every add, required |
| Network | Route, Keepalive, Port forwards | Some, rare, rare; all optional |
| Device | Tags, Agents | Rare; Agents is a security switch, off by default |
| Foot | Test (left, with result) · Cancel · Add | Applies to the whole draft; always in view |

Gone from the form: Name (asked after Add), Default Logs, Variables, Test as a section.

## Issues

| # | Issue |
|---|---|
| 01 | Section order and three groups |
| 02 | Keepalive into Network |
| 03 | "Asks more questions": switch or a fourth way |
| 04 | Sign in with ssh-agent: one line, "Change…" |
| 05 | Index with group headings |
| 06 | Default Logs and Variables leave the form |
| 07 | Test in the foot; questions in a dialog |
| 08 | Name this Device after Add; no Add and Connect |
| 09 | Host paste fills User and Port (reuses add-device-ux/09) |
| 10 | States, error wording and questions (design canvas) |
| 11 | The canvas leaves out what the app already does (Route detail, Port forwards, Edit mode) |
| 12 | No layout shift: reserved slots, popups, region rebuilds (artboard 11) |

## Superseded or changed in older tickets

- add-device-ux/06 (Name placement): superseded by 08.
- add-device-ux/12 (Add and Connect): reversed by 08.
- add-device-ux/02 (Test for SSH and ADB): Test is now in the foot, see 07.
- add-device-ux/04 (reserved gaps): the Test row and its note no longer exist in the body.
