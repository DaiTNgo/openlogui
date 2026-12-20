# 21: Themes as families with a light and a dark variant, following the system

**What to build:** (owner, 2026-12-20) A Theme is a **family** (One, Ayu, Gruvbox, Dracula…) with a light and a dark variant. The user picks the family and an Appearance: **System** (default), **Light** or **Dark**; the app shows the family's variant for the resulting appearance, and follows the OS when it flips, with no restart.

**Blocked by:** 14, 20 (token names), done before 15 moves many call sites (the reads must be written for adaptive colors from the start)

**Status:** needs-triage (one verification first, below)

## Facts (read 2026-12-20, nsh-core 0.10.0 / nsh-base 0.10.0 and nsh.dev/docs/rust/#theme)

- A token is an `AdaptiveColor { light, dark }`; nsh shows the half of the current appearance. Docs: a binding such as `.bg(move || theme().primary)` "changes color natively, with no render" when the system switches appearance.
- `nsh_core::element::set_color_scheme(Appearance::{System, Light, Dark})` forces the surface's appearance (TS `setColorScheme`; `nsh.json` `"appearance"`). `nsh_core::element::dark()` reads the appearance now ("Theme colors follow it without this; read it for anything else"); `element::color(adaptive)` resolves one color for it.
- Zed theme files are already families: `one.json` = One Dark + One Light, `ayu.json` = Ayu Dark / Light / Mirage, `gruvbox.json` = Dark/Light × Hard/Soft. `Catalog` today lists every variant as a theme of its own (`ThemeEntry { name, dark, tokens }`); the file's `"name"` (the family) is dropped by `parse_file`.

## Design

1. **Catalog**: `Family { name, light: Vec<Variant>, dark: Vec<Variant> }` from the file's `"name"`; each side has a default (first, or "Hard/Soft" variants listed as choices). A family with one appearance only (many Dracula files are dark only) says so and uses its variant for both.
2. **Tokens**: for each name `AdaptiveColor::rgb(light_variant_value, dark_variant_value)` (instead of light = dark), set once per family change with `set_tokens`; `set_number("dark", ..)` goes away, `dark()` replaces it. `BACKDROP*` keep their alpha in both halves.
3. **Settings**: `theme` (the family, existing choice name) and a new `appearance` = System / Light / Dark. Changing `appearance` calls `set_color_scheme(..)`, so platform controls, scroll bars and the OS-following part follow too.
4. **Reads**: the build-time reads of ticket 15 collapse an `AdaptiveColor` to the `u32` of `dark()` now. The root `dynamic` reads `tokens()` **and** `dark()`, so an OS flip rebuilds the window like a theme switch does (~17 ms engine time on the real app, ticket 03). The snapshot of ticket 14 holds the resolved colors and is rewritten when either changes. Closures on small surfaces may bind the `AdaptiveColor` itself and flip natively without a rebuild.
5. **What reads the appearance**: `is_dark()` / `pal::tone()` (Highlight Palette tone), `ansi.rs` and `filter_hl.rs` caches (their tone-flip restart), Value Colors: all read `dark()`.
6. **Theme list and preview**: the list shows families; previewing a family shows the variant of the current appearance; Esc restores. A variant is still reachable (Gruvbox Hard/Soft) as a second choice under the family.
7. **User theme files** keep working as they are (families by their `"name"`).

## To verify first (a short test, headless engine, `nsh-testing`)

- [ ] `dark()` is reactive (a closure or `dynamic` reading it re-runs when the appearance flips) and `set_color_scheme(Appearance::Dark)` changes it (the harness can set the environment's `dark`; if it cannot, say so and test `set_color_scheme` alone)
- [ ] A static `.bg(AdaptiveColor)` shows the dark half after the flip without a rebuild (so surfaces may keep adaptive colors)
- [ ] The root `dynamic` with `tokens(); dark();` rebuilds once per flip, not twice (the flip and a `set_tokens` in the same turn)

## Acceptance

- [ ] Settings › Appearance: Theme (family) and Appearance (System / Light / Dark); both kept across a restart
- [ ] With System, flipping macOS between Light and Dark switches One Light ↔ One Dark live, and the Theme list, the Main View rows, the Bottom View and the Highlight Palette follow
- [ ] With Light or Dark chosen, the OS flip changes nothing
- [ ] A family with one appearance only shows its variant in both and the Settings says "Dark only"
- [ ] The Theme preview (arrow keys) and Esc keep working; one step on the 10,000-line file stays near today's ~18 ms engine time
- [ ] Not measured here: the Cloud PC (WARP), the OS flip on Windows 11 and Linux (nsh reports the scheme per platform; check each)
