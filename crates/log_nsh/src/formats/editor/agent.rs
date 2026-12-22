//! What an agent does with Log Formats over MCP, as the Log Format editor does (ADR-0025): make one,
//! change its name, file names or template, pick what reads it as telemetry, preview it on a file.
//! Each call checks as Save does and saves at once, so an agent never leaves a half-edited format.
//! Also what `get_state` gives of them: each format's fields and reader, which files read with which
//! format, and the installed Reader Plugins. Install, Attach, Reload and Remove of a plugin are the
//! user's (`mcp::gate::user_only_command`).

use super::form::{Draft, draft_of, finish_write, retab, write};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::formats;
use crate::spaces::SharedSpace;
use crate::ws::*;
use log_core::log_format::{LogFormat, compile_template};
use log_core::telemetry::ReaderRef;
use serde_json::{Value, json};
use crate::formats::plugins_page;
use log_core::plugin::SettingKind;

/// A format named as a user types it: its name or its id.
fn find(typed: &str) -> Result<LogFormat, String> {
    let typed = typed.trim();
    let lib = formats::library();
    lib.iter().find(|f| f.name == typed || f.id == typed).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(typed))).cloned().ok_or_else(|| format!("there is no Log Format \"{typed}\" (get_state with include log_formats lists them)"))
}

/// The tabs of the editor that show the format `id` with nothing unsaved show what was saved.
fn sync_tabs(w: Ws, id: &str) {
    let Some(f) = formats::library().into_iter().find(|f| f.id == id) else { return };
    let open: Vec<String> = w.fmt.drafts.with_untracked(|v| v.iter().filter(|d| d.id == id && !d.dirty()).map(|d| d.page.clone()).collect());
    for page in open {
        retab(w, &page, draft_of(&f));
    }
}

/// The draft of `f` with what the call changes, saved as Save does; the result says what was kept.
fn save_changed(w: Ws, mut d: Draft, reread: fn(Ws, u64)) -> Result<Value, String> {
    d.good = d.template.clone();
    let done = write(w, &d).map_err(|e| e.why().to_string())?;
    sync_tabs(w, &done.id);
    finish_write(w, &done, reread);
    let f = find(&done.id)?;
    Ok(json!({ "id": f.id, "name": f.name, "globs": f.globs, "template": f.template, "fields": fields_of(&f.template), "reader": reader_json(f.reader.as_ref()) }))
}

fn fields_of(template: &str) -> Vec<String> {
    compile_template(template).map(|c| c.fields).unwrap_or_default()
}

pub(crate) const NEW_ARGS: &[Arg] = &[
    Arg::required("name", ArgKind::Text, "The new Log Format's name (not one another Log Format has)."),
    Arg::required("template", ArgKind::Text, "Its template, as the editor takes it: %{TIMESTAMP:timestamp} %{LEVEL:level} %{GREEDY:message}. get_state with include log_formats shows the templates of the others."),
    Arg::optional("globs", ArgKind::Text, "File names it applies to on its own, separated by commas: access*.log, *.jsonl."),
];

/// Log Format: New (`+ New Log Format` then Save): saved at once.
pub(crate) fn new_format_cmd(cx: &Ctx, reread: fn(Ws, u64)) -> Result<Value, String> {
    let name = cx.text("name").map(str::trim).ok_or("missing `name`")?.to_string();
    let template = cx.text("template").ok_or("missing `template`")?.to_string();
    let globs = cx.text("globs").unwrap_or_default().to_string();
    let d = Draft { page: name.clone(), id: String::new(), name, globs, template: template.clone(), good: template, saved: Default::default(), reader: None, saved_reader: None, mapping_gone: false };
    save_changed(cx.w, d, reread)
}

pub(crate) const EDIT_FORMAT_ARGS: &[Arg] = &[
    Arg::required("format", ArgKind::Text, "The Log Format to change, by name or id (get_state with include log_formats lists them)."),
    Arg::optional("name", ArgKind::Text, "Its new name."),
    Arg::optional("globs", ArgKind::Text, "Its file names, separated by commas (an empty text: none)."),
    Arg::optional("template", ArgKind::Text, "Its new template."),
];

