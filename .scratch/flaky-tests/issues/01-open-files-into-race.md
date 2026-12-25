# 01: `open_files_into` fails when the file is read fast

Status: needs-triage
Type: bug
Blocked by: none

`devices_files` `open_files_into::many_files_keep_open_on_screen_and_a_closed_space_stays_closed` fails 3 times in 8, on `main` (2026-12-25) and on `claude/title-bar` alike, always at `tests/devices_files/open_files_into.rs:89`.

It presses Open and then wants "Opening 2 files…" on screen, which is there only while the file is read. A fast read is over before the look.

Fix: hold the read until the test has looked, as other tests hold theirs, not a bigger file or a longer wait. What the test is for (the tab closed *while* the file is read) needs the hold too: today a fast read skips that case without saying so.

- [ ] 20 runs in a row pass: `cargo nextest run --test devices_files -E 'test(open_files_into)' --stress-count 20`
