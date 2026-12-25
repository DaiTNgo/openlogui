# Words in `ghost` and `faint` are too pale to read (2026-12-25)

WCAG 1.4.3 asks 4.5:1 for text. `docs/design-system.md` says the same, and keeps `ghost` for what may be missed. The app does not follow it yet. Measured from `crates/log_nsh/assets/themes/*.json`:

| Theme | `ghost` on background | `faint` on background | `faint` on sidebar |
|---|---|---|---|
| log_nsh | 2.31 | 4.71 | **4.43** |
| One Light | 2.05 | **4.04** | **3.54** |
| One Dark | 2.38 | **4.30** | **3.83** |
| Ayu Light | 1.57 | **4.04** | **3.51** |
| Ayu Dark | 2.01 | 4.54 | **3.84** |
| Ayu Mirage | 2.16 | 5.02 | **3.94** |
| Gruvbox Light | 2.02 | 4.63 | **3.89** |
| Gruvbox Dark | 2.50 | 5.03 | **4.03** |

Gruvbox's Hard and Soft variants are close to these. `hint` has the value of `faint` in all but log_nsh (4.51 and 4.25). `muted-foreground` is 4.5 or more on background, sidebar and `muted` everywhere.

| Ticket | What | Touches | Blocked by |
|---|---|---|---|
| 01 | Words to be read leave `ghost` | screens | none |
| 02 | `faint` and `hint` reach 4.5:1 | theme files, `log_core/src/zed_theme.rs` | none |

They share no file, so they can be done side by side.

## Not in this work

- `ghost` keeps its value: it is right for separators, dots and what is off.
- Disabled controls. WCAG asks no contrast of them.