/// Log Format: Edit (change the fields of the editor, then Save): the Log Spaces that use it are read again.
pub(crate) fn edit_format(cx: &Ctx, reread: fn(Ws, u64)) -> Result<Value, String> {
    let f = find(cx.text("format").ok_or("missing `format`")?)?;
    let (name, globs, template) = (cx.text("name"), cx.text("globs"), cx.text("template"));
    if name.is_none() && globs.is_none() && template.is_none() {
        return Err("nothing to change: give `name`, `globs` or `template`".into());
    }
    let mut d = draft_of(&f);
    if let Some(n) = name {
        d.name = n.trim().to_string();
    }
    if let Some(g) = globs {
        d.globs = formats::globs_of(g).join(", ");
    }
    if let Some(t) = template {
        d.template = t.to_string();
    }
    save_changed(cx.w, d, reread)
}

pub(crate) const PREVIEW_ARGS: &[Arg] = &[
    Arg::required("file", ArgKind::Path, "A file on this computer: its first 20 lines are read."),
    Arg::optional("format", ArgKind::Text, "The Log Format to read them with, by name or id."),
    Arg::optional("template", ArgKind::Text, "A template to try instead (not saved); with `format`, this one is used."),
];

/// The editor's Preview: what a template reads of the first lines of a file. Changes nothing.
pub(crate) fn preview_cmd(cx: &Ctx) -> Result<Value, String> {
    let template = match (cx.text("template"), cx.text("format")) {
        (Some(t), _) => t.to_string(),
        (None, Some(f)) => find(f)?.template,
        (None, None) => return Err("give `format` or `template`".into()),
    };
    let typed = cx.text("file").map(str::trim).ok_or("missing `file`")?;
    let path = crate::files::paths::expand(typed);
    if !path.is_file() {
        return Err(format!("no file at {typed}"));
    }
    let compiled = compile_template(&template).map_err(|e| format!("the template does not compile: {}", e.message))?;
    let lines = super::page::head_lines(&path).ok_or_else(|| format!("could not read {typed}"))?;
    let mut matched = 0;
    let rows: Vec<Value> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let read = compiled.read(line);
            matched += usize::from(read.is_some());
            let fields = read.map(|spans| {
                let mut o = serde_json::Map::new();
                for f in &compiled.fields {
                    if let Some(text) = spans.get(f).and_then(|r| line.get(r.clone())) {
                        o.insert(f.clone(), json!(text));
                    }
                }
                Value::Object(o)
            });
            json!({ "line": i + 1, "text": line, "fields": fields })
        })
        .collect();
    Ok(json!({ "template": template, "fields": compiled.fields, "matched": matched, "total": rows.len(), "lines": rows }))
}

pub(crate) const SET_READER_ARGS: &[Arg] = &[
    Arg::required("format", ArgKind::Text, "The Log Format, by name or id."),
    Arg::required("reader", ArgKind::OneOf(&["none", "otlp", "plugin"]), "What reads its lines as telemetry: none, the built-in OTLP JSON Lines reader, or an installed Reader Plugin (`plugin`; get_state with include plugins lists them)."),
    Arg::optional("plugin", ArgKind::Text, "The plugin's name, with reader plugin."),
    Arg::optional("settings", ArgKind::Text, "The plugin's settings as a JSON object text: {\"service\": \"api\", \"limit\": 5}. Keys are the plugin's `settings` in get_state; one left out takes its default. Without it the plugin's settings stay as they are."),
];

