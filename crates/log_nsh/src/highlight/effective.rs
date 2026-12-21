//! The Highlight Rules in force for the Theme in use: what `log_core`'s `SpaceHighlights::effective`
//! cannot say without a window (the Theme's tone lives in `kit`).

use log_core::hl_rule::Rule;
use log_core::hl_template::SpaceHighlights;
use log_core::hl_template_store::HighlightTemplateStore;

/// [`SpaceHighlights`] for the Theme in use.
pub trait SpaceHighlightsExt {
    /// [`SpaceHighlights::effective`] for the Theme in use.
    fn effective_now(&self, store: &HighlightTemplateStore) -> Vec<Rule>;
}

impl SpaceHighlightsExt for SpaceHighlights {
    fn effective_now(&self, store: &HighlightTemplateStore) -> Vec<Rule> {
        self.effective(store, crate::kit::colors::tone())
    }
}
