# 13: ADB form is still not arranged around "which device"

**Status:** done — device section first and indexed, by-hand switch keeps values, Logcat Apps gone (9f83f237, b007c436) [code read 2026-12-23, not built or tested]

Re-review 2026-12-22 at main 9213c872, code only (GUI not run). Supersedes the layout half of 07 and the earlier text of this ticket, which predates `.scratch/ssh-add-ux-review` (Test in the foot, name asked after Add, no Add and Connect, Default Logs and Variables out of the form).

## Criteria

Task order; one decision per group; same level per choice; cause beside effect; frequent first, rare last, nothing hidden; state visible; errors carry a fix; index matches the sections; a press that only looks destroys nothing.

## Current order

Connect with → adb server → Devices adb sees → "connects to" line → Enter by hand (USB serial / Wi-Fi address / Any USB / Any emulator) → Pair with code → Switch to Wi-Fi (Settings only) → Logcat → Tags → Agents → foot (Test, Cancel, Add).

## Findings, worst first

1. **The index has no entry for the device.** `form_index::entries(Kind::Adb)` lists `adb server`, `Logcat`, `Tags`, `Agents`. "Devices adb sees", "Pair with code" and "Switch to Wi-Fi" are missing, so the one required choice cannot be reached from the index, and while reading it the index marks `adb server`.
2. **The Enter by hand switch is destructive.** Pressing "Wi-Fi address" clears `adb_serial` (the device just picked from the list); "USB serial" clears `host`; "Any …" clears both. No undo in the dialog.
3. **adb server sits before the device list.** A rare three-way choice is the first thing after Connect with.
4. **The switch mixes levels:** how to identify (serial, address) and wildcards (any USB, any emulator).
5. **Pair with code and Switch to Wi-Fi are below the fields they fill**, and open those fields as a side effect.
6. **Logcat apps are the Device Variable `package`** and stay in the form although Default Logs and Variables left it (2026-12-21). Decided 2026-12-22: they leave the form (see below).

Fixed since the first review: Test is in the foot; Name no longer splits the form.

## What to build (proposal)

Connect with → **Device** (list, "Any USB device" and "Any emulator" as its last rows; "Pair over Wi-Fi" and "Enter by hand" below; "connects to" line) → **adb server** → Logcat (buffers and Advanced only) → Tags → Agents.

Index: Connection (Device, adb server, Logcat), Device group (Tags, Agents). Rename the heading `Device` of that group or the section, so the word is not used twice.

## Decided 2026-12-22 (user)

The Logcat **Apps** field leaves the Add Device dialog and Device Settings; which app to show is chosen where the Logcat is viewed. Other apps do not set it per device.

Not decided: buffers and Advanced (kept until said otherwise). To check before building: what stored `package` values of existing Devices do (they must not be dropped silently), whether the Logcat view can set apps both at first open and later (`live/logcat_edit.rs`), and the other readers of `d.apps()` (`mcp/get_state.rs`, `devices/settings/meta.rs`, the foot's `blocked` check).

Changing the way of entry keeps the other way's values until Add or Save.

## Acceptance

- The ADB index lists the device section first and marks it while it is in view.
- Pick a device, open Wi-Fi by hand, come back: the pick is still there.
- Tests: `devices_adb`, `devices_adb_wifi`, `devices_adb_server`, `add_device_dialog`.