/// The Telemetry section's "Read with" and the plugin's settings, then Save.
pub(crate) fn set_reader_cmd(cx: &Ctx, reread: fn(Ws, u64)) -> Result<Value, String> {
    let f = find(cx.text("format").ok_or("missing `format`")?)?;
    if f.id == formats::OTLP_FORMAT_ID {
        return Err("OTLP JSON Lines keeps its built-in reader".into());
    }
    let reader = match cx.text("reader").ok_or("missing `reader`")? {
        "none" => None,
        "otlp" => Some(ReaderRef::Otlp),
        "plugin" => {
            let name = cx.text("plugin").map(str::trim).filter(|n| !n.is_empty()).ok_or("`reader` plugin needs `plugin`")?;
            let listed = formats::plugins::store().list();
            let found = listed.iter().find(|l| l.name == name).ok_or_else(|| {
                let names: Vec<&str> = listed.iter().map(|l| l.name.as_str()).collect();
                format!("the plugin \"{name}\" is not installed (installed: {}); only the user installs one", if names.is_empty() { "none".to_string() } else { names.join(", ") })
            })?;
            let manifest = found.manifest.as_ref().map_err(|e| format!("the plugin \"{name}\" cannot be used: {e}"))?;
            let settings = match cx.text("settings") {
                Some(text) => settings_of(manifest, text)?,
                // The plugin already picked keeps its settings.
                None => match &f.reader {
                    Some(ReaderRef::Plugin(p)) if p.name == name => p.settings.clone(),
                    _ => Default::default(),
                },
            };
            Some(ReaderRef::Plugin(log_core::log_format::PluginRef { name: name.to_string(), settings }))
        }
        other => return Err(format!("`reader` is none, otlp or plugin, not \"{other}\"")),
    };
    if cx.text("plugin").is_some() && !matches!(reader, Some(ReaderRef::Plugin(_))) {
        return Err("`plugin` goes with reader plugin".into());
    }
    let mut d = draft_of(&f);
    d.reader = reader;
    save_changed(cx.w, d, reread)
}

/// The settings a plugin is given from `text` (a JSON object), checked against its manifest: a
/// key it has, a value of the setting's type; the default is not written, as in the editor.
fn settings_of(m: &log_core::plugin::Manifest, text: &str) -> Result<serde_json::Map<String, Value>, String> {
    let Value::Object(given) = serde_json::from_str::<Value>(text).map_err(|e| format!("`settings` is not JSON: {e}"))? else {
        return Err("`settings` is a JSON object: {\"key\": value}".into());
    };
    let mut out = serde_json::Map::new();
    for (k, v) in given {
        let s = m.config.iter().find(|s| s.key == k).ok_or_else(|| format!("{} has no setting \"{k}\" (it has {})", m.name, m.config.iter().map(|s| s.key.as_str()).collect::<Vec<_>>().join(", ")))?;
        if !super::telemetry::of_kind(s.kind, &v) {
            return Err(format!("setting \"{k}\" of {} is {}", m.name, kind_word(s.kind)));
        }
        if v != s.default {
            out.insert(k, v);
        }
    }
    Ok(out)
}

fn kind_word(k: SettingKind) -> &'static str {
    match k {
        SettingKind::Text => "a text",
        SettingKind::Number => "a number",
        SettingKind::Toggle => "true or false",
    }
}

fn reader_json(r: Option<&ReaderRef>) -> Value {
    match r {
        None => json!({ "kind": "none" }),
        Some(ReaderRef::Otlp) => json!({ "kind": "otlp" }),
        Some(ReaderRef::Plugin(p)) => json!({ "kind": "plugin", "plugin": p.name, "settings": p.settings, "installed": plugins_page::is_installed(&p.name) }),
    }
}

/// What `get_state` adds to a Log Format of `log_formats`: whether it is built in, its fields (or
/// why the template does not compile), what reads it as telemetry, and the open Log Spaces using it.
pub(crate) fn format_facts(f: &LogFormat, users: &[(String, usize)]) -> Value {
    let (fields, error) = match compile_template(&f.template) {
        Ok(c) => (c.fields, Value::Null),
        Err(e) => (Vec::new(), json!(e.message)),
    };
    let used_by: Vec<Value> = users.iter().map(|(space, files)| json!({ "space": space, "files": files })).collect();
    json!({ "builtin": formats::is_built_in(&f.id), "fields": fields, "template_error": error, "reader": reader_json(f.reader.as_ref()), "used_by": used_by })
}

