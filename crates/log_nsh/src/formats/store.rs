//! The Log Format library and the per-file choices on disk: `log_formats.json` and `log_format_choices.json` under the config folder.

use super::built_ins::{BUILT_IN, OTLP_FORMAT_ID, built_in, built_in_reader, is_built_in};
use log_core::files::picker::config_dir;
use log_core::files::config_file::{self, Cached};
use log_core::log_format::{FormatChoice, FormatChoices, LogFormat, LogFormatStore};
use std::path::{Path, PathBuf};

pub fn store_path() -> PathBuf {
    config_dir().join("log_formats.json")
}

/// The library as last read or saved; read again when the config folder changes.
static LIB: Cached<Vec<LogFormat>> = Cached::new();

/// Every Log Format: the built-ins (as the user edited them), then the user's own.
pub fn library() -> Vec<LogFormat> {
    LIB.with(store_path(), |p| merge(&LogFormatStore::load(p)), |_, v| v.clone())
}

pub(super) fn merge(store: &LogFormatStore) -> Vec<LogFormat> {
    let mut out: Vec<LogFormat> = BUILT_IN
        .iter()
        .map(|b| {
            let mut f = store.get(b.0).cloned().unwrap_or_else(|| built_in(b.0).unwrap());
            // The OTLP reader of OTLP JSON Lines is not the user's to change.
            if b.0 == OTLP_FORMAT_ID {
                f.reader = built_in_reader(b.0);
            }
            f
        })
        .collect();
    out.extend(store.formats.iter().filter(|f| !is_built_in(&f.id)).cloned());
    out
}

/// Saves `f` (a new one when its id is empty); returns its id.
pub fn save(f: LogFormat) -> std::io::Result<String> {
    let path = store_path();
    let mut store = LogFormatStore::load(&path);
    let globs = f.globs.clone();
    let id = if f.id.is_empty() {
        store.add(&f.name, &f.template, globs)
    } else if store.get(&f.id).is_some() {
        store.update(&f.id, &f.name, &f.template, globs);
        f.id.clone()
    } else {
        store.formats.push(LogFormat { name: f.name.trim().to_string(), ..f.clone() });
        f.id.clone()
    };
    // Its reader is kept with it (`add` and `update` leave it out); saved from the
    // editor, it no longer says that its Telemetry Mapping is gone.
    if let Some(kept) = store.formats.iter_mut().find(|x| x.id == id) {
        kept.reader = f.reader.clone();
        kept.mapping_gone = f.mapping_gone;
    }
    store.save_to(&path).inspect_err(|e| {
        log::warn!("save log formats failed: {} ({}): {}", log_core::fail::file_name(&path), path.display(), log_core::fail::describe(e));
    })?;
    LIB.put(path, merge(&store));
    Ok(id)
}

pub fn choices_path() -> PathBuf {
    config_dir().join("log_format_choices.json")
}

/// The Log Formats chosen for files, by path, as last read or saved.
static CHOICES: Cached<FormatChoices> = Cached::new();

pub(super) fn file_choices() -> FormatChoices {
    CHOICES.with(choices_path(), |p| log_core::fail::read_json(p, "log format choices"), |_, v| v.clone())
}

/// What was chosen for the file at `path` (None: nothing, its name decides).
pub fn chosen_for(path: &Path) -> Option<FormatChoice> {
    file_choices().files.get(path.to_string_lossy().as_ref()).cloned()
}

/// The file at `path` reads with `choice` from now on, wherever it is
/// opened on its own (a Log Space of several files reads it with its own).
pub fn choose_for(path: &Path, choice: FormatChoice) -> std::io::Result<()> {
    let at = choices_path();
    let mut v = file_choices();
    v.files.insert(path.to_string_lossy().into_owned(), choice);
    config_file::save_json(&at, &v).inspect_err(|e| {
        log::warn!("save log format choices failed: {} ({}): {}", log_core::fail::file_name(&at), at.display(), log_core::fail::describe(e));
    })?;
    CHOICES.put(at, v);
    Ok(())
}
