//! The width tiers of a status bar and of the view bar (ADR-0050): a bar's items give way by the bar's own width.
//! The thresholds are here and nowhere else.

use nsh_core::prelude::*;

/// The least width, in points, of each tier above [`BarTier::Tight`].
const FULL_MIN_W: f32 = 900.0; // token-ok: a tier threshold
const MEDIUM_MIN_W: f32 = 720.0; // token-ok: a tier threshold
const NARROW_MIN_W: f32 = 560.0; // token-ok: a tier threshold

/// The toolbar of a Device's Files sits in the right dock, far below [`BarTier::Tight`], so it has widths of its own:
/// the least at which Upload and Download have room for their word beside every other button.
pub(crate) const FILES_WORDS_MIN_W: f32 = 370.0; // token-ok: a tier threshold
/// The same with Switch to Wi-Fi, a third word.
pub(crate) const FILES_WORDS_WITH_WIFI_MIN_W: f32 = 500.0; // token-ok: a tier threshold

/// How much room a bar has, narrowest first, so that `tier < BarTier::Full` reads "narrower than Full".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BarTier {
    Tight,
    Narrow,
    Medium,
    Full,
}

impl BarTier {
    pub(crate) fn of(width: f32) -> Self {
        match width {
            w if w >= FULL_MIN_W => Self::Full,
            w if w >= MEDIUM_MIN_W => Self::Medium,
            w if w >= NARROW_MIN_W => Self::Narrow,
            _ => Self::Tight,
        }
    }
}

/// One bar's measured width and the tier it gives. The caller makes one per bar, reads it in the items of
/// `left` and `right`, and hands it to `status_frame`, which writes the width.
#[derive(Clone, Copy)]
pub(crate) struct BarWidth {
    width: Signal<f32>,
    tier: Memo<BarTier>,
    noted: Memo<bool>,
}

impl BarWidth {
    /// Full until the bar is first laid out. `noted`: whether the bar's note has a button (Undo, an action).
    pub(crate) fn new(noted: Memo<bool>) -> Self {
        let width = signal(f32::INFINITY);
        let tier = computed(move || BarTier::of(width.get()));
        Self { width, tier, noted }
    }

    /// The bar's own width, from its `on_layout`.
    pub(crate) fn measured(self, width: f32) {
        self.width.set(width);
    }

    /// The tier now; a computation that reads it runs again when the tier changes, not on every width.
    pub(crate) fn tier(self) -> BarTier {
        self.tier.get()
    }

    /// Whether the bar is narrower than `tier`, as a memo of its own: the `dynamic` of an item that reads it
    /// is made again only when this item's form changes.
    pub(crate) fn below(self, tier: BarTier) -> Memo<bool> {
        computed(move || self.tier() < tier)
    }

    /// Whether the note has a button: then the state gives way at every tier, so that the
    /// button is never cut.
    pub(crate) fn noted(self) -> Memo<bool> {
        self.noted
    }

    /// [`BarWidth::below`] for the items a note with a button outranks (the state).
    pub(crate) fn yields(self, tier: BarTier) -> Memo<bool> {
        computed(move || self.noted.get() || self.tier() < tier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_at_a_threshold_is_in_the_wider_tier() {
        for (width, tier) in [(f32::INFINITY, BarTier::Full), (900.0, BarTier::Full), (899.0, BarTier::Medium), (720.0, BarTier::Medium), (719.0, BarTier::Narrow), (560.0, BarTier::Narrow), (559.0, BarTier::Tight), (0.0, BarTier::Tight)] {
            assert_eq!(BarTier::of(width), tier, "{width}");
        }
    }
}