/// `get_state` `include: ["file_formats"]`: for each open Log Space the Log Format it reads with
/// (null: Auto-detect) and, per file, the format it reads with alone and the one its name picks.
pub(crate) fn file_formats_json(w: Ws) -> Value {
    let lib = formats::library();
    let name_of = |f: &LogFormat| json!({ "id": f.id, "name": f.name });
    Value::Array(
        crate::spaces::show::loaded(w)
            .iter()
            .map(|s| {
                let files: Vec<Value> = s
                    .space
                    .files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        json!({
                            "file": i,
                            "name": f.name,
                            "path": f.path.display().to_string(),
                            "reads_alone_with": s.space.alone_reading(i).map(name_of),
                            "by_name": formats::format_for(&lib, &f.path).as_ref().map(name_of),
                        })
                    })
                    .collect();
                json!({ "space": s.id, "name": s.space.name, "several_files": s.space.is_merged(), "reads_with": s.space.reading.format.as_ref().map(name_of), "files": files })
            })
            .collect(),
    )
}

/// `get_state` `include: ["plugins"]`: the installed Reader Plugins, as Settings › Plugins lists
/// them. Read only: installing, reloading or removing one is the user's.
pub(crate) fn plugins_json(w: Ws) -> Value {
    let lib = formats::library();
    let last = w.plugins.last.get_untracked();
    Value::Array(
        formats::plugins::store()
            .list()
            .into_iter()
            .map(|l| {
                let mut o = json!({ "name": l.name, "formats": plugins_page::formats_using(&lib, &l.name) });
                if let Ok(m) = &l.manifest {
                    o["version"] = json!(m.version);
                    o["kind"] = json!(m.kind.as_str());
                    o["settings"] = json!(m.config.iter().map(|s| json!({ "key": s.key, "label": s.label, "type": kind_word(s.kind), "default": s.default })).collect::<Vec<_>>());
                }
                if let Some((_, r)) = last.iter().find(|(n, _)| *n == l.name) {
                    o["last_read"] = json!({ "lines": r.lines, "errors": r.errors });
                }
                if let Some(why) = plugins_page::problem(&l) {
                    o["problem"] = json!(why);
                }
                o
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::plugin::Manifest;

    fn manifest() -> Manifest {
        Manifest::parse("name = \"p\"\nkind = \"reader\"\nversion = \"0.1.0\"\napi = \"logapp:telemetry@0.1.0\"\nwasm = \"p.wasm\"\n[config]\nservice = { type = \"string\", default = \"api\" }\nlimit = { type = \"number\", default = 5 }\n").unwrap()
    }

    #[test]
    fn settings_are_checked_against_the_manifest_and_defaults_are_not_written() {
        let m = manifest();
        let s = settings_of(&m, r#"{"service":"web","limit":5}"#).unwrap();
        assert_eq!(s.get("service"), Some(&json!("web")));
        assert!(s.get("limit").is_none(), "the default is not written");
        assert!(settings_of(&m, r#"{"nope":1}"#).unwrap_err().contains("no setting \"nope\""));
        assert!(settings_of(&m, r#"{"limit":"x"}"#).unwrap_err().contains("a number"));
        assert!(settings_of(&m, "[1]").is_err());
        assert!(settings_of(&m, "not json").is_err());
    }

    #[test]
    fn the_readers_are_told_as_the_editor_names_them() {
        assert_eq!(reader_json(None), json!({ "kind": "none" }));
        assert_eq!(reader_json(Some(&ReaderRef::Otlp)), json!({ "kind": "otlp" }));
    }

    #[test]
    fn a_template_that_does_not_compile_has_no_fields_and_says_why() {
        let f = LogFormat { id: "x".into(), name: "x".into(), template: "%{WORD:a} (?:x".into(), globs: Vec::new(), reader: None, mapping_gone: false };
        let v = format_facts(&f, &[]);
        assert_eq!(v["fields"], json!([]));
        assert!(v["template_error"].is_string());
        let ok = LogFormat { template: "%{GREEDY:message}".into(), ..f };
        let v = format_facts(&ok, &[]);
        assert_eq!(v["fields"], json!(["message"]));
        assert!(v["template_error"].is_null());
        assert_eq!(v["builtin"], json!(false));
    }
}
