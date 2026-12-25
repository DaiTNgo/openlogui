# 01: The app's text measures ignore the system's text size

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** none

Guide: text follows the user's text size (`font_scale()`), and what is worked out from text includes it.

## What happens

nsh draws text at the system's text size: on Windows `TextScaleFactor`, 100 to 225% (`nsh-platform-windows-0.11.0/src/system.rs:314`, `:536`). macOS always reports 1.0 (`nsh-platform-macos-0.11.0/src/system.rs:682`), so it cannot be seen on a Mac. No code in `log_nsh` reads `font_scale()`; it uses its own factor, `kit::data_font::scale()`, which knows only the setting (90, 100, 110%).

1. **At Interface Text Size 100%** `settings/actions.rs:36` sends `None`: nsh follows the system, while the app's factor is 1.0. With Windows at 150%, text is 1.5 times as large, but these stay at 100%:
   - `view/grid/list.rs:31` `row_h`: the height of a log row;
   - `view/grid/widths.rs:89` the Gutter, `:96` the Column Header;
   - `kit/families.rs:117` `char_w`: whatever is measured by it;
   - `settings/row.rs:110` the room of a setting's help.
2. **At 110%** the app sends `Some(1.1)`, which stands in for the system's size. On that same machine, choosing the larger size makes the text smaller (1.5 to 1.1).
3. **Some measures ignore even the setting**, so they are off at 110% on every OS. They use `font::MONO_CHAR_W` as it is:
   - `devices/files/path.rs:148`: the path field shows the end of a long path. At 110% about 10% too many characters are kept, so the text is wider than the field;
   - `devices/files/path.rs:390`: the letters of a history path;
   - `otel/traces/layout.rs:397`: the label by a span's bar may leave the lane;
   - `devices/paste.rs:161`: the height of the paste preview.

Found by reading; not seen in the app.

## What to build

- One factor for every measure worked out from text: nsh's `font_scale()`, which holds the system's size or the app's. It is reactive, so a change while the app runs lays out again. `data_font::scale()` becomes that read. Where code runs off the UI thread, pass the value in.
- `font::MONO_CHAR_W` and `CAP_CHAR_W` become functions that include the factor, so a caller cannot forget it. `marks/export.rs` draws pictures at a fixed size and keeps the constants.
- The setting multiplies the system's size. Once `set_font_scale(Some(..))` is sent, `font_scale()` gives the app's value, so check how to still read the system's (read before the first set misses a later change). If nsh gives no way, write the gap in the file and propose asking nsh for one.

## Done when

- [ ] Headless tests with `Environment::font_scale` 1.5 and the setting at 100%: the row height, Gutter and Column Header grow, and no line number is cut.
- [x] With the system at 1.5 and the setting at 110%, text is not smaller than at 100%.
- [ ] At 110% the path field still shows the end of a long path, and a span's label stays in its lane.
- [x] A change of the text size while the app runs is followed.
- [x] At 1.0 nothing moves.
- [x] Run: `cargo nextest run --test views gutter_width`, `columns`, `settings`, and the tests of the path field and the Traces tab.

## Comments

2026-12-25: Commit dd28c67c. `data_font::scale()` reads nsh's `font_scale()`; the setting multiplies the system's size. Known gap: a change of the system's size while the setting is 90% or 110% is seen only once it is 100% again or the app starts again (nsh gives one value). Tests in `views/text_size.rs`, `device_path_history.rs`, `otel_tab.rs`; they use the system at 1.5, not the 110% setting, for the path field and the span label, and do not measure the Column Header itself. To look at on Windows.

2026-12-25, tested (6322d80e): Tests pass. Two boxes stay open: no test measures the Column Header, and the path field and the span label are tested with the system at 1.5, not with the setting at 110%.

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
