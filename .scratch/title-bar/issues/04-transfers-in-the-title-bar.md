# 04: Transfers show in the title bar while their own place is out of sight

Status: done
Type: task
Blocked by: 01

**Problem:** the progress of a Device's Transfers is in its Transfers panel and in the status bar of its tab. In a log tab neither shows, so a long download is out of sight, and so is its failure.

**What to build:** one item at the left of the palette button, there only when there is something to say.

| State | Shows |
|---|---|
| Running | `Lucide::ArrowDownUp`, "64%" and, where there is room, "3 files" |
| Ended well | a check, for as long as the Transfer Row shows its own (`Transfer::fresh`), then nothing |
| Failed | "1 transfer failed" in the error color, until it is seen |

- It counts the Transfers of all Devices together, but not those of the Device whose tab is shown: that tab says it already.
- An Editing row (`Transfer::editing`) is not a Transfer under way.
- A press opens the Device's tab on its Transfers, as the status bar's item does. With several Devices: the one with a failure, else the one whose Transfer started last.
- Seen means what it means today: the Transfers panel was on screen (`Rt::fails_seen`).
- The tooltip gives the whole: "Downloading build.tar.gz from prod-2 · 64% · 12 MB/s".
- It grows into the empty middle: the palette button and the gear do not move. Digits are tabular. Below `BarTier::Medium`, by the title bar's own width, only the icon and the percentage stay.
- Screen readers hear the start, the end and a failure, not each percent.

**Watch out:**
- `progress`, `pct_of` and `what_of` (`devices/status_bar.rs`) already do this for one Device, and keep the percentage from falling as each file ends. Extend them; do not write a second sum.
- `w.dev.rt` changes on every chunk: read it through a memo of what is shown, so the title bar is not made again each time.
- `BarWidth::new` takes the note's memo; the title bar has no note.

- [x] Headless: a download runs, a log tab is shown: the percentage shows and rises; in the Device's tab it does not show
- [x] Headless: a failure stays through tab changes, and goes once Transfers was on screen
- [x] Headless: two Devices: one item, and a press opens the one with the failure
- [x] Headless: the palette button and the gear keep their places as it comes and goes
- [x] At 720 pt with a long Log Space name nothing overlaps
- [x] `openspec/specs/device-files-transfer/spec.md` and **Transfer** in `CONTEXT.md` updated

## Comments

2026-12-25. Last in order: how often people leave the Device's tab while a Transfer runs is not known.

2026-12-25. In main (cbb13d3a). Tests: `devices_files/title_transfers.rs`. While anything runs the percentage shows, also with a failure not seen yet, as the status bar does. The width is that of the bar without the window controls: only the icon and the percentage stay up to a window of about 800 pt on macOS.
