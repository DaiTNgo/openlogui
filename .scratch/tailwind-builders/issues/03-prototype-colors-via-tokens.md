# 03: Prototype — `pal` colors as nsh-core `Tokens` with `set_tokens`

**Type:** prototype

**What to build (throwaway):** In a scratch branch, make a small part of the UI (the Tab bar and the Parsed View rows) read its colors from `nsh-core` `Tokens` (`tokens().color("accent")`, reactive) instead of `pal::X.get()`, and apply a Theme with `set_tokens(..)` instead of `pal::apply` + `generation`. Answer, with numbers:

**Blocked by:** None

**Status:** needs-triage

- [ ] Does a Theme switch repaint the window without rebuilding it (no `generation` bump), including rows already built?
- [ ] Cost of one reactive color binding per element: build time and memory of a Main View with 10,000 rows, on this Mac and on a machine with no GPU (WARP, the Cloud PC target); compare with today's `pal::X.get()`
- [ ] Is it cheaper to read colors once at build time (and still rebuild on a Theme change)? Then `Tokens` gives no gain over `AtomicU32`: say so
- [ ] Can a Theme (one Zed file, a whole color set) fill `Tokens` with light = dark, and what does the app's light/dark `is_dark()` become?
- [ ] How are token names kept type-safe from Rust (a list of `&'static str` constants, or none)? Is a typo found only at run time?
- [ ] `BACKDROP` (alpha), `ANSI`/`FIELD` arrays, and the computed helpers (`tint`, `blend`, `hovered`) fit or need a decision
- [ ] A recommendation: move colors, or keep `pal` for colors and only take spacing (ticket 02)

Do not run `cargo build` or `cargo check`; run only related `cargo test --test <name>`.

## What nsh-core offers for applying a theme (read 2026-12-20, `nsh-core` / `nsh-base` 0.10.0)

Today log_nsh applies a Theme with `pal::apply(&t.tokens)` (writes `AtomicU32`s) and then bumps `ThemeState::generation`, which makes the window root rebuild `main` (`theme_ui.rs` `show`, `lib.rs` ~388). It does not use any nsh-core theme path.

nsh-core's path:

- `nsh_core::element::set_tokens(tokens)` (`element/ambient.rs`): "An app that picks its theme while it runs sets it here (`set_tokens(theme.into())` of an `nsh_base::Theme`)". It replaces the core's `app_tokens` and calls `tokens_changed`.
- `tokens()` (and `nsh_base::theme::theme()`) are reads that subscribe: "new tokens reach what read them". Only what reads colors through them updates; a color read once with `pal::X.get()` does not.
- `nsh_base::Theme` is shadcn/ui's tokens (`background`, `primary`, `muted`, `border`…, each with light and dark, plus `radius`), from a `cssVars` JSON (`Theme::from_json`, `theme_overrides`), convertible with `Into<Tokens>`. An app adds its own names (`surface`, `radius-card`) as its own tokens; the initial theme is `nsh.json` `"theme"`.
- `Tokens` API: `set_color(name, AdaptiveColor)`, `set_number`, `set_font`, `color(name)`. `AdaptiveColor` is one light and one dark value.

### Extra items for this prototype

- [ ] Map a Zed theme (`log_core::zed_theme`, about 100 token names) to `Tokens` keeping the app's own names (no need to adopt shadcn's names); light = dark for each color, since the Theme already is light or dark
- [ ] Apply with `set_tokens(..)`; confirm the whole tree repaints with no `generation` bump and no rebuild, including rows already on screen (the core's own tests call `c.set_tokens(..)` in `core/tests.rs`; read them, none was read yet)
- [ ] What happens to what reads a color once (`pal::X.get()`)? List which surfaces must move to reactive reads for a switch to show, and which can keep a rebuild
- [ ] The Theme preview (moving through the list shows each theme on the whole window; Esc restores) must keep working: check it with `set_tokens` per step and its cost
- [ ] Caches of computed colors (`ansi.rs`, `filter_hl.rs`, Value Colors, Highlight Palette tone) still need recomputing on a switch; say how they learn of it without `generation`

## Verified before the prototype (4 read-only agents, 2026-12-20; nothing built or measured)

**What `set_tokens` does** (`nsh-core` `core/components.rs` `tokens_changed`, `core/classes.rs`, `element/style.rs`, `core/views.rs`):

- It repaints a built UI **without rebuilding it**, for two kinds of consumer: Tailwind token classes (`bg-primary`; no per-element cost, shared resolved styles) and closures that read `tokens()`.
- A static color (`.bg(rgb(..))`, `.bg(AdaptiveColor)`) never changes; it has no subscription.
- A closure color costs **one `render_effect` per element that has any bound style part**; on a token change that effect re-resolves the element's whole style (static part plus every bound part) and emits a patch. One `Rc` closure per bound property. A shared `Memo<AdaptiveColor>` saves the name lookup only, not the per-element effect (the agent's inference from code, not tested).
- Rust views have **no class entry** and no token-reference type; classes are the cheap path and only TS/component parts reach them (`app_class`). So colors from Rust follow the theme only through closures.
- No benchmark exists in the crate for many bound elements.

