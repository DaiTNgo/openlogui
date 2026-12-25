# 02: `faint` and `hint` reach 4.5:1

Status: ready-for-human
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

- [x] A test reads every built-in JSON file, both halves and every variant: `faint` and `hint` at least 4.5:1 on `background` and `sidebar`, and 3:1 on `muted` and `primary-row`
- [x] The pairs in `text_reads_on_its_grounds_in_every_theme` ask the same
- [x] In each Theme `muted-foreground` has more contrast than `faint` on `background`
- [x] Only `faint` and `hint` change in the files, with what is written as `var(--..)` of them
- [ ] Screenshots, One Light, Ayu Light and log_nsh: a log with DEBUG lines and a stack trace, Files of a Device, an open menu

## Comments

2026-12-25, agent (branch `claude/faint-hint-contrast-ffeaba`): code written, nothing compiled or run (asked so). Every number below comes from a Python copy of `lift` and `contrast_ratio`; that copy gives back every old `faint` of the Zed-made themes exactly.

Contrast is on `background` / `sidebar` / `muted` / `primary-row`. "Both" is `faint` and `hint`, the same color there. The last column is `muted-foreground` on `background`.

| Theme | Token | Old | Contrast | New | Contrast | Muted |
|---|---|---|---|---|---|---|
| log_nsh Light | `faint` | `#6b7484` | 4.71 / 4.43 / 4.13 / 3.90 | `#677080` | 4.99 / 4.70 / 4.38 / 4.13 | 5.97 |
| log_nsh Light | `hint` | `#6e7787` | 4.51 / 4.25 / 3.96 / 3.73 | `#666f7e` | 5.07 / 4.77 / 4.45 / 4.19 | 5.97 |
| One Light | both | `#7a7b81` | 4.04 / 3.54 / 3.08 / 3.06 | `#696a6f` | 5.17 / 4.53 / 3.94 / 3.92 | 6.80 |
| One Dark | both | `#8b8e9c` | 4.30 / 3.83 / 3.15 / 2.75 | `#989ba7` | 5.06 / 4.51 / 3.70 / 3.23 | 6.37 |
| Ayu Light | both | `#7a7d80` | 4.04 / 3.51 / 3.04 / 3.21 | `#66696c` | 5.38 / 4.68 / 4.06 / 4.28 | 6.00 |
| Ayu Dark | both | `#7b7c7b` | 4.54 / 3.84 / 3.02 / 2.83 | `#878885` | 5.34 / 4.51 / 3.55 / 3.33 | 6.85 |
| Ayu Mirage | both | `#969798` | 5.02 / 3.94 / 3.04 / 2.87 | `#a3a3a3` | 5.82 / 4.57 / 3.52 / 3.33 | 7.72 |
| Gruvbox Light | both | `#766a60` | 4.63 / 3.89 / 3.19 / 3.24 | `#6a6058` | 5.40 / 4.54 / 3.72 / 3.79 | 6.81 |
| Gruvbox Dark | both | `#a39580` | 5.03 / 4.03 / 3.17 / 3.32 | `#b0a38b` | 5.94 / 4.76 / 3.74 / 3.91 | 7.32 |
| Gruvbox Light Hard | both | `#766a60` | 4.77 / 3.89 / 3.19 / 3.33 | `#6a6058` | 5.56 / 4.55 / 3.72 / 3.89 | 7.02 |
| Gruvbox Light Soft | both | `#766a60` | 4.18 / 3.86 / 3.19 / 2.97 | `#6a6058` | 4.88 / 4.51 / 3.72 / 3.47 | 6.15 |
| Gruvbox Dark Hard | both | `#a39580` | 5.60 / 4.09 / 3.17 / 3.67 | `#ac9e87` | 6.24 / 4.57 / 3.53 / 4.10 | 8.14 |
| Gruvbox Dark Soft | both | `#a39580` | 4.48 / 4.02 / 3.17 / 2.92 | `#b0a38b` | 5.29 / 4.74 / 3.74 / 3.44 | 6.52 |

- All floors hold in every Theme and variant, and `muted-foreground` stays stronger than `faint`: no Theme had to give one up.
- One, Ayu and Gruvbox: the new values are what `readable()` now makes from the Zed files, so the files and the importer still agree on these tokens. log_nsh is not mapped from Zed: `lift` on its old values.
- `lift` moves in steps of 5%, so in log_nsh `hint` lands a hair darker than `faint` (it was a hair paler). The eye does not see it.
- In the importer `sidebar` is `DOCK` and `muted` is `CHROME`. The gutter (`SUNK`), a hovered and a selected row are held to 3:1 in `readable()` too.
- The dark half of `log_nsh.json` is the same as its light half, and changed with it.

Still to run:
- From `crates/log_nsh`: `../../scripts/agent-cargo.sh cargo nextest run --test views kit_themes_contrast kit_tokens_store kit_palette_colors themes`
- From the root: `scripts/agent-cargo.sh cargo test -p log_core zed_theme`
- The screenshots of the last box.

**2026-12-25, after the merge of the four branches:** compiled, and `kit_themes_contrast` passes. Left: the screenshots.
