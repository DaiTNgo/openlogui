# 09: Device form, Log Format, command and dialog hints

**Type:** AFK. **Status:** needs-triage. **Blocked by:** 07 (the rule).

| Place | Now | Do |
|---|---|---|
| `devices/settings/connect.rs` type help | A line that changes with SSH / ADB / Serial … | Tooltip of each segment |
| `devices/settings/forwards.rs` Keepalive | "ServerAliveInterval and ServerAliveCountMax in ~/.ssh/config." The line under the fields already says what they make together | Remove |
| same, Port forwards | Two sentences | "All rules are off when the app starts." |
| same, each rule | "This computer only" / "Listens on the server" | Remove "This computer only"; keep the server one and the "Anyone on your network can use this" warning |
| `devices/settings/logcat.rs` | "The buffers and options a new Logcat of this Device starts with." | Remove |
| `devices/settings/adb.rs` Wi-Fi | Up to three notes one under the other | One: "Not encrypted. On Android 11 and newer, pair instead." |
| `devices/settings/meta.rs` Remove | Help under the heading, then the question | Move "Log Spaces keep the lines they have" into the question |
| `devices/tab.rs` | "What to read is chosen here: the tab has no Shell and no Files." | Remove |
| `live/follow_browser.rs` | Two sentences over the form | Remove the first; keep "The app opens the browser on its own profile." |
| `commands/tab.rs` script | Four sentences | "Write {name} for a value typed when it runs." Rest in the placeholder or a tooltip |
| `commands/tab.rs` types | "None ticked: every type…" / "Not offered on…" | Keep the first, remove the second |
| `formats/editor/page.rs` template | Three sentences, then a paragraph under the preview, then "Regex lives only here…" | Keep "Write %{TOKEN:field} for each part. timestamp, level, module and message fill the fixed columns."; under the preview only "Saving re-reads the open files that use this format."; remove the regex line |
| `highlight/format_templates.rs` | "Rules change only from a Log Space… A rule cannot be added, edited, recolored, reordered or removed here." | First sentence only |

Kept: passwords and Keychain, "Answers are never stored.", "The private key stays in the agent" (shorten to one sentence), telnet and `adb -a` warnings, "Saved as its own Device" (New Jump Server), "Opens the Device with that address, saving it when it is new." The good pattern is already in `connect.rs` `profile_about`: long text behind a link, closed.

- [ ] The table above; screen readers still get removed help through the tooltip or `accessibility_description`
- [ ] No row moves when a kept hint turns into an error (`message_slot`)