**What log_nsh would have to change** (`pal` reads, non-test: about 1,900 in 69 files):

- About 1,134 are plain build-time reads (`.bg(rgb(pal::X.get()))`). About 704 sit inside closures, but most are builder closures that still run at build time (`dynamic` 410, `when` 130, `untracked` 20). Only about 105 are real per-property reactive closures (38 `text_color`, 35 `bg`, 32 `border_color`), and they too read an atomic, so a Theme change reaches them only through the root rebuild. About 12 are inside `.hover(|s| ..)`.
- Moving all to `Tokens` means turning about 1,134 static reads into bound closures: about one effect per colored element, on rows too. Whether that is acceptable is **exactly what the prototype must measure**; if it is not, the fallback inside nsh's own tools is still `set_tokens` with a rebuild (no gain over today's `AtomicU32` + `generation`), or token classes (not available from Rust).

**Things that break or need care with `tokens()`**:

- `tokens()` is `with_data(..).expect(..)` on the engine thread (the agent did not confirm it panics off-thread). Off-UI-thread readers of `pal` today: `ParsedRow::of` → `level_color` (`file.rs` 148) called from `spawn_blocking` in `mcp/rows.rs` (164, 197, 234); `term_shell.rs` 531 (`Carry::carry` → `parse_from(.., pal::FG, pal::CONSOLE)`); `ansi::strip` (`ansi.rs` 383; used by `mcp/term.rs` 332). Those need the colors passed in (or a plain snapshot), not a `tokens()` read.
- `grid.rs` row `Cache` keeps `ParsedRow.level_color: u32` (`file.rs` 33): stale after a switch unless the cache is dropped (today it is, because `row_list` rebuilds). Syntax Color is stored as kinds (`file.rs` 60–67) and `Paints.colors` are resolved `u32`s, so they are already theme-safe; `ansi.rs` `parse_cached` keys on the colors and self-invalidates; `filter_hl.rs` `rule_colors()` is not cached and its two effects read `generation` (only a light↔dark tone flip restarts a full paint run).
- `data_font` changes also bump `generation` (`settings.rs` 145); they are not colors and still need a rebuild path.
- Tests: `probe::use_theme` (= `pal::apply`) is used by `tests/syntax_kept.rs` with no engine; `tests/themes.rs` runs through the headless engine. `kit.rs` (about 90 lines), `ansi.rs`, `file.rs`, `marks.rs`, `filter_hl.rs` tests read `pal` without an engine.
- Theme preview today: each step is `pal::apply` (about 90 atomic stores) plus a `generation` bump that rebuilds `main`, the theme list, and a fresh `row_list` cache. Not timed.

**What nsh gives so we do not rebuild it** (from `nsh-core` / `nsh-base`):

- Read a color by name: `tokens().color("name")` (subscribes) or `nsh_base::theme().color("name")`. The typed `theme().primary` fields are shadcn's only; an app cannot add typed fields, so its own ~100 names are strings (a typo is found at run time).
- Set it: `Tokens::default()`, `set_color(name, AdaptiveColor::rgb(x, x))` for each name (light = dark), then `set_tokens(t)`. No Zed adapter exists; `log_core::zed_theme` already produces the named values, so the mapping is a small loop. Start from `nsh_base::Theme` instead of empty `Tokens` if nsh-base components are used (they read shadcn names).
- Derived colors: `AdaptiveColor::opacity/map`, `Hsla::blend/mix/mix_oklab/opacity/lighten/darken`; so `pal::tint`, `blend`, `hovered`, `overlay`, `hover_overlay`, `soft_hover_overlay`, `hover_in_hover`, `accent_a` (about 45 uses) are not needed, and hover/active/selected grounds come from `.hover(|s| ..)`, `.active(..)`, `.selected(..)` which take the same colors. A derived token can also be written in the theme data (`color-mix()` is accepted).
- Platform controls (menus, alerts) follow `set_tokens` too.

**What the prototype still has to answer** (the checklist above stands): measured cost of one effect per colored element on a 10,000-row Main View and on a no-GPU machine; whether a Theme switch is fast enough to keep the live preview in the theme list; how the off-thread readers get their colors.
