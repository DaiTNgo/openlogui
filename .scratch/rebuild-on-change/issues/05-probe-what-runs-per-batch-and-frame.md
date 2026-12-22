# 05: Probe — count what runs per Live batch and per resize frame

Status: needs-triage
Blocks: 01–04 (their numbers)

Nothing above is measured. Add a debug-only counter (like `AppView::refreshes` in `.scratch/performance`) at: `Plan::build` (which path), `take_in`, each `computed` named in 02–03, each handler in 04. Run: a fast logcat follow into 1M lines with a Filter on, File order and Received; a 2 s window drag. Put the table under `## Comments`. Respect AGENTS.md: no `cargo build`; run it as a test (`cargo test --test <name>`).
