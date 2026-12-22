# 13: ADB form: reorganise by task order (supersedes the layout half of 07)

**Status:** needs-triage

Review 2026-12-21 of `crates/log_nsh/src/devices/settings/{mod,adb,adb_server,pair,logcat}.rs` after adb-server, adb-wifi and adb-logcat landed. Ticket 07 saw four fields; the form has since grown to ~10 blocks and the problem is now the *order and grouping*, not the fields.

## Criteria (what each block is judged against)

Standards: NN/g "progressive disclosure" and "match task order"; Apple HIG / Material "group related controls, one decision per group"; WCAG 3.3.2 (labels and instructions), 3.3.3 (error suggestion).

1. **Task order**: the blocks follow what a user does: (1) which device, (2) how it is reached, (3) is it working (Test), (4) defaults that can wait.
2. **One decision per group**: a group answers one question; alternatives are one choice, not a row of fields.
3. **Same level per choice**: options in one switch are the same kind of thing.
4. **Cause before effect**: what fills a field (list, pairing, Switch to Wi-Fi) comes before or beside that field, and says what it filled.
5. **Frequency vs prominence**: common things first and open; rare ones (adb server, Logcat advanced) last, but nothing hidden (decision 2026-12-18: section index, no disclosure).
6. **State visible**: what the Device will connect to, what is picked, what is paired, said in one place.
7. **Dead ends have a way out**: every error carries its fix as an action.
8. **One home per concept**: a setting is in one section, not two.
9. **Section index fit**: every block is a titled section, so the left index (ticket 05) is a true map.

## Findings (current order for kind = ADB)

Connect with → Name → **adb server** → (Address: none for ADB) → Devices adb sees → "This Device connects to" → Enter by hand (toggle, 4-way switch, fields) → Pair with code / QR → Switch to Wi-Fi → Test → Logcat → Default Logs → Variables → Tags → Agents.

| # | Criterion | Finding |
|---|---|---|
| a | 1, 5 | "adb server" (rare: This Computer / SSH / address) sits *before* the device list, the first real decision. |
| b | 3 | The Enter-by-hand switch mixes how to *identify* (USB serial, Wi-Fi address) with *wildcards* (Any USB device, Any emulator). |
| c | 4 | Pair with code / QR and Switch to Wi-Fi *write into* Address and Port, but sit below the by-hand fields and reveal them as a side effect. |
| d | 2 | "Devices adb sees", "Enter by hand", "Pair", "Switch to Wi-Fi" are four ways to answer one question (which device); they are four sibling sections, so the index lists four and the user cannot tell they are alternatives. |
| e | 8 | "Logcat" apps/buffers and "Default Logs" are both "what to open by default" (see ticket 08). |
| f | 1 | Test is between the connect controls and Logcat, but Add (dialog foot) does not say whether the Test passed. |
| g | 6 | Summary line is under the list, far from Name and the foot; the foot's Add does not repeat it. |
| h | 7 | "Pair with code…" greyed on an address server explains in a note, with no jump to where pairing is done. |

## What to build (proposal, to confirm)

Order: Connect with · Name · **Device** (one section, one question "Which device?": the list on top with the picked row marked, then a three-way choice **Found by adb / Pair over Wi-Fi / Enter by hand**; Pair and Switch to Wi-Fi live inside it and fill the by-hand fields, saying so; "Any USB / Any emulator" become two extra rows at the end of the list, same level as devices) · Summary "Connects to: …" kept under it · Test · Logcat (merged with Default Logs per 08) · Variables · Tags · Agents · **adb server** moved to the end of the connection part but still before Test, titled "adb server (advanced)" in the index.

Not reopened: one form for Create and Edit, no collapsing, section index, "Add and Connect".

## Acceptance

- Index for ADB reads: Connection · Device · Test · Logcat · Variables · Tags · Agents (adb server under Connection).
- Pairing or Switch to Wi-Fi shows the filled Address/Port inside the same Device section.
- Any USB / Any emulator are rows, not segments.
- Tests: `devices_adb`, `devices_adb_wifi`, `devices_adb_server`, `add_device_dialog` updated.
