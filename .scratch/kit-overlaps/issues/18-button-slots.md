# 18: Button shows more than a label

**Type:** AFK. **Status:** done 2026-12-22. From the look at what ticket 09 left, 2026-12-22.

The hand-made buttons are all a `Btn` with one thing more. Fluent puts these in slots and badges of the same button.

Blocked by: nothing.

| New prop | From Fluent | Takes the place of |
|---|---|---|
| `badge(text)`: small accent text after the label, read reactively, with a test id | `CounterBadge` | "2 of 3" of Sources (`live/sources.rs`) |
| `badge_dot(when, color)`: a dot in the corner | `CounterBadge` `dot` | three dock buttons: Filter and Highlights (`shell/right_dock.rs`), Transfers (`devices/files/mod.rs`) |
| `secondary(text)`: faint text after the label | `CompoundButton` `secondaryContent` | the arguments on a pinned command (`live/console/panel.rs`) |
| `media(element)`: any mark in the icon's place | `icon` slot | error and warning counts (`shell/status_bar.rs`) |
| `attention(when)`: the warning ground; the caller blinks it | ours | Terminal, waiting for input (`live/terminal_panel.rs`) |
| `cut()`: the label gives way with "…" when room is short | ours | `scope-chip` (`view/bar.rs`) |

- [x] The props, each in the Widget Book
- [x] The callers above. Terminal and Sources keep their fixed room (`BUTTON_W`) and their anchor
- [x] Already possible with today's props: `palette-button` (`shell/title.rs`), `patterns-hidden` (`focus/patterns.rs`, a `link_btn` with `expanded`)

## As built

- `badge_dot(id, color)`: one closure that gives a color or none, so the Filter's dot can be gray while paused. The badge's test id is `<id>-badge`.
- `dimmed(bool)` came too: a pinned command that cannot run here looks disabled and says why when pressed. `folds(open)` is `expanded` with the turning chevron.
- Sources and Terminal are as wide as their words; the room around them is what is kept, and the panel hangs from that room.
- With both docks open Search gives way to 300 (was 350), so "Drop them now" ends before Pause. `scope-chip` has an edge while it narrows, in place of the tint: it opens a panel, it is not a toggle. A cut button is never narrower than a square; `<id>-label` is its words' test id.
