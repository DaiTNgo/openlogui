# 03: Confirm questions on `AlertDialog`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`AlertDialog` (nsh-base alert_dialog.rs:16, role `Destructive` :119, `show()` :258) is the system alert. It fits: Delete Device (devices/dock.rs:270-289, raw `overlay()`), devices/settings.rs:1535-1548, Files delete (devices/files.rs:959), edit conflict and unsaved questions (files.rs ~1063, ~1079).

**Owner decides:** a system alert blocks the whole window. The Files `float` (files.rs:895) today dims only the Files panel and keeps the Shell usable. Adopt the system alert (lose that), or keep the in-panel card (then it is an ADR-0047 exception: "AlertDialog is window-modal").

Gaps (stay hand-written either way, write the gap where they live): Files clash "for all" checkbox (files.rs ~1029); space_ask Rename text field — AlertDialog input shows no field on Windows/Linux (alert_dialog.rs:37), and Windows 11 is a target.

- [ ] Decision recorded; sites converted or marked as exceptions

## Decision (2026-12-20, owner: follow the widely adopted standard)

Destructive and unsaved-change questions are a **window-modal alert** (Apple HIG Alerts, Windows ContentDialog, WAI-ARIA `alertdialog`). Adopt `AlertDialog` with role `Destructive` for every site in the fit list; the Files panel no longer keeps the Shell usable while the question is open. Default button = the safe action (Cancel), Return does not delete (HIG).

Gaps stay hand-written, each with a one-line gap comment where it lives (ADR-0047 exceptions table gets two rows): the clash "Do this for all" checkbox (macOS NSAlert has a suppression checkbox, nsh's AlertDialog does not — add to nsh-requests.md), and Rename with a text field (no field on Windows/Linux) — use `nsh_base::dialog()` from ticket 01 with the WAI-ARIA dialog pattern.

Type is now AFK.
