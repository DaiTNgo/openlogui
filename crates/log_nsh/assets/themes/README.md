# Theme files

A theme is a **family** (log_nsh, One, Ayu, Gruvbox...) in one file, `<family>.json`, in nsh's own theme
format. The built-in files here are `include_str!`ed by `src/themes.rs` (`BUILT_IN`); the user's are the
`.json` files of the `themes/` folder of the config folder (Settings › Appearance says where), read again each
time the theme list opens. The user's folder takes this format as it is, and Zed theme files too (converted
in memory by `log_core::zed_theme::import`).

```json
{
  "name": "One",
  "names": { "light": "One Light", "dark": "One Dark" },
  "cssVars": {
    "theme": { "radius": "0.625rem" },
    "light": { "background": "#fafafa", "foreground": "#2a2c33", "syn-key": "#55657a", "backdrop": "#2425291a" },
    "dark":  { "background": "#282c34", "foreground": "#dce0e5", "syn-key": "#9aa5b8", "backdrop": "#00000066" }
  }
}
```

- `name`: the family's name; it is what the `theme` setting keeps.
- `cssVars.light` / `cssVars.dark`: each token's color in the light and in the dark appearance. Any CSS color nsh
  reads (`#rrggbb`, `#rrggbbaa`, `oklch(..)`, `var(--x)`...); the built-in files use `#rrggbb`, and `#rrggbbaa`
  for the two backdrops. A name a file leaves out is nsh's default theme's if it is one of the 31 shadcn
  names, and is **missing** (the app panics on the read) if it is one of the app's: a theme made for the app
  sets all of them (the test `every_built_in_file_sets_every_name_in_both_halves` checks the built-in ones).
- What the app adds to nsh's format (nsh ignores these keys):
  - `"appearances": "light"` or `"dark"`: a family with one appearance only; both halves hold its colors
    (a one-variant family fills both halves from its single variant). Absent: both.
  - `"names"`: the names of the default light and dark variants (absent: `"<family> Light"` / `"<family> Dark"`).
  - `"variants"`: extra choices under the family, each `{ "name", "appearance": "light"|"dark", "cssVars": { "<appearance>": { ..all names.. } } }`
    (Gruvbox Dark Hard, Ayu Mirage). They show in the theme list under the family; a variant on one side keeps
    the family's default on the other.

### Derived tokens and the `theme` block

The built-in files write some tokens as an expression of others, so a copy with another `primary`, `background` or
`foreground` gets them for free: `var(--x)` (`card`, `popover` and `primary-foreground` are `var(--background)`,
`sidebar-*` follow the shadcn name they mirror, `chart-1..5` the ANSI colors, `lv-info`, `lv-debug`, `syn-time`...) and
`color-mix(in oklab, var(--x) N%, var(--y))` (`cell-line`, `line-faint`, `sunk`). Only plain blends that land
within 2/255 of the Zed-made hex in every half of every built-in family are written so; the rest (anything a contrast fix
moved, syntax, ANSI, `*-text`) is a hex. `tests/views/kit_themes_gen.rs` (`derived`) is the list; `tests/views/kit_token_derive.rs` finds candidates.

`cssVars.theme` holds `radius` (`0.625rem`), `font-sans` and `font-mono`, for both appearances: the app reads them
with `theme().radius`, `kit::sans()` and `kit::mono_stack()`.

## The tokens

Every file sets, in each half, every name of `tokens::all_names()` (`src/tokens.rs`):

- the 31 shadcn names (`tokens::SHADCN`): `background`, `foreground`, `card`, `popover`, `primary`
  (the brand blue), `secondary`, `muted`, `accent` (the hover surface), `destructive`, `border`, `input`, `ring`,
  `chart-1..5`, `sidebar*` (and their `-foreground`/`-primary`/`-accent`/`-border`/`-ring`);
- the app's own, lowercase kebab-case: `selected`, `selection`, `fg-2`, `primary-soft`, `primary-hover`, `primary-row`,
  `lv-error`/`lv-warn`/`lv-info`/`lv-debug`, `syn-text`/`syn-time`/`syn-key`/`syn-number`/`syn-string`/`syn-ident`/`syn-module`/`syn-stack`/`syn-caused`,
  `warn-*`, `ok-*`, `error-*`, `find`, `find-current`, `placeholder`, `backdrop`, `backdrop-strong`, ...;
- the indexed ones: `ansi-0..15`, `ansi-bg-0..15`, `field-bg-0..6`, `field-fg-0..6`.

The full, current list is `tokens::all_names()`; open `log_nsh.json` for every name with a value. Colors carry
meaning (red only for errors, amber for warnings, the accent for what can be pressed), so keep each token's job
when choosing a value; the tests in `log_core/src/zed_theme.rs` (`text_reads_on_its_grounds_in_every_theme`,
`states_show_on_every_ground_in_every_theme`) say what contrast the built-in themes keep. `faint` and `hint` write
words: 4.5:1 on `background` and `sidebar`, 3:1 on `muted` and `primary-row`, and paler than `muted-foreground`;
`tests/views/kit_themes_contrast.rs` checks that in the files themselves.

## Adding a token

The app reads its own tokens as methods of `tokens::AppTheme` (`theme().syn_key()`, the name with `-` as `_`).
To add one: add `method => "token-name"` to the `app_tokens!` list in `src/tokens.rs` (the one list; it generates the
trait, its impl and `APP_TOKENS`) and its field to `log_core`'s `for_each_color_token`, then give it a value in every
theme file with the generator (`tests/views/kit_themes_gen.rs`). `kit_tokens_store` and `app_tokens_are_the_names_the_themes_set`
fail until the list, `all_names()` and the files agree.

## Adding a family

1. Copy `log_nsh.json` to `<family>.json` here and change `name`, `names` and the values (both halves; for a
   family with one appearance only set `"appearances"` and fill both halves with it).
2. Add it to `BUILT_IN` in `src/themes.rs` (the order is the order of the list; "log_nsh" stays first).
3. Run `cargo test --features testing --test views kit_tokens_store`: it checks the file sets every name in both halves and
   that nsh ignored nothing.

## Where these files came from

They were generated once by `tests/views/kit_themes_gen.rs` (an `#[ignore]` test) from the Zed themes of One, Ayu and Gruvbox
(`crates/log_core/assets/themes`, MIT, see `LICENSES` there) mapped by `log_core::zed_theme`, and "log_nsh Light"
(`LOG_NSH_LIGHT`): same values as before, checked bit for bit. The files are the source of truth now: edit them
directly. Re-running the generator overwrites them.
