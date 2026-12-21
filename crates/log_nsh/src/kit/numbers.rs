//! Numbers and counts as text: grouped digits, counts, plurals, `#rrggbb`.

use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;

/// A color as `#rrggbb` (an `0xRRGGBB` color; any bits above them are dropped).
pub(crate) fn css_hex(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

pub(crate) fn fmt_count(n: usize) -> String {
    if n >= 10_000 {
        format!("{}k", n / 1000)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

/// `1284902` as the user's locale writes it (CLDR digit grouping): `1,284,902`
/// in en-US, `1.284.902` in de/vi, `1 284 902` (narrow no-break space) in fr.
/// The one helper for every count and line number on screen. The locale is the
/// user's (`nsh_core::element::locale()`), en-US where it has no data.
pub(crate) fn grouped(n: impl TryInto<u64>) -> String {
    grouped_in(&current_locale_tag(), n.try_into().unwrap_or(u64::MAX))
}

/// `n` grouped as `tag` (a BCP 47 tag such as `de-DE`) writes it; en-US where
/// `tag` is not a locale. Formatters are kept per tag: building one reads data.
pub(crate) fn grouped_in(tag: &str, n: u64) -> String {
    use icu_decimal::{DecimalFormatter, input::Decimal};
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static FORMATTERS: RefCell<HashMap<String, Rc<DecimalFormatter>>> = RefCell::new(HashMap::new());
    }
    let formatter = FORMATTERS.with(|m| {
        m.borrow_mut()
            .entry(tag.to_string())
            .or_insert_with(|| {
                let locale = tag.parse::<icu_locale_core::Locale>().unwrap_or(icu_locale_core::locale!("en-US"));
                let make = |l: &icu_locale_core::Locale| DecimalFormatter::try_new(l.into(), Default::default());
                Rc::new(make(&locale).or_else(|_| make(&icu_locale_core::locale!("en-US"))).expect("en-US decimal data is compiled in"))
            })
            .clone()
    });
    formatter.format(&Decimal::from(n)).to_string()
}

/// The user's locale tag; tests have no running core, so they read en-US.
fn current_locale_tag() -> String {
    #[cfg(test)]
    {
        "en-US".to_string()
    }
    #[cfg(not(test))]
    {
        nsh_core::element::locale().as_str().to_string()
    }
}

/// `n` and `word`, with an `s` unless `n` is 1: "1 file", "3 files".
pub(crate) fn plural<N: std::fmt::Display + PartialEq + From<u8>>(n: N, word: &str) -> String {
    let s = if n == N::from(1) { "" } else { "s" };
    format!("{n} {word}{s}")
}
