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

mod agent;
mod page;
mod telemetry;
mod form;

pub(crate) use page::format_page;
pub(crate) use telemetry::{LineKind, TelPreview, TelState, plugin_lines, preview_otlp, setting_value, telemetry_title, typed_value};
use telemetry::{preview_tel, tel_label, telemetry_section};


pub use form::{FormatState, Origin, open, new_format, ask_before_close, users, Apply};
pub(crate) use form::open_from;
use form::{ASIDE_W, BLOCK_GAP, CTRL_H, FIELD_COL_W, LINE_NO_W, MAIN_MAX_W, MAIN_PB, MAIN_PX, NAME_W, READ_ON_W, SAVE_MIN_W, STATE_W, SWATCH, TOP_H, close_now, count_files, draft, edit, file_uses, origin_of, revert};
pub(crate) use agent::{EDIT_FORMAT_ARGS, NEW_ARGS, PREVIEW_ARGS, SET_READER_ARGS, edit_format, file_formats_json, format_facts, new_format_cmd, plugins_json, preview_cmd, set_reader_cmd};
