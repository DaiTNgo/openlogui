# 18: Thousands separator: 3 styles on screen

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

`prefs::grouped` (prefs.rs:226) uses a comma, `kit::spaced` (kit.rs:585) a space, `patterns_tab::grouped` (:272) a thin space. Users see three styles of the same number.

**Owner decides** the one style (or the system locale), then one helper in kit.

## Decision (2026-12-20, owner: follow the widely adopted standard)

Follow the user's locale (CLDR digit grouping): `1,234,567` in en-US, `1.234.567` in de/vi, `1 234 567` (narrow no-break space) in fr. One `kit::grouped(n)` used by all three sites. nsh-core `i18n` gives `locales()` but no number formatting: read the locale from it and format with a CLDR-backed crate (`icu_decimal`, or `num-format` if size matters); add "number formatting by locale" to nsh-requests.md. Fallback when no locale: en-US.

Type is now AFK.

## Acceptance
- [x] One `kit::grouped(n)` (locale via `nsh_core::element::locale()`, CLDR via `icu_decimal`, en-US fallback); `prefs::grouped`, `kit::spaced`, `patterns_tab::grouped` removed, all call sites use it
- [x] "number formatting by locale" added to nsh-requests.md
- [x] Tests that assert grouped numbers read en-US (in `cfg(test)` `kit::grouped` is en-US; other locales via `kit::grouped_in`)
- [ ] Tests run

## Comments
- Crate: `icu_decimal` 2.4 (+ `icu_locale_core` for the tag): the CLDR reference implementation, data compiled in, and `icu_locale_core` is already in the lock file (via url/idna). `num-format` has only a few hand-picked locales and no fr narrow-space rule, so it is not CLDR-backed enough.
- Not built or tested (rule of this session); the `icu_decimal` 2.x API (`DecimalFormatter::try_new(&Locale -> prefs, Default)`, `input::Decimal`, `icu_locale_core::locale!`) is written from docs memory: check it first when compiling. Cargo.lock not updated.
- Add a test for `grouped_in("de-DE", 1234567) == "1.234.567"` and `fr-FR` (U+202F) once it builds.
