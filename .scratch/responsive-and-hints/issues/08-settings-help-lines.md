# 08: Settings: help only where the name does not say it

**Type:** HITL (rows lose a fixed height that `settings-organization/11` decided). **Status:** needs-triage. **Blocked by:** None; same rows as 02.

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

- [ ] Rows: with help and without help are two fixed heights. A row never changes its own, so nothing moves (the reason for ticket 11 holds)
- [ ] An error of a number still has its line in a row without help
- [ ] `Def` gets a short and a long text; tests of Settings search pass
- [ ] Owner says OK to the words above
