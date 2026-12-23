# 07: Hints: one rule, and the docks, Terminal and Bookmarks

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

The rule is already written for the Device form (`devices/settings/form.rs`, over `section`): a grey line is added only where it tells the user something they would otherwise get wrong. It is not applied elsewhere.

**A line stays only if it says one of:**
1. what is lost, sent, stored or exposed (and it cannot be seen another way);
2. a syntax nobody can guess (`{name}`, `%{TOKEN:field}`);
3. in an empty place, the next step;
4. a state now (`Set by ADB_SERVER_SOCKET`, `Not connected`).

It goes if it repeats the title or label, says what a control does that the control shows by itself, or lists common keys (↑↓, Enter, Esc). A line that stays is one sentence and is never cut: it wraps.

| Place | Now | Do |
|---|---|---|
| `filter/panel.rs` `filter-hint` (`FILTER_HINT`) | "Narrows only the Focus below. The Main View keeps every kept line." Needs 364 pt, has 296 at the default dock width: always cut, no tooltip | Remove the line; the words become the tooltip of the "Filter" head |
| `shell/right_dock.rs` "which lines are kept" | Says again what `scope-hint` under it says | Remove |
| `shell/right_dock.rs` `scope-hint` | Needs 408 pt (files) or 344 (Logcat), has 296: cut before the part that matters | Show only for one-way sources (Logcat, commands, terminals, browser consoles), wrapped: "Lines outside the Scope are lost: Logcat only gets new lines." ADR-0040 asks for this warning, so it is not removed. Files: no line |
| `commands/dock.rs` `cmds-count` and the footer | "N commands · double-click runs one" at the top, "Click edits · double-click runs" at the foot | Keep the foot, the top says "N commands" |
| `live/console/panel.rs` `term-slash` foot | ↑↓, Tab, Enter, "Pin to keep…", runs on, Manage: 738 pt in a card of 536 | Keep "Runs on <Device>" (cut with …) and "Manage commands…"; "Pin…" is the pin button's tooltip |
| `live/console/cmds.rs` `term-comp` foot | "↑↓ choose", "Tab or Enter take", "Esc close" | Remove the foot |
| `shell/bottom_view.rs` `term-note` | "Lines it causes in X show in the view above", always there | Remove; tooltip of the Terminal tab |
| `commands/tab.rs` `Esc cancels` beside Run | A common key | Remove |
| `highlight/panel.rs` empty list | "A Highlight Rule paints every row that matches it." No next step | "No rules yet." and a New rule button |
| `marks/bookmarks.rs` target strip | "— + in the gutter and B add here" | Keep (a mode the user must know how to use), but it is the first to give way |

Kept as they are: the Inspector's and the Bookmarks' empty text, the first page's drop line, "Answers are never stored.", "Enter runs · Esc cancels" / "Waiting for an answer" (says whether the keys answer now), "Save to template changes N other Log Spaces".

- [ ] The rule in `docs/agents/add-a-feature.md` and over `kit::note`
- [ ] The table above
- [ ] `scope-hint` tests (`scope_menu.rs`, `view_settings.rs`) follow the new words
- [ ] A `note_line` with a sentence that can be cut has a `tip_wrapped`, or is a `note`
