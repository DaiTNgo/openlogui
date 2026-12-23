# 17: Smaller work on the UI thread per batch

Status: needs-triage

Found by reading the code (2026-12-23). None is likely to be the lag alone; each runs about 6 times a second on a busy Log Space.

| Where | What | Fix |
|---|---|---|
| `live/ui.rs` `top_break` | Reads all of `Info`, which changes with every batch (`held`, `errors`), so the strip and its Load more button are made again under the pointer | A memo of what the strips say |
| `view/filter_run.rs`, Filter columns | Every column's values are copied and sorted per batch (up to 1,000 each), then compared again by every open value card; it runs with the right dock closed | Only while a panel that reads them shows, and at most once a second |
| `spaces/show.rs` `put_loaded` | Copies the whole list of Log Spaces, to change one entry | `update_entries` on that entry |
| `shell/start_spaces.rs` → `save_now` | `w.file` / `w.spaces` wake it per batch, so every 500 ms all Log Spaces are made into JSON on the UI thread, usually only to find nothing to write | Wake it from what is saved, not from a new build |
| `inspector/band.rs` `process_band`, `time_band` | Read `file` / `Info`, so the current line is parsed and the bands made again per batch | Key on `w.build` and a memo of the process name / last Break |

**Done when:** each row taken has a count of runs in a test: none in a batch that changes nothing it shows.
