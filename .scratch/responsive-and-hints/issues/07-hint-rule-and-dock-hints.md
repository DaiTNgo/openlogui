# 07: Hints: one rule, and the docks, Terminal and Bookmarks

**Type:** AFK. **Status:** resolved. **Blocked by:** None.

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

- [x] The rule in `docs/agents/add-a-feature.md` and over `kit::note`
- [x] The table above
- [x] `scope-hint` tests (`scope_menu.rs`, `view_settings.rs`) follow the new words
- [x] A `note_line` with a sentence that can be cut has a `tip_wrapped`, or is a `note`

## Comments

2026-12-23. Done, not compiled or run (parallel sessions: code and commit only).

- The `commands/tab.rs` "Esc cancels" row is left to the forms session (it owns that file).
- The Filter's words are the tooltip of a focusable "Filter" head (new `kit::panel_head_hinted`; `panel_head` is unchanged). The Terminal's are the tooltip and accessibility description of the Terminal tab, in the Bottom View and in its own window.
- `scope_hint` (`log_core`) is empty for a Log Space of files only. ADR-0040 and `CONTEXT.md` asked for an always-visible line under both headers: both are amended to match this ticket.
- The Bookmarks target strip lies over the cards on purpose (`marks/bookmarks.rs`, `target_strip`: "It lies over what is there, out of the flow"). Its hint now takes only the room left over, so it gives way first.
- No GUI test opens the Scope panel of a one-way source: its words are tested in `log_core`.

2026-12-23, after the merge (`claude/resp-integration`): compiled, tests pass.

2026-12-24 (`right-dock-consistency/01`): the empty Highlights panel keeps "No rules yet." and loses its own New rule button: the head's is right above it.
