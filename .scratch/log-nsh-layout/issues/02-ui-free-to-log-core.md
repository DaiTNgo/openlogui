# 02: Move UI-free modules to `log_core`

**Type:** task (moves, no behaviour change)
**Status:** needs-triage
**Blocked by:** 01

## Problem

`device/` (7.2k lines: Device model, SSH/ADB/browser transports, `devices.json` store) has no UI and depends only on `crate::picker`, which has none either. Same for `file`, `space`, `archives`, `hl_template_store`, `saved_scope_store`, `live_sources`, `duration_fmt`. They sit in the UI crate, so their tests link nsh, and `device/` vs `devices/` reads as a typo.

## What to build

- Per module, confirm no nsh / `Ws` / `cx` use (`grep`), then `git mv` to `log_core/src/<area>/`: `device/` → `log_core::device` (next to `adb/`, `remote/`), `picker` + `file` + `archives` → `log_core::files` (or the existing module that fits), `space` → `log_core::workspace`, the two stores next to their models, `live_sources` → `log_core::live`, `duration_fmt` → next to `time_of_day`.
- `log_nsh/src/lib.rs`: `pub use log_core::device;` etc. so tests and callers keep compiling.
- `scripts/check_core_deps.sh` still passes.
- One commit per module; run only the test binaries that use it (`devices_files`, `live`).

- [ ] No `log_nsh` module without UI left (list any kept on purpose, with why)
- [ ] `log_nsh/src/device/` gone; `devices/` is only screens
- [ ] Related test binaries pass
