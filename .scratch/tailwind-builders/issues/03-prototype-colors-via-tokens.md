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

## Proposed direction: two steps, step 1 uses only what nsh offers (2026-12-20)

The all-reactive route costs about one effect per colored element (see "Verified before the prototype"), unmeasured and risky on a machine without a GPU. So the prototype tests a cheaper first step, and only goes reactive where it must.

**Step 1: nsh's `Tokens` as the store, a rebuild as the repaint.**

- Theme in `nsh_core::element::Tokens`: map each Zed theme to the app's named colors (`Tokens::set_color(name, AdaptiveColor::rgb(x, x))`, light = dark) and apply it with `set_tokens(..)`.
- Colors are read with `tokens().color("name")` at build time; `pal::X.get()`, the `AtomicU32` statics and `pal::apply` go.
- The window root becomes `dynamic(move || { tokens(); untracked(main) })`, so `set_tokens` alone triggers the rebuild; `ThemeState::generation` and its other readers (`filter_hl.rs`, `bottom/view.rs`, `agent_group.rs`) read the same `tokens()` signal instead.
- Derived colors use nsh's `Hsla` / `AdaptiveColor` helpers (`blend`, `mix`, `opacity`, `darken`, `lighten`) and `.hover(|s| ..)`, `.active(..)`, `.selected(..)`; `pal::tint`, `blend`, `hovered`, `overlay`, `hover_overlay`, `soft_hover_overlay`, `hover_in_hover`, `accent_a` are removed (about 45 uses).
- Platform controls (menus, alerts) follow `set_tokens` for free.
- No per-element effect is created: the reads happen once per rebuild.

**Step 2 (only if step 1 is too slow): reactive closures** (`.bg(move || tokens().color(..))`) in the few surfaces that need a switch without a rebuild, for example the theme list preview. Each closure is one effect per element, so keep them to a handful of elements.

### What the prototype must settle

