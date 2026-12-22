//! A Focus Tab's own data: kept with a Log Space's view for the session.

/// A Focus Tab: its number and its Find (Search is the Log Space's,
/// `Ws::query`). The open tab's Find is the signals of `Fp`; what is kept
/// here is written when another tab opens.
#[derive(Clone, PartialEq, Debug)]
pub struct FTab {
    pub number: u32,
    pub find: String,
    pub find_regex: bool,
    pub find_filter: bool,
}

impl FTab {
    pub fn new(number: u32) -> Self {
        FTab { number, find: String::new(), find_regex: false, find_filter: false }
    }

    /// The tab's Find Filter narrows it: on, with something to find. Its
    /// name then has a funnel.
    pub fn narrows(&self) -> bool {
        self.find_filter && !self.find.trim().is_empty()
    }
}
