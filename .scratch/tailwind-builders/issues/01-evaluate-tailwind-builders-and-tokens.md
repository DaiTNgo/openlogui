# 01: Evaluate moving the UI tokens to nsh-core's Tailwind builders and `Tokens`

**Type:** research (no code changes; the answer is a decision plus, if "yes", a set of tickets)

**Status:** resolved

**Blocked by:** None

## Question

log_nsh hand-writes its design tokens in `crates/log_nsh/src/kit.rs`: `pal` (color tokens read with `pal::X.get()`), and the constants `sp`, `radius`, `size`, `font`, `alpha`, used as `.gap(px(sp::SM))`. `nsh-core` 0.10.0 ships a token system of its own: Tailwind builders (`.gap_2()`, `.p_4()`, `.rounded_md()`…), Tailwind classes (`"flex gap-2"`), a theme configurable from the `"tailwind"` object of `nsh.json` (spacing, colors, radius, fontSize, fontWeight, shadow…), and runtime `Tokens` (colors per light/dark appearance, numbers and font families by name). log_nsh uses none of it: `nsh.json` has no `"tailwind"` key, and `src/` has no `.class(`, `.gap_N(` or `tailwind` use.

Should log_nsh move to those builders and to `Tokens`, partly or wholly, and what would it cost and win?

## Direction decided by the owner (2026-12-20)

Use the `nsh-core` builders and tokens for everything; do not build a home-made token layer next to them. So the default answer is **adopt fully**, and this ticket finds out how, not whether: what blocks it, in what order to do it, and what `nsh-core` still lacks. "Keep `kit.rs`" or a partial move is allowed only for a thing the research shows `nsh-core` cannot do, and each such thing is named with the proof (and, where it is a gap in `nsh-core`, noted as something to ask of `nsh-core`, not to rebuild here). `kit.rs` shrinks to what is not a token: icon paths, small builders of repeated controls.

## What is known (read from the code, 2026-12-20)

- `kit.rs` `pal`: about 100 color tokens declared once by `log_core::for_each_color_token!` (`zed_theme.rs`), stored as `AtomicU32`, set by `pal::apply` when a Theme is shown (`theme_ui.rs`), after which `ThemeState::generation` is bumped and the window builds its content again. About 1,000 reads of `pal::X` in 35 files.
- `sp` has steps 1, 2, 3, 4, 6, 8, 10, 12, 14, 16, 20, 24. Use counts of `.gap(px(sp::..))`: SM 158, MD 128, XS 79, LG 41, XXS 22, XL 14, XL2 5, XXXL 2, XXL 1.
- `size` holds named component sizes (BTN, ROW_H, FIELD_H, TAB_BAR_H…), some derived (`FIELD_INSET = (FIELD_H - 2 - BTN_SM) / 2`); `font` holds sizes and derived widths (`MONO_CHAR_W`, `TREE_INDENT`).
- `tests/no_literals.rs` keeps `px(n)` (n not 0 or 1), `FontWeight(n)` and hex colors out of every file but `kit.rs` (ceilings all 0; `// token-ok: <reason>` opts a line out).
- `nsh-core` 0.10.0: `gap_2()` is tested equal to the class `gap-2`; the spacing step is `spacing: 0.25 * rem` by default and the `"spacing"` key sets it; `ClassTokens` / `Tokens` carry named colors per appearance, named numbers (`radius-*`, `text-*`) and fonts, and "when the tokens change, only they are parsed again".
- History: `.scratch/ui-tokens-layout-shift/` is the review that completed the current scale (01 length scale, 11 `no_literals` guard). The Tailwind option does not appear in it.

## To find out

