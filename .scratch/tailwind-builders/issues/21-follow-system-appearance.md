# 21: Themes as families with a light and a dark variant, following the system

**What to build:** (owner, 2026-12-20) A Theme is a **family** (One, Ayu, Gruvbox, Dracula…) with a light and a dark variant. The user picks the family and an Appearance: **System** (default), **Light** or **Dark**; the app shows the family's variant for the resulting appearance, and follows the OS when it flips, with no restart.

**Blocked by:** 14, 20 (token names), done before 15 moves many call sites (the reads must be written for adaptive colors from the start)

**Status:** implemented on branch claude/tokens-21-appearance-da16c8 (not compiled or tested by the agent; owner runs `cargo test --test views themes`). Setting `appearance` (`system`/`light`/`dark`, default system) in `settings.tsv` next to `theme` (a family name; old variant names migrate at start).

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

## Verified (2026-12-20, `tests/tokens_proto.rs` `appearance_reaches_what_reads_it`, headless; `proto::ProtoAppearance`)

- [x] `dark()` is reactive and follows both the OS flip (`Headless::set_environment(.., color_scheme = Dark)`) and a forced scheme: a closure `.bg(move || if dark() {..})` re-ran on the flip; forcing `Appearance::Light` while the OS is dark showed light, `System` returned to dark.
- [x] A static `.bg(AdaptiveColor::rgb(0xFFFFFF, 0x000000))` showed the dark half after the flip with no rebuild of its own (so surfaces may keep adaptive colors and flip natively).
- [x] A `dynamic` reading `tokens()` and `dark()` rebuilt **once** per OS flip (builds +1). A flip and a `set_tokens` sent as two separate actions rebuild twice (+2), so a Theme change and an appearance change in the same user action should be applied in one `set_tokens` call and one `set_color_scheme` call, in that order, to keep it at one or two builds. Not tested: both in a single engine turn.

Not verified: Windows 11 / Linux reporting of the system scheme (the test simulates the platform report), the Cloud PC.

## Acceptance

- [ ] Settings › Appearance: Theme (family) and Appearance (System / Light / Dark); both kept across a restart
- [ ] With System, flipping macOS between Light and Dark switches One Light ↔ One Dark live, and the Theme list, the Main View rows, the Bottom View and the Highlight Palette follow
- [ ] With Light or Dark chosen, the OS flip changes nothing
- [ ] A family with one appearance only shows its variant in both and the Settings says "Dark only"
- [ ] The Theme preview (arrow keys) and Esc keep working; one step on the 10,000-line file stays near today's ~18 ms engine time
- [ ] Not measured here: the Cloud PC (WARP), the OS flip on Windows 11 and Linux (nsh reports the scheme per platform; check each)
