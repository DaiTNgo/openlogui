//! The Traces tab of the Bottom View's OpenTelemetry group: what it shows,
//! worked out from the Log Space's Telemetry Model (`otel::Model`) apart from
//! how it is drawn. The trace list (filter, sort), the waterfall of the
//! chosen trace (which rows are in sight as rows fold, where each bar and
//! log dot sits on the trace's time axis, the color of a service), and the
//! guard that keeps the tab and the Main View from following each other in
//! a loop (design decision 8). Then [`body`], the tab as drawn: a head
//! with the filter, the trace count, the diagnostics and how far the model
//! is; under it the trace list, the waterfall of the chosen trace, and the
//! chosen span's details.
//!
//! The tab reads only the model's published snapshot (`otel::Snapshot`): the
//! list comes sorted and filtered, the chosen trace's tree comes made, by the
//! model's Assembler thread. Sort, filter and the chosen trace are asks to
//! that thread (`Model::set_view`, `Model::choose`); nothing here locks the
//! model or walks its spans (change `reader-plugins`, task 6.4).

mod layout;
mod state;
mod body;
mod widths;
mod link;
mod list;
mod waterfall;
mod detail;
mod keys;

pub(crate) use layout::{CHOOSE_READER, FOLD_DEPTH, Fitted, FoldKey, Folds, LIST_FULL, LabelSide, LinkGuard, NO_TELEMETRY, Split, TELEMETRY_READER, Widths, bar, bar_label, day_time_text, diag_text, drag_range, dragged, duration_text, empty_text, fit, fold_key, lane_width, log_dots, no_telemetry_text, node_hint, of_many_days, parent_row, root_label, row_says, rows_in_sight, scale_steps, service_color, share_of_trace, shows_service, time_text};
#[allow(unused_imports)] // for the span details (ticket 08, second wave)
pub(crate) use layout::date_time_text;
#[cfg(test)]
pub(crate) use layout::{Bar, FOLD_ABOVE, LANE_MIN, LabelAt, LIST_MIN, MIN_BAR, NAME_MIN, SERVICE_COLORS, WATERFALL_MIN, label_at, visible_traces};


pub use body::body;
pub use widths::load_widths;
pub use detail::say_no_telemetry;
use state::{ByPtr, INDENT, POLL, Pane, Tab, Visible, progress_none};
use widths::{Held, guide, splitter};
use link::{go_to_line, link_from_main_view, nudge, poll, unfold_to};
pub(crate) use link::jump_to;
use list::{head, trace_list};
use waterfall::waterfall;
use detail::{detail, diagnostics_list, empty_view};
use keys::keys;
