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
