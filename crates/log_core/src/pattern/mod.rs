//! Line Patterns (change `line-patterns`, ADR-0042): the messages of a log
//! grouped into templates, so "this message, 3 214 times, first at 10:02:11"
//! is one row.
//!
//! - [`mask`]: values that are values whatever the log become `∅`
//!   (Compare's normalizer plus `name=` values and URLs/paths).
//! - [`drain`]: the masked message goes down a Drain tree into a [`Template`].
//! - [`template`]: the tokens of a pattern and how a line *meets* one, which
//!   is what Hide and Focus on store (a condition matches lines, not a
//!   cluster, so it never changes meaning when Drain's templates grow).
//! - [`table`]: the patterns of a Log Space and the pattern of each file line.
//! - [`counts`], [`recount`]: counts, sparklines and stepping over the
//!   Scope's, the Filter's or the Search's rows, reading no text.
//! - [`list`]: the rows of the list, their order and what narrows them.
//! - [`values`]: the values behind a wildcard.
//! - [`slots`]: the name, kind and group order of each wildcard.
//! - [`of_space`]: what mining needs of a Log Space.
//! - [`scan`]: the background Scan that feeds the table, and Live batches.
//!
//! Compare (`compare::normalize`) is called, not changed.

pub mod counts;
pub mod drain;
pub mod list;
pub mod mask;
pub mod of_space;
pub mod recount;
pub mod scan;
pub mod slots;
pub mod table;
pub mod template;
pub mod values;

/// The lock a table is shared under with its Scan (so the UI crate needs no `parking_lot` of its own).
pub use parking_lot::RwLock;
pub use counts::{Counted, Step, Walk};
pub use drain::{Drain, MAX_PATTERNS, PatternId};
pub use mask::{Analyzed, Masked, WILD, mask};
pub use table::{ClusterStats, LineInfo, PatternRows, PatternTable};
pub use template::{Relation, Template, Token};
