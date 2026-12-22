# 03: One look for each kind of choice

**Type:** HITL (users see it). **Status:** done (2026-12-22). From the review of 2026-12-22, rewritten the same day (`../README.md`). **Blocked by:** 01. Best done with 02.

One Button component does not make the app consistent by itself: the same choice must also use the same props. Today choosing a Device is a pill with an edge (`live/picker.rs`), choosing a Log Space in Compare is a square without one (`compare/picker.rs`), and Regex is `.*` in Search and a word in Compare.

| Purpose | Use |
|---|---|
| One of a few that are always there | `segments` |
| One or more of a list that grows (Devices, Log Spaces) | Button `Secondary` + `Circular` + `checked` |
| One filter on or off ("Only new", "Errors only") | Button `Subtle` + `checked` |
| A mark in a field (`.*`) | Button `Subtle` + `mono` + `checked` |

- [x] `focus/patterns.rs` "Main View" / "Focus": to `segments`
- [x] `devices/logcat_advanced.rs` Time (4) and Line layout (`LogcatLayout::ALL`) are both one of a few. Time: to `segments`, a word the Device lacks is `segment(..).disabled_because(why)`. Line layout wraps over lines today: `segments` does not wrap, so a dropdown (`select_trigger`) may fit better
- [x] `compare/picker.rs`: Log Spaces to the pill, Regex to the mark
- [x] `settings/keymap_page.rs` "Only changed": to `Subtle`, as the other "Only …" filters
- [x] Pills that choose exactly one of a list say so to screen readers (a radio group), not only "on"
- [x] Tests that look for the old state follow

Left: `Btn` has no radio role, so pills that choose exactly one (Device in Follow and Edit, Log Space in Compare, "Into" of the browser tab) still say "pressed" one by one. Line layout of logcat is still a wrapping row of toggles (Time is `segments` now): segments or a dropdown is the user's choice.

As done: `segments(..).shape(Shape::Circular)` for exactly one of a list that grows (Device, Log Space, Into); `dropdown` for Line layout.
Arrow keys choose each pill they pass, so a Device is connected only after the choice rests on it for 300 ms (`connect_settled`).
