# 02: `faint` and `hint` reach 4.5:1

Status: ready-for-agent
Type: task
Blocked by: None

**Problem:** `faint` writes real text in about a hundred places: file sizes and times, owners, sample values, shares in Patterns, keys in menus, the log's line numbers. `hint` writes the grey help lines. `readable()` in `crates/log_core/src/zed_theme.rs` lifts both to 3:1 only, as "hints and marks", and its test asks no more.

**What to build:** change the two colors, not the hundred places.

- In every built-in Theme and variant, `faint` and `hint` are at least 4.5:1 on `background` and on `sidebar`. They move toward the text color only as far as they must, as `lift` does, and keep their hue.
- `muted-foreground` stays stronger than `faint`. In Ayu Light it is close (5.21 and 4.5 on the sidebar): that is accepted.
- On `muted`, a hovered or a selected ground 3:1 stays the floor: asking 4.5 there would make `faint` the same as `muted-foreground`.
- `lv-debug` and `syn-stack` are `var(--hint)` in the files, so DEBUG and stack traces get darker with it. That is wanted: they are words of the log.
- The same floors in `readable()`, so a Zed theme the user imports gets them.

**Watch out:**
- **The theme files are the source, not the generator.** Running `kit_themes_gen` again drops what was tuned by hand in the JSON. Compute the new values with `lift` and put only these tokens in the files.
- Some values are written as `var(--..)` or `color-mix(..)` (`lv-debug` and `syn-stack` are `var(--hint)`): keep them so.
- `text_reads_on_its_grounds_in_every_theme` checks what the importer makes, not the JSON files. The two can differ, so the files need a test of their own.
- `LOG_NSH_LIGHT` in `zed_theme.rs` and `log_nsh.json` hold the same colors: change both.

- [ ] A test reads every built-in JSON file, both halves and every variant: `faint` and `hint` at least 4.5:1 on `background` and `sidebar`, and 3:1 on `muted` and `primary-row`
- [ ] The pairs in `text_reads_on_its_grounds_in_every_theme` ask the same
- [ ] In each Theme `muted-foreground` has more contrast than `faint` on `background`
- [ ] Only `faint` and `hint` change in the files, with what is written as `var(--..)` of them
- [ ] Screenshots, One Light, Ayu Light and log_nsh: a log with DEBUG lines and a stack trace, Files of a Device, an open menu