- [ ] Time of one Theme switch with step 1 on a 10,000-row Main View, on this Mac and on a no-GPU machine (WARP); compare with today's `pal::apply` + `generation` rebuild. If equal or better, step 1 is the answer and step 2 is not built.
- [ ] Is the live preview in the theme list (a switch per arrow key) still smooth with step 1? If not, which surface is made reactive in step 2.
- [ ] Off-UI-thread readers get colors passed in instead of calling `tokens()`: `ParsedRow::of` → `file::level_color` (`file.rs` 148, used by `mcp/rows.rs` 164/197/234 inside `spawn_blocking`), `term_shell.rs` 531 (`Carry::carry`), `ansi::strip` (`ansi.rs` 383; `mcp/term.rs` 332). Decide the shape (a small snapshot of the few colors they need, taken on the UI thread).
- [ ] The row `Cache` in `grid.rs` keeps `ParsedRow.level_color: u32`; it must be dropped on a switch (today it is, as `row_list` rebuilds); confirm it still is under the new `dynamic`.
- [ ] `ansi.rs` `parse_cached` keys on the colors (self-invalidating); `filter_hl.rs` `rule_colors()` and its two effects (read `generation` today) are re-pointed at `tokens()`; `data_font` changes still need their own rebuild trigger (`settings.rs` 145), since a font is not a token color.
- [ ] Tests: `probe::use_theme` (used by `tests/syntax_kept.rs`, no engine) and the tests that read `pal` without an engine (`kit.rs`, `ansi.rs`, `file.rs`, `marks.rs`, `filter_hl.rs`) need an engine-free way to give colors; decide it (pass colors in, or a test helper).
- [ ] Token names: the app's ~100 names as the `Tokens` names; a list of `&'static str` constants is acceptable only if the owner accepts it (a typo otherwise shows at run time); say which.
- [ ] Recommendation: step 1 only, step 1 plus a few reactive surfaces, or keep `pal` with a rebuild (and why `Tokens` brings nothing).

## Prototype result

Throwaway code on branch `claude/tokens-prototype-a6a4bc`: `crates/log_nsh/src/proto.rs` (modes, `c!(X)`, `to_tokens`, snapshot, a synthetic 10,000-row view), the slice (`tab_bar.rs`, `grid.rs`, `file.rs`: `pal::X.get()` → `c!(X)`), `theme_ui::show`, the window root in `lib.rs`, and `tests/tokens_proto.rs` (3 quick tests + an ignored probe). Run: `cargo test --release --features testing --test tokens_proto -- --ignored --nocapture` (`LOG_NSH_PROTO_MODES=pal|step1|step2`, `LOG_NSH_PROTO_ONLY=syn`). Existing tests were not run. Never `cargo build`/`check`.

Modes: **Pal** = today. **Step1** = slice reads the tokens at build time, a switch is `set_tokens(..)`, the root `dynamic` reads `tokens()` (no `generation` bump). **Step2** = Step1 plus reactive closures on the slice (`.bg(move || rgb(tokens()..))`: row ground in the real app; row ground and 6 cell text colors per row in the synthetic view), root does not rebuild. `pal::apply` still runs in every mode (the rest of the app still reads `pal`); it is ~90 atomic stores, not timed alone.

### Numbers (release, this Mac, headless engine thread commits from `nsh::perf`; one process per mode for memory)

Synthetic: 10,000 whole rows (no virtual list), each = ground + hover ground + 1 stripe + 6 colored text cells.

| | build commit | RSS added by the rows | one Theme switch (engine commits) | mount items per switch |
|---|---|---|---|---|
| Pal (today: apply + generation rebuild) | 164 ms | +629 MB | 68.7 ms | 80,000 |
| Step1 (set_tokens + root rebuild) | 194 ms | +636 MB | 67.4 ms | 80,001 |
| Step2 (70,000 reactive bindings, no rebuild) | 182 ms | +728 MB | 48.3 ms | 70,001 |

Real app, 10,000-line file (the list is virtual: ~45 rows built, so these are not "10,000 rows built"), Theme list previewed over the Main View, 12 arrow steps:

| | engine ms per switch | mount items per switch | start→rows |
|---|---|---|---|
| Pal | 18.3–19.3 | 9,038 | 112–122 ms |
| Step1 | 17.6 | 9,009 | 52 ms (warm) |
| Step2 | 0.62 | 128 | 53 ms (warm) |

Reading: Step1 costs the same as today (within noise, build commit about +18% in one run, not significant: 164/194/182 ms with no repeat). Step2 saves ~30% of a switch on 10,000 rows (48 vs 68 ms) but only because the rest of the app is not rebuilt (stale in this prototype); each binding costs ≈ 1.3 KB (+92 MB for 70,000) and the switch still emits 70,000 mount items. Real-app Step2 is 0.62 ms only because it moved one ground per row. Real-app start times differ because Pal ran first in the process (cold), not because of the mode.

NOT measured / not determined: anything on the main thread (apply and draw of the mount batch) and WARP/no-GPU (no GPU here; the Cloud PC needs the owner, with `NSH_FPS=1`); smoothness of the live preview on screen; the real-app row ground did not visibly change in the 12 steps (the first themes share a white BG; the synthetic view proves the repaint: `syn-row-0` ground followed the theme in all three modes); RSS per mode in the real app (virtual list, too small, one process).

### Checklist

- [x] **Switch repaints without rebuild, rows already built?** Yes for closures (Step2: `syn-row-0` ground changed to the new theme's SELECTED with no rebuild; generation not bumped). Not for static reads. Step1 rebuilds via the root's `tokens()` read, no `generation`.
- [x] **Cost of one reactive binding**: ≈ +1.3 KB and one effect per element; 70,000 effects fire in 48 ms on a switch (≈ 0.7 µs each), build commit not clearly slower (182 vs 164 ms, single run). No-GPU: not determined.
- [x] **Read once at build time, still rebuild?** Step1 = Pal within noise (67.4 vs 68.7 ms; mount items equal). So `Tokens` gives no speed gain over `AtomicU32` + `generation`; its gains are other (below).
- [x] **Zed theme into `Tokens`, light = dark, `is_dark()`**: yes, `to_tokens` (generated from `for_each_color_token!`, 71 names + `ANSI0..15`, `ANSI_BG0..15`, `FIELD_BG/FG0..6`); `AdaptiveColor::rgb(x, x)` round-trips exactly (test: 828 reads over 12 themes, 0 off by one). `is_dark()` becomes `tokens().number("dark") > 0.5` (`set_number("dark", 0|1)`), subscribes on the engine thread; the Highlight Palette tone would read it the same way.
- [x] **Token names type-safe?** Only as a list: `proto::NAMES: &[&str]` is generated from the same macro (no hand-written list), but `tokens().color("ACCNET")` is `None`: found at run time (my `c!` goes through `pal::ACCNET` so a typo there fails to compile, which a plain-string API would not). Owner must accept strings or keep a macro like `c!`.
- [x] **BACKDROP (alpha), arrays, helpers**: BACKDROP set with `AdaptiveColor::new(rgba(v).to_hsla(), ..)`, arrays as indexed names; neither rendered nor round-trip tested (the test skips them). `tint/blend/hovered/overlay` were NOT replaced (they still read `pal::FG` etc.): not determined.
- [x] **Recommendation**: below.
- [x] **Zed theme → Tokens with app names**: done, no shadcn names.
- [x] **Apply with `set_tokens`, whole tree repaints, no `generation`, rows built**: closures yes; static colors need the root `dynamic` rebuild (Step1). Core's tests not read.
- [x] **What reads `pal` once**: every static `.bg(rgb(pal::X.get()))` (≈1,134). They need a rebuild or a closure. Surfaces still on `generation` that I did NOT re-point and that stay stale in Step1/2: `filter_hl.rs` 363/381, `agent_group.rs` 451, `theme_ui.rs` (list colors via `live()`, backdrop), the root text color. Found by reading, not run.
- [x] **Theme preview**: Step1 preview ran 12 steps at 17.6 ms engine time per step (Pal 18.3–19.3) with the Main View under the list. Frame smoothness: not determined.
- [x] **Caches (`ansi.rs`, `filter_hl.rs`, Value Colors, tone)**: not touched, not measured. By reading: they learn of a switch only through `generation` or their own keys; under Step1 they must read `tokens()` (or a snapshot) instead.
- [x] **Off-thread readers**: `tokens()` on a plain thread **panics** (test `tokens_off_thread_panics`: "no reactive runtime"). The first Step1 run died exactly so, in `nsh-tasks` (the `ParsedRow::of` → `level_color` path via `spawn_blocking`). Fixed in the prototype with a snapshot (`RwLock<Arc<Tokens>>` written by `apply` on the UI thread, read by any thread; closures use `tokens()`): Step1/2 then ran clean. Also: before the first `set_tokens` is applied `tokens()` is empty; the prototype falls back to `pal`.
- [x] **grid row `Cache` `level_color`**: `Cache` is created inside `row_list`, which Step1's root rebuilds, so it is dropped as today. By reading, not asserted by a test. In Step2 (no rebuild) `level_color: u32` stays stale: the Level cell color would not follow.
- [x] **Engine-free tests**: the snapshot is engine-free (`resolve`, `to_tokens` need no engine; the 3 quick tests run without one) and Pal is the default, so `pal`-reading tests stay green; existing tests not run.

### Recommendation

**Keep `pal` for colors now; if the owner wants nsh's own system, step 1 only.** Step 1 is neutral in cost (same switch time, same memory, same rebuild) and buys: one store (`Tokens`), nsh's `Hsla/AdaptiveColor` helpers, platform controls following the theme, and a path to token classes later. It costs: string names (run-time typos), an off-thread snapshot (`tokens()` panics off the engine thread), re-pointing the `generation` readers and the caches. Reactive closures everywhere (step 2) are not worth it: ≈1.3 KB and one effect per element, 70,000 mount items still sent per switch, and the win vs a rebuild is only ~30%. Use step 2 only for a handful of surfaces if a measured preview needs it (not shown needed: a rebuild is ~18 ms engine time on the real app). The WARP/main-thread cost is the open risk: mount items per switch are ~9,000 (real app) or 80,000 (10,000 rows) in both Pal and Step1, so the main thread cost is likely equal; verify on the Cloud PC.

## Isolation result

Asked by the owner: is the ~68 ms / 80,000 mount items of a Theme switch the color change or the rebuild around it? Cases are `LOG_NSH_CASE=<id> cargo test --release --features testing --test tokens_proto -- --ignored --nocapture isolation` (`tests/tokens_proto.rs`, `proto.rs` modes `Static`, `Memo`, `Bound`, buttons `syn-next/same/one`). Synthetic = the 10,000-row view of the first result (80,000 style items per full recolor: 10,000 × 8 colored things). 3 fresh apps × 6 switches = 18 values; min / median. "commit" = engine-thread commit time from `nsh::perf`; "items" = mount items (patches) per switch. RSS is per process, first app (one process per case).

**Important about the metric.** The commit log counts the diff and mount of the batch, not necessarily the time to run the rebuild closure itself: a rebuild that yields an identical tree logs 0 commits. So I also give the wall time of the `press` call, but it is dominated by a ~130–170 ms floor on 10,000 rows (the control, case 2, has it too), so it only shows large differences.

### Synthetic, 10,000 rows

| Case | commit min / median | items | press wall min / median | RSS |
|---|---|---|---|---|
| 1 Rebuild, same colors (Pal, `generation` bump) | 0.00 / 0.00 ms | 0 | 157 / 192 ms | +629 MB |
| 2 Color change, static rows, no rebuild (control) | 0.01 / 0.02 ms | 1 | 132 / 173 ms | +639 MB |
| (first result) Color change + rebuild (Pal / Step1) | 67–69 ms | 80,000 | – | +629 / +636 MB |
| 3a Reactive, one closure per element (70,000) | 47.9 / 50.7 ms | 70,001 | 200 / 242 ms | +724 MB |
| 3b Reactive, shared `Memo<AdaptiveColor>` per token | 95.2 / 100.0 ms | 70,001 | 268 / 304 ms | +553 MB (+708 in an earlier run) |
| 5a `set_tokens` unchanged (Step1) | 0.00 / 0.00 ms | 0 | – | – |
| 5b `set_tokens` unchanged (Step2 bound) | 0.00 / 0.00 ms | 0 | – | – |
| 5c ONE token differs, reactive closures | 6.2 / 7.0 ms | 105 | – | – |
| 5d ONE token differs, shared Memo | 0.14 / 0.16 ms | 105 | – | – |
| 5e ONE token differs, Step1 rebuild | 19.3 / 20.0 ms | 105 | 171 / 213 ms | +636 MB |

Case 4: ground bound on N rows, rest static, no rebuild (commit; the RSS of the later rows is not valid, same process):

| bound N | 1 | 10 | 100 | 1,000 | 10,000 |
|---|---|---|---|---|---|
| commit median | 0.04 ms | 0.04 | 0.08 | 0.52 | 5.9 |
| items | 2 | 11 | 101 | 1,001 | 10,001 |

Linear: one patch per bound element whose color changed, ≈ 0.55 µs and 1 item each (1,000 bound elements = 0.5 ms; the ~45 rows on screen are below 0.1 ms).

### Real app (10,000-line file, theme list previewed over the Main View, 12 steps; commit per step)

| Arrangement | ms per step | items per step |
|---|---|---|
| Pal, colors change (before) | 18.3–19.3 | 9,038 |
| Pal, **identical colors** (rebuild only) | 17.1 | 8,985 |
| Step1, colors change | 17.6–18.3 | 9,009–9,090 |
| Step1, **identical colors** (`set_tokens` unchanged) | 0.17 | 2 |
| Pal, 1-line file (chrome rebuild only) | 2.6 | 1,375 |
| Step1, 1-line file (chrome rebuild only) | 5.8 | 1,346 |
| Step2 (row ground reactive, no rebuild; the rest stale) | 0.62 | 128 |

### What the 68 ms is

- **In the real app it is the rebuild.** A rebuild with identical colors costs 17.1 ms / 8,985 items against 18.3 ms / 9,038 with a color change: ≈ 94%. The new tree's items are emitted even when the color is the same. Of that, the chrome (docks, tab bar, bars; 1-line file) is 2.6–5.8 ms (Step1's 5.8 vs Pal's 2.6 is unexplained, 12 steps, not repeated) and the ~45 rows and what hangs on them are the rest (~12–15 ms).
- **In the synthetic view it is the color change, in patches.** The rebuild with identical colors yields 0 patches (the new tree equals the old one, so nothing is mounted; the closure time itself is not in the commit and shows only as the ~+25 ms of press wall, 157 vs 132 min, noisy). Recoloring every element is 80,000 patches / 68 ms, and reactive recoloring 70,000 patches / 48–51 ms: the cost follows the number of patches (≈ 0.7–0.85 µs each), not the way the change arrives. With ONE token changed (105 patches) a reactive switch is 7 ms and a rebuild 20 ms: so the rebuild + diff of 10,000 rows adds ≈ 13 ms over the same patches; the rest of the 68 ms is patches.
- **`set_tokens` with equal tokens sends nothing** (0 commits, 0 items; real app 0.17 ms). With one token different only the elements whose resolved style changed get a patch (the core diffs per element: 105 items, not 70,000), although every bound closure re-runs.
- **Shared `Memo` does not help the switch**: 100 ms vs 51 ms for per-element closures (two hops per element), memory 553–708 MB vs 724 MB (noisy; one process each). One-token case is fastest with Memo (0.15 ms: the memos for other tokens do not change, so their readers do not re-run) against 7 ms for per-element closures (every closure re-runs, finds the same color). So: Memo wins when few tokens differ, closures win when many do.

### Recommendation

**Step 1 + a few reactive surfaces**, with the nsh token system as the store regardless.

1. Step 1 (root rebuild on `tokens()`) is correct and equal to today's cost; keep it as the repaint for everything static. A Theme switch is mostly a different color on every element, so the patches are unavoidable in any form (48 ms reactive vs 68 ms rebuild on a 10,000-row tree, nothing like 0).
2. Reactive closures only where a rebuild loses state or is slow to preview: bound surfaces of the order of 100–1,000 elements cost < 1 ms. The built rows (~45) can be reactive for ≈ 0.03 ms. All-reactive is not recommended: +95 MB per 70,000 bindings, 50–100 ms for a full recolor, and every closure re-runs on any token change (use a shared `Memo` per token only for surfaces where one token changes at a time).
3. The hybrid the owner asked about (rebuild only the chrome, rows reactive) is a **composition, not measured as one arrangement**: the row list sits inside `main`'s `dynamic`, so a real chrome-only rebuild needs it moved out, and the rows' cell colors (`painted_marked` spans, `Paints`, `level_color`) bound too. By parts: chrome rebuild 2.6–5.8 ms + rows reactive ≪ 1 ms ≈ 3–7 ms per preview step against 17–18 ms today. That would be the best form if the preview needs it; not yet shown needed (17 ms engine time per step).
4. Do not expect a gain from sharing `Memo`s on the whole; do not bind per element where a rebuild is cheap.

### Readers still on `generation` that must move to `tokens()` (Step 1; found by grep, none re-pointed in the prototype)

- `lib.rs` 390 root text color closure and 394 `main`'s `dynamic` (the prototype adds `tokens()` there).
- `filter_hl.rs` 363 (`theme_gen` of its effects) and 381.
- `agent_group.rs` 451 (`templates` + `generation` memo).
- `bottom/view.rs` 774.
- `theme_ui.rs` 230 and 253 (the list's own colors, `live()`) and 346 (the backdrop closure `rgba(pal::BACKDROP)`).
- `settings.rs` 145: **the data font, not a color**: keep a rebuild signal of its own (`generation` stays, renamed, for fonts).
- `theme_ui.rs` 88/94 (`show` itself: the same-theme guard reads `generation > 0`; it becomes a `shown` check).

### Could not measure

GPU / WARP and the main thread applying and drawing the batch (mount items per switch are the proxy: 9,000 real, 80,000 synthetic, equal in Pal and Step 1); on-screen smoothness of the preview; the real arrangement of "rebuild chrome only, rows reactive" (composed from parts above); the closure time of a rebuild with identical output (hidden from the commit log; only wall time, noisy); the unexplained 5.8 vs 2.6 ms on the 1-line file; reliable RSS across the case-4 sizes (one process) and for the real app.
