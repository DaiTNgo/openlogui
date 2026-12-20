# 20: Token names: shadcn's where the meaning is the same, kebab-case app names for the rest

**What to build:** `to_tokens` (ticket 14) gives each color the name below, so nsh-base components, Tailwind classes (`bg-primary`) and platform controls read the app's theme. The Rust fields of `log_core::zed_theme::Tokens` and the Zed mapping do not change; the rename is one table at the `Tokens` boundary, and call sites use the new names (ticket 15).

**Blocked by:** 14 (decide before 15 moves call sites)

**Status:** needs-triage (owner confirms the proposed pairs marked ?)

Why: `nsh_base::Theme` has the shadcn names as typed fields (`background`, `foreground`, `card`, `popover`, `primary`, `secondary`, `muted`, `accent`, `destructive`, `border`, `input`, `ring`, each with `-foreground`, `chart-1..5`, `sidebar*`) and fills any it does not get from its **light default**. Left unset, nsh-base components and token classes would show shadcn's default colors on a dark Zed theme.

**Trap:** shadcn `accent` is the *hover / selected surface*, not the brand color. The app's `ACCENT` (the blue of what can be pressed) is shadcn `primary`. Do not map `ACCENT` to `accent`.

| App token | nsh / shadcn name | Note |
|---|---|---|
| BG | `background` | |
| FG | `foreground` | |
| CHROME | `muted` ? | bars, tab bar ground |
| MUTED | `muted-foreground` | |
| DOCK | `sidebar` ? | docks |
| FG | `sidebar-foreground`, `card-foreground`, `popover-foreground`, `secondary-foreground`, `accent-foreground` | same value, set every `-foreground` the app can show |
| LINE | `border`, `sidebar-border` | |
| CONTROL_EDGE | `input` | field edge |
| ACCENT | `primary` | brand blue |
| (white on blue, today `BG`) | `primary-foreground` | new, needs a value per theme |
| ACCENT_RING | `ring`, `sidebar-ring` | focus ring |
| ERROR | `destructive` | red only for errors stays true |
| HOVER | `accent` ? | hover ground; `accent-foreground` = FG |
| BG (overlays) | `card`, `popover` | |
| CHROME | `secondary` ? | `secondary-foreground` = FG |
| ACCENT / ACCENT_SOFT | `sidebar-primary`, `sidebar-accent` | |
| ANSI0..15 | `chart-1..5` ? | only if charts (Plot) are used; otherwise leave unset |

Names with no shadcn equivalent keep a **lowercase kebab-case app name** (nsh's own tokens such as `radius-card` do the same), grouped by prefix so a typo is easy to see:

- `primary-hover`, `primary-lift`, `primary-lift-edge`, `primary-text`, `primary-soft`, `primary-border`, `primary-row`, `primary-wash`, `primary-wash-edge`, `primary-off` (the `ACCENT_*` family; "accent" is taken by shadcn)
- `fg-2`, `hint`, `faint`, `ghost` (text steps), `line-soft`, `line-faint`, `cell-line`, `sep`, `track-off`, `scroll-thumb`, `backdrop`, `backdrop-strong`
- `sunk`, `console`, `well`, `row-hover`, `selected`, `ruler`, `ruler-match`, `find`, `find-current`, `placeholder`, `kept`
- `error-soft`, `error-edge`, `warn`, `warn-text`, `warn-dot`, `warn-soft`, `warn-edge`, `warn-ink`, `ok-text`, `ok-dot`, `ok-soft`, `ok-soft-hover`, `ok-edge`
- `lv-error`, `lv-warn`, `lv-info`, `lv-debug`, `syn-text`, `syn-time`, `syn-key`, `syn-number`, `syn-string`, `syn-ident`, `syn-module`, `syn-stack`, `syn-caused`, `source`
- `ansi-0..15`, `ansi-bg-0..15`, `field-bg-0..6`, `field-fg-0..6`, number `dark`

- [ ] One table in `to_tokens` from Rust field to token name(s); one value may fill several names (e.g. `FG` → `foreground` + every `-foreground`)
- [ ] Every shadcn name nsh-base components read has a value in every theme (test: for each Catalog theme, none of the 32 shadcn names is missing, so no light default leaks into a dark theme)
- [ ] The pairs marked ? are confirmed or replaced by the owner (checked on screen, light and dark)
- [ ] The names stay the app's words where shadcn's would say something else (`primary-soft`, not `accent-soft`); update `CONTEXT.md` if it names tokens
- [ ] A test lists the names set and fails on a name used in code that is not set (the run-time typo net of ticket 14)

- [ ] `selection` (the highlight of a selection, read by every nsh-base component) is set per theme, from the app's SELECTED or a text-selection color
- [ ] Each name gets a light value and a dark value from the family's two variants (ticket 21)
