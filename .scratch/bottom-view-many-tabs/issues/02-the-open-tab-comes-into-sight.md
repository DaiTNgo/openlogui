# 02: The open tab comes into sight, and a cut edge shows

Status: done
Type: task
Blocked by: 01

**What to build:** what the top tab bar does (`InSight`, `shell/tab_bar.rs`), for each scrolling box of the Bottom View; share it, do not copy it.

- The open tab is scrolled whole into sight when it is opened by any way (press, +, Duplicate tab, a Command, a shortcut, an agent), when the app starts, when a tab closes, and when the row changes width.
- A scroll made by hand holds until then: a Live batch or a rename does not move it.
- A vertical mouse wheel over the row scrolls it sideways (check first what nsh does already).
- An edge with more tabs behind it fades out; none when the box is at that end. The look belongs to the kit.

- [x] Headless: + with 13 lists shows the new tab whole
- [ ] Headless: a start with a far list open shows it whole (no test yet: 09)
- [x] A hand scroll stays while Live lines come in

## Comments

2026-12-25. Built in the main checkout. Tests: `views/bottom_many_tabs.rs`, `live/live_tab_scroll.rs`.
