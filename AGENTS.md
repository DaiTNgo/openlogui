## Agent skills

### Issue tracker

Issues and PRDs are tracked as local markdown files in `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Standard canonical triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout using root `CONTEXT.md` and `docs/adr/`. See `docs/agents/domain.md`.

## Build

Never run `cargo build` (nor `cargo check`/`cargo run` just to see if it compiles): it can block the machine and take very long. To check a change, run only the tests related to it (`cargo test --test <name>`), which compile what they need.

Agents run every cargo and `nsh test` command through `scripts/agent-cargo.sh`, which gives it a build slot of its own, so worktrees do not wait for each other (from `crates/log_nsh`: `../../scripts/agent-cargo.sh cargo nextest run --test <name>`).

In `crates/log_nsh` (a workspace of its own, so run it from that folder), prefer `cargo nextest run --test <name> [filter]` (`brew install cargo-nextest`): `cargo test` runs the GUI tests one at a time behind their `serial()` lock, nextest gives each test its own process and runs them in parallel (`devices_files`: 231 s → 25 s).

## Layout

A new `log_nsh` file goes into its area folder (ADR 0048, `docs/adr/0048-*.md`); adding a feature: `docs/agents/add-a-feature.md` (`scripts/new_feature.sh <name>` scaffolds it); run `scripts/check_layout.sh` before committing (no cargo; known violations in `scripts/layout_allowlist.txt`).

## Look

Before changing anything the user sees, read `docs/design-system.md`.
