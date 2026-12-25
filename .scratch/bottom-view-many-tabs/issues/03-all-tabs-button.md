# 03: An "All tabs" button lists the open group's tabs when they do not fit

Status: done
Type: task
Blocked by: 01

**What to build:** while the open group's box cuts some of its tabs off, a chevron-down button stands at its right end, before the group's buttons.

- A folded group has none (ticket 01). It shows only while the tabs are wider than the box; its own width must not make it flicker at the limit.
- It opens a menu of all tabs of that group, in their order, the open one ticked. A pick opens the tab and scrolls it into sight.
- A Bookmarks list shows its count of Bookmarks in this Log Space ("Checkout errors   3"); a Focus Tab shows its Focus Find, if any.
- Accessible name and tooltip: "All Bookmarks lists", "All Focus Tabs". Reached and used by keyboard.
- The icon is one name of the vocabulary in CONTEXT.md (ADR-0046).

- [x] Not there with two tabs that fit; there with 13 lists
- [x] A pick of a tab out of sight opens it and shows it whole
- [x] The Focus Tab open: folded Bookmarks has no button

## Comments

2026-12-25. Built in the main checkout. Tests: `views/bottom_many_tabs.rs`, `live/live_tab_scroll.rs`.
