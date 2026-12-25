# 05: `log_core`: shared types out of `adb`/`live`/`remote`

**Type:** task (moves, no behaviour change)

**Status:** code done in `solid-review-2026-12-25/02` step 2, tests not run

**Blocked by:** None

## Problem

The pure layers of `log_core` (index, parser, format, model, archive) import from the I/O layers, only for small value types:

- `log_format.rs`, `parser/text.rs` → `adb::advanced::{LogcatLayout, STUDIO_FORMAT_ID}`
- `index/source.rs`, `index/file.rs`, `index/cache/mod.rs`, `model.rs`, `space_view.rs` → `live::local::FileId`, `live::BreakMark`
- `archive.rs` → `remote::compress::{Compression, decoder}`; `unpack.rs` → `remote::estimate::free_bytes`
- `workspace/log_space.rs` → `remote::command::PresetFields`, `remote::browse::join`

So the pure part cannot be built, tested or reused without the SSH/ADB/CDP code, and ticket 06 (a crate split) is blocked by these cycles.

## What to build

Move each type or function to the layer that owns its meaning, with a re-export at the old path so callers keep compiling:

- `LogcatLayout`, `STUDIO_FORMAT_ID` → the format side (`log_format` or `parser`).
- `FileId`, `BreakMark` → `index` (a file's identity and a break between rows are index facts).
- `compress` → next to `archive`; `free_bytes` → `fs_util`.
- `PresetFields`, `browse::join` → `workspace` or a small shared module.

Then a test or script (like `scripts/check_core_deps.sh`) that fails if a module outside `adb cdp live remote terminal` names `crate::{adb,cdp,live,remote,terminal}`.

- [x] No pure module imports from `adb`, `cdp`, `live`, `remote`, `terminal`
- [x] A check keeps it that way
- [ ] `log_core` tests of the touched modules pass
