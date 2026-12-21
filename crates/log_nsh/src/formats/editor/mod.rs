//! The Log Format editor tab: the format's name, the file names it applies
//! to on its own, which open Log Spaces use it; its template, compiled at
//! every keystroke (`log_core::log_format::compile_template`) with each field
//! in its color, or red with the reason when it cannot be read; the fields
//! and the column each fills; a preview over the first 20 lines of an open
//! file that uses it (else sample lines), each field in its color; between
//! them the Telemetry section (what reads the format's lines as telemetry:
//! None, OTLP or an installed Reader Plugin, with the plugin's settings), and
//! the Preview counts the records that reader makes of its lines. Save
//! keeps it (`formats`) and opens again the Log Spaces whose files use it,
//! so they are read with it. Closing the tab with changes not saved asks
//! Save / Discard / Cancel in a bar over the editor. On the right: templates
//! to start from and the Format Tokens.

mod page;
mod telemetry;
mod form;

pub use page::*;
pub use telemetry::*;

use nsh_icon_lucide::Lucide;
use crate::formats;
use crate::kit::*;
use crate::kit::tokens;
use nsh_base::{collapsible, theme};
use log_core::prefs::SetPage;
use crate::ws::*;
use log_core::log_format::{CompiledFormat, FIXED_FIELDS, FormatChoice, LogFormat, TOKENS, alone_format, compile_template, glob_matches, preview_format};
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::io::BufRead;
use serde_json::{Value, json};
use std::path::Path;
use log_core::telemetry::{PluginRef, ReaderRef};

pub use form::{Draft, FormatState, Origin, open, new_format, ask_before_close, users, Apply, save};
pub(crate) use form::{is_merged, space_name, file_name, open_from};
use form::*;
