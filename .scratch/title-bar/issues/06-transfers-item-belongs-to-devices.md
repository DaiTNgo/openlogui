# 06: The Transfers item belongs to `devices/`, and one chip serves both bars

Status: done
Type: refactor
Blocked by: 05

**Problem (ADR 0048: `shell/` holds no logic of a feature; R12):** `shell/title_transfers.rs` sums Transfers, chooses the Device to open and words the sentence. For that, `Progress`, `Phase`, `progress`, `show_transfers` and `unseen_failure` became `pub(crate)`.
The chip itself is a near copy of `transfers_item` in `devices/status_bar.rs`: colors, icon, tooltip, name, `NAME_CHARS`, `"Downloaded ".len()`.

**What to do:**
- Move the item into `devices/`; `shell/title.rs` calls one function. The visibility goes back to what it was.
- One chip for both bars: the colors of a `Phase` and the icon, name and tooltip in one place. Each bar adds only its label and, for the status bar, the thin bar and the speed.
- `Shown` holds `progress`, `words` and `target` side by side, though the last two mean nothing without the first. Make them one `Option<Said>`, so an empty Device name cannot be opened.

- [x] No `pub(crate)` left in `devices/status_bar.rs` that only the title bar needed
- [x] `devices_files` `title_transfers` and `status_bar` tests pass unchanged
- [x] `scripts/check_layout.sh` passes

## Comments

2026-12-25. Built in main (cbb13d3a). `devices/progress.rs` (pure), `devices/transfers_chip.rs` (the chip of both bars), `devices/title_item.rs` (the one thing `shell/` calls).
