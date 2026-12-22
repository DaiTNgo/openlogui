# Device Files: path history and progress on the file rows

Decided by grilling 2026-12-22 (screenshot: path bar dropdown listing folders only).

## Problem

1. The path bar of Device Files suggests only sub-folders. A path the user typed before must be typed again.
2. Transfer progress lives only in the Transfers panel of the right dock, so the user leaves the file list to see how an upload or download is going.

## Decisions

### Path history
- Per Device, kept across restarts, at most 20, newest first, no duplicates. Duplicate Device does not copy it.
- Recorded only when a path **opened successfully** and came from the path bar (typed + Enter, or a picked suggestion). Double click on a folder, breadcrumb and Up do not record. A failed path is not recorded. Agents (MCP) never record.
- Dropdown (option a): on an empty or just-focused bar it shows the history; while typing, history entries that match the prefix come first with `Lucide::History`, then sub-folders with the folder icon. Arrow keys and Tab use one list.
- Remove one entry: `Lucide::X` on hover/selection, or `Shift+Delete`. No "Clear all".
- History icon has a text label (e.g. "Recent path") for screen readers.

### Progress on the rows
- The file list stays a flat list; no tree is built.
- A thin progress bar at the bottom of the row of the file in transfer, `12 MB / 80 MB` in the Size column. No layout shift when a transfer starts or ends (same rule as bottom-no-shift).
- Upload adds a temporary row to the folder in view at once; it becomes a normal row when done. Download shows progress on the source row.
- Error: red warning icon + Retry. Done: bar goes, short `Lucide::Check`.
- Folder: one total bar with `3/10 files`. Upload of ≤ 20 files: one temporary row per file; more: one row "N files".
- `Lucide::X` on the row cancels; clean-up of a half-written file stays as Transfers does it today.
- Transfers panel stays (history, transfers of other folders, bug report, agent transfers). The Transfers button in the right dock foot gets a badge with the number running; click switches to the panel.
- Agent transfers show progress like the user's.
- Accessibility (WAI-ARIA): `progressbar` with now/min/max and a text label ("Downloading syslog, 45 percent").

## Out of scope
Expandable tree; "Clear all" for history; an overall bar inside the file list; agents reading path history.

## Issues
01 path history · 02 progress on rows · 03 Transfers badge
