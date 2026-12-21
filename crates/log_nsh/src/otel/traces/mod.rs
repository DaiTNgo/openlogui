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

pub use layout::*;

use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use log_core::telemetry::assemble::{NodeKind, TraceSummary, TraceTree, TreeRow};
use log_core::telemetry::diag::{DiagGroup, Level};
use log_core::telemetry::{AttrValue, Attrs, SpanId, SpanRec, Src, StatusCode, TraceId};
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::keymap::When;
use nsh_core::{TouchEvent, TouchPhase};
use std::cell::RefCell;
use std::sync::Arc;

pub use body::body;
pub use widths::load_widths;
pub use detail::{edit_reader, say_no_telemetry};
use state::*;
use body::*;
use widths::*;
use link::*;
use list::*;
use waterfall::*;
use detail::*;
use keys::*;
