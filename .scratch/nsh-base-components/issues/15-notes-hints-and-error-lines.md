# 15: Notes, hints and error lines

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** None. From the review of 2026-12-22 (source read, not run).

The same line of small text is written by hand:

- `text(..).font_family(sans()).text_xs()` at about 73 places in 34 files. It is `kit::ui` that may wrap: `ui` forces one line, so everyone who needs wrapping starts from `text`.
- `hint` twice, word for word: `formats/plugins_page.rs`, `formats/editor/telemetry.rs`. `caption` in `highlight/panel.rs`. `note` / `line` / `messages` in `live/picker.rs`, `live/android.rs`, `devices/logcat_advanced.rs`, `devices/tab.rs` `note_view`.
- Colors for the same job differ: `hint()`, `faint()`, `muted_foreground`.
- **A line that keeps its room** (error or hint, no layout shift): `devices/settings/fields.rs` `slot_with`, `highlight/panel.rs` `why_line` (a no-break space), the help of `settings/row.rs` (an overlay), each its own way.
- The height of a small line is a constant in many files: 16 in `settings/row.rs`, `mcp/settings_block.rs`, `devices/adb_server.rs`; 17 in `devices/settings/form.rs`; 18 in others.
- Centered "nothing here" text: `compare/view.rs` `centered`, `devices/tab.rs` `centered`, `otel/traces/detail.rs` `empty_state`.

- [x] `kit`: `note` (wraps; tone hint / warning / error / ok), one line-height token, `message_slot` (keeps a line; error with its icon, else hint), `empty_state` (text, buttons)
- [x] `slot_with` moves to the kit; what is wrong with which field stays in `devices/settings`
- [x] One hint color. Write which in CONTEXT.md or the kit's doc
- [x] `ui-review-2026-12-22/03` (Name dialog, New Jump Server) uses `message_slot`
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several
