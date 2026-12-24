//! Otel — the OpenTelemetry viewer (traces, spans).
//! Belongs here: reading OTel data into a model and the traces tab.
//! Not here: Reader Plugins → `formats/`; the Main View's rows → `view/`.
//!
//! The Telemetry Model of a Log Space (change `otel-viewer-tab`, group 5):
//! its lines read as OpenTelemetry spans and log records, for the
//! OpenTelemetry group of the Bottom View. No nsh in here: the tab (task 7)
//! reads a [`Model`] and redraws when its [`Model::version`] moves.
//!
//! - [`has_telemetry`] says, cheaply, whether the group is there at all.
//! - [`Model::start`] builds the model the first time it is asked for, on a
//!   thread of its own: each Source File is read through its Line Index a
//!   batch at a time, with no Row Cache, by the Reader Plugin its Log Format
//!   names or the OTLP reader; each batch's light records (a `ReadOut`) go over a
//!   channel to the model's Assembler thread (change `reader-plugins`, group
//!   6). The Main View is never waited on.
//! - The Assembler thread pushes the batches into one `Assembler` per Log
//!   Space, makes again only the summaries of the traces a batch changed,
//!   and publishes a [`Snapshot`] (the trace list sorted and filtered as the
//!   tab asks, the chosen trace's tree, the diagnostics, the lines of the
//!   records) through an `ArcSwap`, at most every [`PUBLISH_EVERY`] and only
//!   when something changed. The tab reads [`Model::snapshot`]: no lock, no
//!   walk over the spans, no sort on the UI thread. Sort, filter and the
//!   chosen trace are requests to that thread ([`Model::set_view`],
//!   [`Model::choose`]).
//! - [`Model::follow`] takes a later build of the same Live Log Space: only
//!   the lines it gained are read, through the same path.
//! - [`Model::full_span`] reads a chosen span whole (attributes, events,
//!   links) from its lines again, and keeps what it read for the spans of
//!   that trace.
//!
//! Which reader a file goes through (change `reader-plugins`, design
//! decision 4): the one its Log Format names (OTLP or a Reader Plugin); a
//! Log Format that names none lets an OTLP first line choose the OTLP
//! reader; else none. The Log Format is the one the file reads with alone
//! (its Source File's), else the Log Space's.

pub(crate) mod traces;
pub(crate) mod cmds;
mod reader;
mod model;
mod snapshot;
mod assembler;

pub use reader::has_telemetry;
pub(crate) use reader::{file_plugin, mapping_format, note_read};
use reader::{Way, read_line, run, src};
pub use model::Model;
pub use model::Phase;
pub(crate) use model::Progress;
use model::{FileRead, Shared};
pub use snapshot::ListFilter;
pub use snapshot::ListView;
pub use snapshot::Snapshot;
pub use snapshot::SortBy;
#[cfg(test)]
pub(crate) use snapshot::trace_cmp;
use snapshot::trace_order;
use assembler::{QUEUE, ToAsm, assemble};

use crate::spaces::timeline::Space;
use log_core::telemetry::Src;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// The line of the Main View (its row) a record was read from.
pub fn row_of(space: &Space, at: Src) -> Option<usize> {
    space.row_of(at.file as usize, at.line as usize)
}

/// Where Main View row `row` was read from, for [`Model::lookup`].
pub fn src_of(space: &Space, row: usize) -> Option<Src> {
    space.place(row).map(|(f, l)| src(f, l))
}

thread_local! {
    /// The model of each Log Space asked for, by its lineage (UI thread).
    static MODELS: RefCell<HashMap<u64, Arc<Model>>> = RefCell::new(HashMap::new());
}

/// The model of `space`, started the first time it is asked for (the tab
/// opened, task 5.2) and given each later build of a Live Log Space (5.3).
/// A Log Space read again from scratch (another lineage) gets a new model;
/// the old one stays until [`forget`].
pub fn model_for(space: &Arc<Space>, live: bool) -> Arc<Model> {
    MODELS.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(model) = m.get(&space.lineage()) {
            model.follow(space.clone());
            return model.clone();
        }
        let model = Model::start(space.clone(), live);
        m.insert(space.lineage(), model.clone());
        model
    })
}

thread_local! {
    /// The `tick` of Settings › Plugins the models were last made under.
    static PLUGINS_TICK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Settings › Plugins installed, reloaded or removed a plugin (its `tick`
/// moved on): the models are let go, so a Log Space reading with it is read
/// again by the next [`model_for`]. Called by the Traces tab with the tick it sees.
pub fn plugins_changed(tick: u64) {
    if PLUGINS_TICK.with(|t| t.replace(tick)) != tick {
        MODELS.with(|m| m.borrow_mut().clear());
    }
}

/// Lets the model of a Log Space's build go (the Log Space closed or read
/// again): its thread stops once nothing else holds it.
pub fn forget(lineage: u64) {
    MODELS.with(|m| {
        m.borrow_mut().remove(&lineage);
    });
}

pub use assembler::PUBLISH_EVERY;
