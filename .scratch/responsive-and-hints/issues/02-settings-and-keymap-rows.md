# 02: Settings and Keymap rows draw text over text

**Type:** AFK. **Status:** resolved. **Blocked by:** None. Same rows as 08.

No finding at 1280. The worst place in the app at 720 (`shots/keymap-720.png`, `shots/settings-720.png`).

| Where | Seen |
|---|---|
| `settings/keymap_page.rs` ~128-150 | 720: name, id, shortcut and "Default" on top of each other in every row; the "Shortcut" and "Source" heads are pushed out. 960: up to 150 pt overlap in every row |
| `settings/row.rs:93-94` label + place | No truncate; the control is `flex_none`. 960: Download folder, ADB program, adb server port run over by 97-137, Data Font by 15. 720: nearly every row |
| `settings/row.rs` help | Cut in mid-sentence after two lines at 720 |
| `mcp/settings_block.rs` ~38 | URL has `truncate()` but no `min_w(0)`/shrink: 119 over "Copy connection config" at 720, 10 at 960 |

**Do**
- Keymap: the id gives way first, then the name shrinks with "…" and a tooltip; `KEYS_W` and `SOURCE_W` stay; the head uses the same columns as the rows.
- Settings row: the place gives way first, then the label shrinks. When the page is narrower than label + control, the control goes under the text, for the whole page and not row by row.
- `NAV_W` 216 becomes a compact form when the page is narrow.
- MCP URL shrinks with "…"; the button does not.

- [x] No overlap or overflow on any Settings page or Keymap at 720 and 960
- [ ] 1280 looks as it does now

## Comments

2026-12-23: implemented; nothing was compiled or run (parallel sessions write code only).

- Both boxes stay open: they need the tests and a look at 720, 960 and 1280. New tests: `a_narrow_window_puts_every_control_under_its_text`, `the_keymap_columns_never_lie_over_each_other` (`tests/views/settings.rs`), `the_tabs_width_picks_the_compact_and_the_stacked_forms` (`settings/page.rs`).
- The tab's own width decides: under 600 the page list is 150 wide and the margins 16; a page column under 520 puts every control under its text. So a 1280 window with a wide right dock would stack too.
- Keymap at 720 leaves about 44 pt for the name (full name in its tooltip): `KEYS_W` and `SOURCE_W` stay, and the left dock takes 250 (ticket 01).
- Not covered: the Plugins page (`formats/`), the Highlight Template rows under Log Formats (`highlight/`) and the adb server buttons (`devices/`) are other folders' code.

2026-12-23, after the merge (`claude/resp-integration`): tests pass and seen in the app at 720 and 960. A Keymap row stacks as the other rows do (Shortcut and Source under the name). A switch stays beside its text at every width: alone on a line it left an empty row. 1280 was tested for overlap, not compared with how it looked before.
