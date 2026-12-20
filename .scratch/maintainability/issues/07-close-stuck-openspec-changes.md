# 07: Close the stuck OpenSpec changes

**Type:** task (needs a human for the GUI runs)

**Status:** needs-triage

**Blocked by:** None

## Problem

38 changes are open in `openspec/changes/`. Two have every task checked (`default-nav-keys` 7/7, `remote-file-picker` 39/39). About 20 more miss only one or two tasks, almost always a manual GUI smoke or a probe that agents may not run, e.g. `main-view-scope` 1.3 (probe), `add-device-dialog` 8.1, `per-space-highlight-templates` 8.2, `add-focus-pane` 8.2, `multi-device-live-space` 5.2 (GUI smoke), `adb-files` 6.1 (phone over USB). Some are obsolete: `log-syntax-highlight` 5.3 checks the Raw View, dropped on 2026-12-07; `remote-local-cache` 9.4 says it was replaced by `live-remote-cache` 6.1. Open changes hide which specs are current and which work is really in flight.

## What to build

- Archive the two complete changes.
- For each change with only manual tasks left: mark obsolete tasks as such (with the reason) and archive; gather the rest into one GUI smoke checklist (a single file here or in `docs/`) that the owner runs in one sitting, then archive those changes.
- Changes with real work left (`docker-engine-source`, `log-receiver`, `migrate-to-native-shell`, `terminal-log-space`…) stay open; note their state in one line each.

- [ ] Complete changes archived
- [ ] Obsolete tasks marked and their changes archived
- [ ] One GUI smoke checklist exists for the remaining manual tasks
- [ ] `openspec/changes/` holds only changes with work left
