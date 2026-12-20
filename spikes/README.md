# Spikes

Throwaway prototypes that answer one design question for an OpenSpec change. Each folder has its own build (its own `[workspace]` or `package.json`) and is never part of the app's build, tests or CI. The results live in the change that asked for the spike (for example `openspec/changes/migrate-to-native-shell/spike-results/`), so a spike can be deleted once its change is archived and nothing links to it.

| Spike | For |
|---|---|
| `nsh_grid/` | `migrate-to-native-shell`: a log grid in nsh (TSX) |
| `nsh_grid_rust/` | `migrate-to-native-shell`: the same grid with nsh's Rust template |
| `reader-plugin/` | `reader-plugins` (archived 2026-12-19): WASM Reader Plugin cost |
