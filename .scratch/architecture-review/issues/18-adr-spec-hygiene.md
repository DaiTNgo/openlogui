# 18: ADRs, specs and glossary out of step with the code

**Type:** task (docs, plus small code leftovers)

**Status:** needs-triage

**Blocked by:** None. Related: `.scratch/maintainability/issues/07` (stuck OpenSpec changes) and `08` (ADR index); this ticket gives the concrete lists.

## ADRs

- **ADR-0039 exception list is incomplete.** It (and `CONTEXT.md:87`) says the app runs on this computer only what the user types into a Log Terminal, plus the Proxy command (0045). The code also runs: `adb version/start-server/kill-server/pair` (`log_core/src/adb/program.rs:144-290`, allowed by ADR-0033 but not listed); Chrome/Edge with a debug port (`log_nsh/src/device/browser_launch.rs:140-160, 367`); the user's Editor (`devices/edit.rs:343`); `id -u` (`device/adb_server.rs:113`, can be `libc::getuid`). Amend 0039 with every exception and whether an agent can trigger it.
- **0035 superseded but not marked** (0037 retires the mapping). Mark it like 0017 and 0027. Remove `otel::mapping_format` (`log_nsh/src/otel.rs:102-105`).
- **Duplicate numbers**: two 0018, two 0027, two 0036; no 0044. References by number are ambiguous (e.g. "ADR-0036" in 0042:3 means Compare). Renumber or suffix, and fix references.
- **Decisions with no ADR**: Browser Console over CDP and launching a browser; Index Cache on disk (Fingerprint); Device Files over SFTP with safe write and external Editor; Zed themes; memory budget and disk sweep.

## OpenSpec

- Archive (all done or only a manual check left): default-nav-keys, remote-file-picker, main-view-scope, remote-local-cache, add-device-dialog, add-archive-import, add-remote-live-log, remote-full-read, roaring-match-sets, multi-device-live-space, per-space-highlight-templates, transfer-safe-write, adb-files, remote-clear-and-load-more, line-offset-index, persist-line-index, live-tab-watch, agent-group-mcp, remote-command-source, this-computer (its 5.2 tests "Follow flutter.log", which 0039 removed).
- Close or rewrite (conflict with later ADRs): migrate-to-native-shell (open tasks are GPUI steps); add-focus-pane 8.2, log-syntax-highlight 5.3, text-highlight-and-value-colors 6.2, memory-budget 9.3 (test Raw View/Scratch); single-file-space-row; detach-focus-pane (likely covered by Bottom View columns, ADR-0034, check); quick-hide-and-saved-filters (Scope part taken by 0040; rename to what is left).
- Stale main specs: `openspec/specs/telemetry-mapping`, `openspec/specs/extraction-rule`.

## Code leftovers of retired features

- Time Histogram: `log_core/src/keymap.rs:29,166` `ToggleHistogram`, `workspace/session.rs:43`, `log_nsh/src/prefs.rs:126`.
- GPUI-era state unused by log_nsh: `log_core/src/workspace/state.rs` (`WorkspaceState`, `FocusPaneState`, `LeftSidebarState`, `ContextSidebarState`).

## Glossary drift (code names vs CONTEXT.md)

- Focus Tab / Bottom View vs `focus_pane.rs` and user-visible "Focus Pane" (`prefs.rs:123,127`).
- Project vs `log_core::workspace`.
- Left/Right Dock vs `*SidebarState`, `left_dock.rs:41 struct Sidebar`.

- [ ] ADR-0039 lists every local program the app runs
- [ ] ADR numbers unique; 0035 marked superseded
- [ ] Archive list done; conflicting changes closed or rewritten
- [ ] Histogram and `workspace/state.rs` leftovers removed; "Focus Pane" gone from UI text
