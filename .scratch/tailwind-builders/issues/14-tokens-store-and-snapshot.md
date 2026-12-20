# 14: Colors as nsh `Tokens`: the store, the snapshot, the root rebuild

**What to build:** The foundation, with no call site moved yet. In `log_nsh`: `to_tokens(&zed_theme::Tokens) -> nsh Tokens` (every color token by the app's own names, generated from `log_core::for_each_color_token!`; `ANSI0..15`, `ANSI_BG0..15`, `FIELD_BG0..6`, `FIELD_FG0..6`; `BACKDROP*` with alpha; `set_number("dark", 0|1)`), light = dark. `theme_ui::show` applies a Theme with `set_tokens(..)` and also writes a **snapshot** (`RwLock<Arc<Tokens>>`, written on the UI thread) that any thread may read, because `tokens()` panics off the engine thread ("no reactive runtime"). The window root reads `tokens()` in its `dynamic` (the rebuild), so `set_tokens` alone repaints. `pal` keeps working beside it until ticket 18.

**Blocked by:** None

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] `to_tokens` has a test with no engine: every name of every theme of the Catalog (incl. user themes) reads back exact (the prototype test: 828 reads, 0 off)
- [ ] `BACKDROP`, `ANSI*`, `FIELD_*` round-trip tested too (the prototype skipped them)
- [ ] `is_dark()` and the Highlight Palette tone read `dark` from the tokens (snapshot off the engine thread, `tokens()` on it)
- [ ] Before the first `set_tokens` is applied the tokens are empty: the first build must not panic (the snapshot is written before `set_tokens`; say what a missing name does: today it falls back to `pal`, after ticket 18 it must be a loud failure in tests)
- [ ] Light and dark values: ticket 21 (families, system appearance) changes `to_tokens` from light = dark to a pair of variants; write `to_tokens` to take both variants from the start (`to_tokens(light, dark)`, equal when a family has one appearance)
- [ ] Read through `nsh_base::theme()` where the name is a shadcn one (typed field, `theme().primary`) and `theme().color("name")` for the app's own; it is `tokens()` plus a per-thread cache and panics off the engine thread too (test `theme_off_thread_panics`)
- [ ] Set a `selection` token: every nsh-base component draws `theme().selection()` (`selection`, else `primary` at 22%)
- [ ] Token names: one `NAMES` list generated from the same macro; decide with the owner whether a typed accessor (`c!(ACCENT)`-style macro that fails at compile time) is acceptable, since plain `tokens().color("ACCNET")` is found at run time only
- [ ] A Theme preview step (theme list arrow keys) on a 10,000-line file costs no more than today (prototype: 17.6 ms engine time vs 18.3–19.3)

## Final design (theme-4: the snapshot is gone)

There is no global `0xRRGGBB` snapshot, no `c!`/`cr!`/`Name`, no `_u32` helper. The only color API is nsh's `theme()`:

- Engine thread: `nsh_base::theme()` (typed shadcn fields), `theme().color("name").unwrap()` / `theme().color(&format!("field-bg-{i}")).unwrap()` (no wrapper; a typo is caught by the test `every_color_literal_in_src_is_a_token`), `nsh_core::element::dark()`. `tokens::apply(light, dark)` is just `set_tokens(to_tokens(..))`; `tokens::track()` only reads `tokens()` and `dark()` (the window root's rebuild).
- Off the engine thread (spawn_blocking, the Lit emulator, tests with no engine) the color comes as a VALUE: `tokens::Palette { tokens: Arc<Tokens>, dark }`. `Palette::now()` (engine thread, subscribes) is taken where a job starts and passed in; `Palette::of(&Zed)` / `of_pair(light, dark)` / `with_dark(bool)` build one with no engine. `color(name) -> u32` (`backdrop*` keep alpha), `resolve(AdaptiveColor)`, `adaptive(name)`, `ansi(i)`, `ansi_bg(i)`, `field_bg/fg(i)`, typed helpers (`fg()`, `bg()`, `error()`, `syn_*()`, `lv_*()` ...), `is_dark()`, `tone()`. `==` is pointer identity of the Tokens plus the flag: a cache keeps the Palette next to what it holds and compares (`ansi::parse_cached` does).
- `ansi::Lit` (nsh's Terminal asks it for lines off the engine thread) reads an `ansi::Shared` handle the root keeps at `Palette::now()` in an effect.
- Rows keep no color: `ParsedRow` holds the level and `message_syntax(&Palette)`, `level_rgb(&Palette)` color at draw time.
- Before the first Theme lands (`set_tokens` is an action) every read is magenta and quiet; the window root rebuilds when the Tokens arrive.

## Final design 2 (theme-5: themes are nsh theme files)

Themes are defined the way nsh defines them: one file per family, `crates/log_nsh/assets/themes/<family>.json` (`log_nsh`, `one`, `ayu`, `gruvbox`), in nsh's `cssVars` format (`light` and `dark` halves holding the 31 shadcn names and every token of `tokens::all_names()`; `README.md` there says how to write one and how to add a family). Zed JSON is no longer how a theme is shown.

- Loader: `log_nsh::themes::Catalog::load(user_dir)` (`Family`, `Variant`, `Appearances`, `ThemeSource`; `parse_nsh`). The built-in files are `include_str!`ed (`BUILT_IN`) and read by `nsh_base::Theme::from_json_lenient` (what nsh ignores is logged and kept in `Catalog::ignored`; the built-in ones ignore nothing, a test checks). The user's `themes/*.json` are accepted in BOTH formats: an nsh `cssVars` file as it is, a Zed file converted in memory by `log_core::zed_theme::import` (+ `tokens::to_tokens`). A broken file is in `Catalog::errors` and Settings says so, as before.
- What the file adds to nsh's format (nsh ignores it): `appearances` (`light`/`dark` for a one-appearance family; both halves hold its colors), `names` (the default variant of each side) and `variants` (Gruvbox Dark Hard...: `{name, appearance, cssVars: {<appearance>: {..}}}`).
- Show: `Family::tokens(light, dark)` is the file's Tokens as `Theme::into_tokens` gives them (default variants: exactly the file; an extra variant replaces the half of its side); `tokens::apply(tokens)` is `set_tokens`. Preview, Esc and Appearance (`set_color_scheme`) in `theme_ui.rs` are unchanged for the user.
- `to_tokens` / `names_of` are only the importer's, the generator's and `Palette::of` (engine-free tests); `LOG_NSH_LIGHT` is the generator's input, a fallback before the first Theme lands (`ansi::Shared`, `Search::color`) and `log_core` tests. `log_core` has no nsh-base: it keeps the Zed importer (`zed_theme::import`) and, with the `bundled-zed` feature (a dev-dependency of log_nsh), the Zed files and `bundled()`.
- Generated once by `tests/gen_themes.rs` (`cargo test --features testing --test gen_themes -- --ignored`): it re-reads each file with `parse_nsh` and asserts every color equals `to_tokens`' (bit-exact RGBA, both halves; 276/276/414/828 reads for log_nsh/One/Ayu/Gruvbox). The files are the source of truth from then on.
- Tests: `tests/tokens_store.rs` (every built-in file parses with zero ignored entries and sets every name in both halves and in each variant; the Catalog offers what it offered; user files in both formats), `tests/views/themes.rs` (what the window shows equals the Zed theme the file was generated from; an nsh user file lists and shows), the scan test `every_color_literal_in_src_is_a_token`.
