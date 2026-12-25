# 06: `TabStrip` says what it does, and the order of calls cannot go wrong

Status: done
Type: refactor
Blocked by: 05 (it takes parts of this file away)

No change to be seen. `shell/tab_strip.rs` and its callers in `shell/bottom_view.rs`:

- **Order of calls (Medium).** `InSight` keeps a `Vec<ElementRef>`: `target` replaces it, `within` inserts at 0. Swapped, the box is lost without a word. Two named fields, `outer` and `tab`.
- **`over` and `strip` always travel together (Medium)** through `close_to`, `list_close`, `focus_tab`. Put `over` in `TabStrip`; one parameter less on each.
- **`name_tab` takes the column only for the shield (Low)**, to find the row's corner. `Shield` is made per column: let it know its corner.
- **`Drawn` is `(FpTab, u32, Vec<u32>)` (Low)**, read as `b.0`, `now.2`, and made with `tabs.get(active).copied().unwrap_or(list)` over two vectors of which one is empty. A struct `{ group, open, tabs }`, made for each group.
- **The same "width changed" test at three places (Low)**: `InSight::strip_width`, `group_box`, `tab_row`. One function.
- **Names (Low):** `all_of`, `all_tabs`, `viewed`, `part` set widths; `least.least()`; `strip_of`, `shown` and `strip` are one thing in `tab_row`.
- **The counter in `Shield` (Low)** looks unneeded: the spot covers its place while it is up. Take it out if the double-click test holds.
- **Comment on `drawn_anew` (Low):** a group that comes or goes makes the columns anew (`bottom_view`, `cols(w)`), so the scroll does not stay there. Say so, or keep the strips outside that `dynamic`.

Not to do: a trait per `FpTab` (six fixed kinds; an exhaustive match finds the gaps), a scrolling tab component in `kit` (ADR-0047), splitting `tab_strip.rs`.

- [x] Same tests as before, none changed

## Comments

2026-12-25: Done with 05. `Closing`, `Slid` and the shield's counter are gone. The comment says that columns made or gone make new strips.
