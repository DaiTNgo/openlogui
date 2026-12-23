# 08: Settings: help only where the name does not say it

**Type:** HITL (rows lose a fixed height that `settings-organization/11` decided). **Status:** ready-for-human. **Blocked by:** None; same rows as 02.

Every one of the 22 rows has a help text and keeps two lines for it (`HELP_H`); each page has a two-line description, and the page list has another line at its foot. On one page nearly every second line is grey text, so the ones that matter (memory, ports, agent permissions) do not stand out. Several are cut at two lines anyway: the rest is only in the tooltip.

**Remove** (the name and the control say it): Theme, Light or dark, Data Font, Data Font Size, Syntax Color, Value Colors, Density, Download folder.

**Keep, one sentence each:**

| Row | Text |
|---|---|
| Search Highlight | Paints Search's matches in the Bottom View. |
| Time Gap | Marks a line this long after the one before. 0 is off. |
| Live Window | Older lines leave the view; Open in full still reads them. |
| Full Read Limit | Above it, the app asks first. |
| Files per Live Glob | Past it, the newest-changed files win. |
| Warm Tab Budget | Memory for tabs you left. 0 is off. |
| Index Cache Limit | 0 turns the cache off and deletes every kept index. |
| Editor | Empty: the default app. Each save is uploaded to the Device. |
| ADB program | Empty: found in the Android SDK or on the PATH. |
| adb server port | `ADB_SERVER_SOCKET` wins over this. |
| MCP Server | Agents on this computer can read what is open. |
| Port | The agent's config must use the same one. |
| Allow control | Agents can run commands as if you picked them. |
| Allow devices | Only Devices marked "Agents may use this Device". |

The long text stays as the tooltip of the row's name, and Search settings still looks in it.

Pages (`settings/copy.rs` `about`): remove Appearance, Log view, Files, Devices and "Settings of every page that match." Keep Agents. Keymap: only "Terminal Commands keep their key in commands.toml." Log Formats and Plugins: one sentence. Remove "Changes apply at once and are kept across restarts." (`page.rs`). `keymap_page.rs` foot: only "Click a row, then press the new shortcut."

The theme license line (`appearance.rs`) is not help: move it to where the app lists licenses. Do not drop it, MIT asks for the notice.

- [x] Rows: with help and without help are two fixed heights. A row never changes its own, so nothing moves (the reason for ticket 11 holds)
- [x] An error of a number still has its line in a row without help
- [x] `Def` gets a short and a long text; tests of Settings search pass
- [ ] Owner says OK to the words above

## Decision

2026-12-23: a row with help and a row without have two fixed heights. This replaces the single fixed height of `settings-organization/issues/11*`: no row changes its own height, so nothing moves. The words above are used as they are (without the code marks around `ADB_SERVER_SOCKET`); the owner can still change them.

## Comments

2026-12-23: implemented; nothing was compiled or run. All boxes stay open until the tests run; the last one is the owner's.

- `Def.help` stays the long text (tooltip, Search settings, the Focus Find button in `inline.rs`); the new `Def.short` is the line shown, empty for the eight rows. This is in `log_core/src/prefs.rs`.
- A row with help keeps two lines for the sentence: it wraps in a narrow window. A row without is as tall as a field.
- A number that was not one, in a row without help, is said on the name line in place of the place. No test: the only such row is Data Font Size, whose stepper takes no wrong number.
- Formats and Plugins keep the first of their sentences. The page head keeps one height, so pages with no description have room under the title.
- The app has no list of licenses. The notice is now at the end of the theme list ("Theme: Select…"), where the bundled themes are listed. It is one line, not the full MIT text in `log_core/assets/themes/LICENSES`.
- The keymap foot no longer says that this build runs its own fixed keys, as the ticket asked.

2026-12-23, after the merge (`claude/resp-integration`): tests pass. Open: the owner reads the words.
