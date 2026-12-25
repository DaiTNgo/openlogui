# 05: The title bar's percentage starts over, and hides a failure

Status: done
Type: bug
Blocked by: none (branch `claude/title-bar`)

Found in the review of 2026-12-25, by reading the code: reproduce each in a test first.

**1. The percentage starts over after a visit to the Device's tab.** The Transfers of the Device shown are left out before `progress` sees them. With nothing left it forgets where the run began (`from.set(None)`, `devices/status_bar.rs`), so on the way back only the files still running count.
To see it: two files to prod-2, one at a time. When the first has ended, press the log tab. The Device's status bar said "50% · 2 files"; the title bar says "0% · two.bin".
Fix: keep the start of the run over all Devices, and leave the shown Device out only of what is said.

**2. A failure is hidden while anything else runs**, against 04 ("until it is seen") and the sentence in `device-files-transfer/spec.md`. The item can say "Uploading big.bin to prod-2 — show Transfers" and open db-1.
Fix, proposed: in the title bar a failure not seen yet comes before what runs. The words and the press then name the same Device. The Device's own status bar stays as it is.

- [x] Headless: two files, one at a time; leave the Device's tab after the first ends: the percentage is not lower than it was there
- [x] Headless: log tab, Device's tab, log tab again: it does not fall
- [x] Headless: one Device failed, another running: the failure is said, and the press opens the Device it names
- [x] Headless: once seen, the running one is said

## Comments

2026-12-25. Built in main (cbb13d3a). Tests: `devices_files/title_transfers.rs` and unit tests in `devices/title_item.rs`. The start of a run is kept over all Devices. A failure not seen comes first, in the title bar only.
