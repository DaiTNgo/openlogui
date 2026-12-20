# 09: Repo hygiene

**Type:** task

**Status:** resolved (2026-12-20, not committed)

**Blocked by:** None

## Problem

- Four `.DS_Store` files are tracked (`.DS_Store`, `.agents/.DS_Store`, `.agents/skills/.DS_Store`, `openspec/changes/.DS_Store`) and show up modified in `git status`.
- The root holds `spikes/` (TSX prototypes), `reports/`, `research_notes/`, and tracked sample logs in `logs/` (`otel-big-trace.jsonl` 2.8 MB, `otel-demo.jsonl`, `tslog.log`) next to git-ignored `big-*` logs. A newcomer cannot tell which are inputs to tests, which are history.
- Comments still name the removed `gpui` crate (e.g. `ci.yml` Linux note "gpui needs the system libraries below").

## What to build

- `.DS_Store` in `.gitignore`, the four files removed from the index (`git rm --cached`).
- Decide per folder: test inputs move under the crate that uses them (`crates/*/tests/fixtures`), history moves under `docs/` (or is deleted if superseded by an ADR or archived change). Check nothing reads the old paths (`grep` tests, scripts, probes for `logs/`, `spikes/`, `reports/`).
- Update stale `gpui` / `log_gpui` mentions in workflows and READMEs.

- [x] No `.DS_Store` tracked
- [x] Root has only crates, docs, scripts, specs and config folders, or a note says why another stays
- [x] No comment names `log_gpui`/`gpui` as a current crate

## Comments

2026-12-20: done in the working tree of `main`, not committed.
- `.DS_Store` added to `.gitignore`; the four tracked copies removed from the index (files kept on disk).
- `reports/` and `research_notes/` (one research on file selection, MobaXterm style) moved to `docs/research/file-picker-mobaxterm.md` and `docs/research/file-picker-mobaxterm/`; the one link (archived change `files-panel-sftp-parity`) updated.
- `spikes/` stays: open changes (`migrate-to-native-shell`, `log-receiver`) link to it. New `spikes/README.md` says what each spike is for and when it can go.
- `logs/` stays: probes write there (`LOG_PROBE_KEEP`) and an archived measurement names it. New `logs/README.md`; app diagnostics files (`/logs/*-diagnostics-*.txt`) git-ignored.
- Stale gpui comments fixed in `Cargo.toml`, `ci.yml`, `scripts/cargo-env.sh`, `crates/log_nsh/README.md`. `scripts/strip_theme.py` (rewrote gpui-component code, nothing calls it) removed.
- Kept on purpose: `scripts/check_core_deps.sh` and the `ci.yml` step still forbid gpui in `log_core` (a guard, not a stale mention); the env var `LOG_GPUI_TARGET` and the sshd folder `log_gpui_sshd` (the repo's name; renaming would break existing setups).
- Not done: Linux system libraries in `ci.yml` left as they are until a Linux run shows what `log_core` needs.
