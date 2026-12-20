# 18: Thousands separator: 3 styles on screen

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`prefs::grouped` (prefs.rs:226) uses a comma, `kit::spaced` (kit.rs:585) a space, `patterns_tab::grouped` (:272) a thin space. Users see three styles of the same number.

**Owner decides** the one style (or the system locale), then one helper in kit.

## Decision (2026-12-20, owner: follow the widely adopted standard)

Follow the user's locale (CLDR digit grouping): `1,234,567` in en-US, `1.234.567` in de/vi, `1 234 567` (narrow no-break space) in fr. One `kit::grouped(n)` used by all three sites. nsh-core `i18n` gives `locales()` but no number formatting: read the locale from it and format with a CLDR-backed crate (`icu_decimal`, or `num-format` if size matters); add "number formatting by locale" to nsh-requests.md. Fallback when no locale: en-US.

Type is now AFK.
