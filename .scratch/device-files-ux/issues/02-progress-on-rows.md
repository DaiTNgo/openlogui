# 02: Transfer progress on the file rows

**Status:** ready-for-agent

See `../PRD.md` › Progress on the rows. Code: `files/rows.rs` (`file_row`, `list_box`), `files/transfers.rs` (existing bar, Cancel, Retry, error state — reuse), `xfer.rs` (jobs, `cancel`, `retry`, `upload`, `download`).

## Done when
- Row of a file/folder in transfer shows a thin bottom bar and `done / total` in Size; no layout shift at start or end.
- Upload adds a temporary row in the folder in view (≤ 20 files one each, more: one "N files" row); download marks the source row; folder shows a total bar and `n/m files`.
- Error → red icon + Retry; done → short `Lucide::Check`; `Lucide::X` cancels with the same clean-up as the Transfers panel.
- Same data as Transfers, so agent transfers show too.
- `progressbar` role with now/min/max and a text label.
- Tests: row state from a Transfer (running, error, done, cancelled), temporary-row rules (20 limit), no row-height change.
- Add the term **Transfer Row** to CONTEXT.md under Transfer.

Blocked by: none. 03 may go in parallel.