1. **Does the builder API cover what the app writes?** List the builders and classes of `nsh-core` 0.10.0 for: gap, padding, margin, width/height, min/max, radius, border width, font size and weight, line height, opacity. Which of the app's `px(...)` calls have a builder, and which do not (fixed pixel heights like `ROW_H`, derived sizes, `MONO_CHAR_W`)?
2. **Can the scale match `sp`?** With `"spacing": 1`, is `gap_6` = 6 pt, `gap_3` = 3, `gap_10` = 10, `gap_14` = 14? Or is the numbering limited to the default Tailwind steps (no 3, 10, 14)? Same for `radius` (2, 3, 5, 7, 8) and `font` (10.5, 11, 11.5, 12.5): can named steps (`radius-card`, `text-cap`) carry them, and are they usable from builders as well as classes?
3. **Named tokens or numbered steps?** `sp::SM` says what it is for; `gap_2` says only how big. Can `nsh.json` / `Tokens` give names to steps, so the code reads `gap_sm` or `rounded_card`, and does the builder API accept names, or only classes?
4. **Colors through `Tokens`.** Can all `pal` tokens (including `BACKDROP` with alpha, the ANSI and FIELD arrays, and computed helpers `tint`, `blend`, `hovered`, `overlay`) be `Tokens`? What stays outside (colors computed from a value at paint time: Value Colors, Phrase colors, Highlight Palette)? Light/dark is a per-token pair there; the Theme here is a whole set from a Zed theme file (`zed_theme.rs`), set at run time.
5. **Theme switch cost.** Today a Theme change rebuilds the whole window (`generation`). With `Tokens`, does a switch really re-parse only the classes that use tokens and leave the rest, and does it also repaint without a rebuild? Measure on a window with the Main View full of rows (the app must stay fine on a PC without GPU, WARP; see the Cloud PC target). A prototype in a scratch branch is welcome; do not run `cargo build`/`cargo check`, run only a related `cargo test --test <name>`.
6. **Performance of classes vs builders.** Builders resolve at compile time; classes are parsed (with a cache). The row painter and the Column Header are hot paths (see `.scratch/row-draw-cost/`). Is there any cost per row or per frame?
7. **The literal guard.** `.gap_2()` has no `px(`, so `no_literals` would not see it. Is a new guard needed (no builder step outside the app's scale, no `[13px]` arbitrary value, no hex in a class), and can it be done as a test like today's?
8. **Migration size and order.** Count the call sites to change: `px(sp::..)`, `px(radius::..)`, `px(size::..)`, `px(font::..)`, `pal::X.get()`. Can it be done mechanically (one pattern per kind) and in separate steps that each leave the app working, starting with the one that wins most?
9. **Version risk.** `nsh-core` is pinned at `=0.10.0`; 0.8.1 and 0.9.0 are in the registry cache too. Which of this exists in 0.8/0.9, so which version introduced it, and is it stable (any `unstable`/changelog note)? What would an upgrade of nsh-core cost if the app leaned on it more?
10. **What would not change.** Settings that live in `pal`-like process state (`data_font`), the Highlight Palette tone, `ansi.rs` and `filter_hl.rs` caches that hold computed colors and must be recomputed on a Theme change.

## Answer to give

A short decision note appended under `## Answer`:

- the plan to **adopt fully**, with the exceptions (if any) each proved by something `nsh-core` cannot do;
- a table: token kind (color, spacing, radius, size, font, alpha) × (move to `nsh-core` / exception) with the reason in one line, and for each exception what would have to exist in `nsh-core` to remove it;
- how names are kept (question 3): the app's words (`sm`, `card`, `btn`) must survive as token names, not become bare numbers;
- the measured Theme-switch cost and row-draw cost, if a prototype was made;
- a list of follow-up tickets in this folder, each leaving the app working and `no_literals` green, and the new guard from question 7;
- an ADR recording the decision (one token system, `nsh-core`'s), so a home-made one is not started again.

## Out of scope

- Changing any color, size or spacing value (the move must look the same).
- Changing the Theme format (Zed JSON) or the rules of what a color means (red only for errors, amber only for warnings, accent only for what can be pressed or chosen; ADR-0016 and the Palette decisions).

## Answer

Researched 2026-12-20 by reading `nsh-core` 0.10.0 / `nsh-macros` 0.10.0 and counting call sites in `crates/log_nsh/src`. **Nothing was built, run or measured** (AGENTS.md: no `cargo build`); the performance questions (5, 6) are open and go to ticket 03.

### What `nsh-core` really offers

| Piece | Customizable? | Evidence |
|---|---|---|
| Spacing builders `.gap_2()`, `.p_1p5()`, `.h_6()`… | **No.** A fixed table of 34 steps (4 pt steps: `0p5`=2, `1`=4, `1p5`=6, `2`=8, `2p5`=10, `3`=12, `3p5`=14, `4`=16, `5`=20, `6`=24 … `96`=384), compiled in by the `style_helpers!` macro (`nsh-macros/src/lib.rs`, `STEPS`). `"spacing"` in `nsh.json` does not reach them. | answers the owner's question: the builders cannot be re-scaled |
| Spacing **classes** `"gap-2"` and the `"tailwind"` theme in `nsh.json` | **Yes**: spacing, colors, radius, fontSize, fontWeight, shadow…, and `Tokens` names (`radius-md`, `text-sm`). | `tailwind/theme.rs` |
| Radius builders `.rounded_xs/sm/md/lg/xl/2xl/3xl/full()` | **No.** Hard-coded `px(2, 4, 6, 8, 12, 16, 24, 9999)`. | `element/style.rs` ~2176 |
| Text builders `.text_xs/sm/base/lg/xl…()` | **No.** `TextPreset(name)` looks up a static `PRESETS.text` (12/14/16/18/20/24 pt…). | `element/style.rs` ~580 |
| `.gap(len)`, `.p(len)`, `.rounded(len)`, `.h(len)`, `.text_size(len)` | Take any `Length`; this is what log_nsh calls today with `px(const)`. | `style_helpers!` |
| Colors: `.bg(c)`, `.text_color(c)`, `.border_color(c)` | Take `impl IntoReactive<AdaptiveColor>` (a color, a signal, or a closure); `AdaptiveColor` = one light + one dark value. | `element/style.rs` 2160 |
| `Tokens` (named colors per appearance, numbers, fonts), `tokens()` (reading it subscribes) and `set_tokens(..)` (runtime) | Yes, and **reactive**: "new tokens reach what read them". | `element/ambient.rs` 627–642 |
| Class strings from Rust | **No public Rust entry found** (`class(...)` exists only on the JS path). Classes (and so token-driven radius/text/spacing) are for the TS/JS side; Rust uses builders. | grep of `src/` |

Also: the Tailwind layer is in 0.8.1 and 0.9.0 too (`src/tailwind/`, `element/tokens.rs`, `set_tokens`), so "it is new in 0.10" is **wrong**; the likely reason `kit.rs` does not use it is history, not absence. (Only file presence was checked in 0.8/0.9, not behavior.)

### Findings per question

1. **Coverage.** Spacing, padding, margin, width, height, min/max, gap, border width, opacity and colors all have a builder or take a `Length` / `AdaptiveColor`.
2. **The scale: `sp` is the Tailwind scale.** `XXS` 2 = `0p5`, `XS` 4 = `1`, `SM` 6 = `1p5`, `MD` 8 = `2`, `LG` 10 = `2p5`, `XL` 12 = `3`, `XL2` 14 = `3p5`, `XXL` 16 = `4`, `XXXL` 20 = `5`, `SECTION` 24 = `6`. Only `HAIR` (1) and `TINY` (3) have no step. So `.gap(px(sp::SM))` becomes `.gap_1p5()` with the same value. **Radius does not fit**: app `XS`2 `SM`3 `MD`5 `LG`7 `XL`8 vs builders 2, 4, 6, 8, 12 (only 2 matches; `MD` is the busiest, 202 uses, 5 → 6). **Font sizes do not fit**: app 10.5 / 11 / 11.5 / 12 / 12.5 / 13 / 14 / 18 vs presets 12 / 14 / 16 / 18 / 20 (only 14 and 18). **Component sizes** on the 4 pt grid fit (`BTN` 24, `BTN_XS` 20, `SMALL_BAR_H` 28, `TAB_BAR_H` 32, `BOTTOM_ROW_H` 36, `BAR_H` 44, `ICON` 14, `ICON_SM` 12, `ICON_XS` 10, `ICON_LG` 16); off the grid and so with no builder: `ROW_H` 26 (106 uses), `BTN_SM` 22 (82), `FIELD_H` 30, `TITLE_BAR_H` 34, `BADGE_H` 18, `BOTTOM_TAB_H` 29, `DOT` 7, switch sizes.
3. **Names.** Builder names are numbers (`gap_1p5`), not purposes. Colors can keep purpose names as `Tokens` names (`"accent"`, `"error-soft"`), but from Rust they are strings (`tokens().color("accent")`): a typo is found at run time, not compile time, unless a thin list of name constants exists (which is a small home-made layer; the owner must accept or refuse it).
4. **Colors.** All `pal` tokens fit `Tokens` colors (`BACKDROP*` alpha too, via `AdaptiveColor`/Rgba). A Theme (one Zed file) sets light and dark to the same value, or the app picks one appearance. The computed helpers (`tint`, `blend`, `hovered`, `overlay`, `accent_a`, about 50 uses) stay Rust functions over `AdaptiveColor`/`Hsla`; they are not tokens. Value Colors, Phrase colors, Syntax paint and the Highlight Palette are computed `u32`s and stay `rgb(u32)`; they were never `pal` tokens.
5. **Theme switch.** `set_tokens` is reactive, so a switch **could** repaint without rebuilding the window, but only for colors read reactively (`.bg(move || tokens()...)`). Each reactive color is one binding per element; on thousands of rows that cost is unknown. If colors are read once at build time (as `pal::X.get()` is now), `Tokens` buys nothing over today's `AtomicU32` and the window still rebuilds. **Unproven; needs a prototype (ticket 03).**
6. **Builders vs classes at run time.** Builders are compile-time constants (no parse). Rust has no class path, so there is no class-parse cost to worry about. The Parsed View rows are already plain views, "not a canvas" (`grid.rs` 1540), built with builders; moving `px(sp::X)` to `gap_N()` changes no value and adds no work.
7. **Guard.** `no_literals` can stay as is: it bans `px(n)`, so it keeps new code on builders or named sizes. The only new check is "no `kit::sp` / `radius` / `font` imports" once those modules are gone.
8. **Size of the move** (counted 2026-12-20, `crates/log_nsh/src`): `px(sp::` 1,399; `px(radius::` 282; `px(size::` 318; `px(font::` 705; `alpha::` 59; `pal::X.get()` reads 1,904 in 69 files; `pal::ANSI/FIELD[..]` 18; `pal::` helpers about 50. (The zed-themes proposal said "about 1,000 in 35 files"; it has grown.) The spacing step is mechanical, one pattern per size.
9. **Version.** Same layer in 0.8.1 / 0.9.0 / 0.10.0; no upgrade needed for any of this.
10. **Unchanged.** `data_font` (user's family and size), `ansi.rs` and `filter_hl.rs` color caches (recomputed on a Theme change), the Highlight Palette tone, icon paths in `ic`.

### Verdict

Adopt, in this order and with these limits:

| Kind | Verdict |
|---|---|
| Spacing (`sp`: gap, padding, margin) | **Move to builders now.** Exact values, mechanical, no visual change. `HAIR` 1 and `TINY` 3 stay as `.gap(px(..))`-style exceptions (no step) |
| Colors (`pal`) | **Move to `Tokens` + `set_tokens`, after a prototype** shows the theme switch and the row cost are no worse (ticket 03). Computed colors stay `u32` |
| Radius | **Needs an owner decision**: snap to builders (`.rounded_md()` etc.; 3→4, 5→6, 7→8 pt, up to 1 pt) or keep `.rounded(px(const))` as an exception. Builders cannot be re-scaled |
| Font size | **Needs an owner decision**: snap to presets (10.5…13 → 12 or 14; visible) or keep `.text_size(px(const))`. Presets cannot be re-scaled |
| Component sizes (`size`) | On-grid ones become `.h_6()`, `.size_3p5()`… ; off-grid (26, 22, 30, 34, 18, 29, 7) **stay named constants** unless the owner accepts snapping them (changes the layout, which the shift tickets tuned) |
| `alpha` | Stays (no nsh-core equivalent; they are blend ratios, not tokens) |

What would remove the exceptions: `nsh-core` taking the theme's `spacing`/radius/text scale into the builders (today only classes read it). That is a request to ask of `nsh-core`, not something to rebuild here.

### Follow-ups

- `02-spacing-to-builders.md` (task, ready)
- `03-prototype-colors-via-tokens.md` (prototype)
- `04-decide-radius-font-size-snap.md` (grilling, the owner decides)
- `05-adr-one-token-system.md` (after 03 and 04)

## Comments
