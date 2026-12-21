//! The Telemetry section of the Log Format editor: what reads the format's lines as telemetry, and the Preview counts.

use super::form::open;
use super::page;
use crate::kit::tokens::AppTheme;
use crate::formats::editor::BLOCK_GAP;
use crate::formats::editor::draft;
use crate::formats::editor::edit;
use crate::formats;
use log_core::prefs::SetPage;
use log_core::telemetry::PluginRef;
use log_core::telemetry::ReaderRef;
use nsh_base::collapsible;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_icon_lucide::Lucide;
use serde_json::Value;
use serde_json::json;
use super::form::Draft;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

// ----- Telemetry --------------------------------------------------------------

use log_core::plugin::{Manifest, Setting, SettingKind};
use log_core::telemetry::Record;
use log_core::telemetry::diag::Level;
use log_core::telemetry::{Src, otlp};
use nsh_core::element::desktop::{MenuItem, popup_menu};
use std::cell::RefCell;

/// The Preview's record-kind label slot: "span start · error" fits, and a
/// line with no label keeps the slot so the lines' text lines up.
const TEL_W: f32 = 120.0;
/// A setting's label in the Telemetry section, and its text field.
const TEL_FIELD_W: f32 = 170.0;
const TEL_INPUT_W: f32 = 220.0;
/// Previews read by a Reader Plugin kept, by plugin, settings and lines.
const PREVIEWS_KEPT: usize = 8;

/// What kind of record a line of the Preview is part of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LineKind {
    Span,
    SpanStart,
    SpanEnd,
    Log,
    /// Part of no record.
    Skip,
}

fn kind_label(k: LineKind) -> &'static str {
    match k {
        LineKind::Span => "Span",
        LineKind::SpanStart => "Span start",
        LineKind::SpanEnd => "Span end",
        LineKind::Log => "Log",
        LineKind::Skip => "Skip",
    }
}

/// The manifest of the installed plugin `name`; None when it is not
/// installed or its `plugin.toml` does not read.
fn manifest_of(name: &str) -> Option<Manifest> {
    Manifest::read_dir(&crate::formats::plugins::store().dir(name)).ok()
}

/// Opens Settings › Plugins (Log Formats while the app has no such page).
fn open_plugins_page(w: Ws) {
    let page = SetPage::ALL.into_iter().find(|p| p.id() == "plugins").unwrap_or(SetPage::Formats);
    w.open_settings(page);
}

/// The heading of the Telemetry section: what reads the format's lines.
/// `version`: the installed plugin's (None: it is not installed).
pub(crate) fn telemetry_title(r: Option<&ReaderRef>, version: Option<&str>) -> String {
    match r {
        None => "Telemetry: none".to_string(),
        Some(ReaderRef::Otlp) => "Telemetry: OTLP (built-in)".to_string(),
        Some(ReaderRef::Plugin(p)) => match version {
            Some(v) => format!("Telemetry: {} {v}", p.name),
            None => format!("Telemetry: {} (not installed)", p.name),
        },
    }
}

/// What "Read with" shows for the reader.
fn reader_label(r: Option<&ReaderRef>, version: Option<&str>) -> String {
    match r {
        None => "None".to_string(),
        Some(ReaderRef::Otlp) => "OTLP JSON Lines".to_string(),
        Some(ReaderRef::Plugin(p)) => match version {
            Some(v) => format!("{} {v}", p.name),
            None => format!("{} (not installed)", p.name),
        },
    }
}

/// Whether `v` is a value of a setting of kind `k`.
fn of_kind(k: SettingKind, v: &Value) -> bool {
    match k {
        SettingKind::Text => v.is_string(),
        SettingKind::Number => v.is_number(),
        SettingKind::Toggle => v.is_boolean(),
    }
}

/// The value setting `s` has for the plugin `p` names: the Log Format's when
/// it is of the setting's type, else the manifest's default (as the plugin
/// is given it, `Manifest::settings_json`).
pub(crate) fn setting_value(p: &PluginRef, s: &Setting) -> Value {
    p.settings.get(&s.key).filter(|v| of_kind(s.kind, v)).cloned().unwrap_or_else(|| s.default.clone())
}

/// The text a setting's field shows: the value typed (a number not read yet
/// stays as typed), else the default.
fn setting_text(p: &PluginRef, s: &Setting) -> String {
    match p.settings.get(&s.key).cloned().unwrap_or_else(|| s.default.clone()) {
        Value::String(t) => t,
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

/// The value a setting's field gives for `text`: a number field keeps what
/// does not read as a number as text, so the plugin gets the default and the
/// field still shows what was typed.
pub(crate) fn typed_value(kind: SettingKind, text: &str) -> Value {
    match kind {
        SettingKind::Number => {
            let t = text.trim();
            if let Ok(i) = t.parse::<i64>() {
                json!(i)
            } else if let Some(n) = t.parse::<f64>().ok().filter(|f| f.is_finite()).and_then(serde_json::Number::from_f64) {
                Value::Number(n)
            } else {
                Value::String(text.to_string())
            }
        }
        SettingKind::Toggle => Value::Bool(text == "true"),
        SettingKind::Text => Value::String(text.to_string()),
    }
}

/// Sets setting `s` of the draft's Reader Plugin to `v`; the default is not written.
fn set_setting(w: Ws, page: &str, s: &Setting, v: Value) {
    edit(w, page, |d| {
        if let Some(ReaderRef::Plugin(p)) = &mut d.reader {
            if v == s.default {
                p.settings.remove(&s.key);
            } else {
                p.settings.insert(s.key.clone(), v);
            }
        }
    });
}

/// Picks what reads the draft's lines ("Read with"). The plugin already
/// picked keeps its settings. OTLP JSON Lines' stays.
fn set_reader(w: Ws, page: &str, r: Option<ReaderRef>) {
    edit(w, page, |d| {
        if d.id == formats::OTLP_FORMAT_ID {
            return;
        }
        let same = match (&d.reader, &r) {
            (Some(ReaderRef::Plugin(a)), Some(ReaderRef::Plugin(b))) => a.name == b.name,
            (a, b) => a == b,
        };
        if !same {
            d.reader = r;
        }
    });
}

/// What the reader made of one line of the Preview.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineTel {
    pub kind: LineKind,
    pub spans: usize,
    pub logs: usize,
    /// "field: reason" of each error on the line.
    pub errors: Vec<String>,
    /// A line of a record that starts on a line above (a Chunk): it has the
    /// record's label, and is not counted again.
    pub chunk: bool,
}

impl LineTel {
    fn of(kind: LineKind) -> Self {
        LineTel { kind, spans: 0, logs: 0, errors: Vec::new(), chunk: false }
    }
}

/// What the reader made of the Preview's lines, by line (None: a
/// continuation line of an OTLP line, part of the record above).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TelPreview {
    pub lines: Vec<Option<LineTel>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct TelCounts {
    pub spans: usize,
    pub logs: usize,
    pub skipped: usize,
    pub errors: usize,
}

impl TelCounts {
    /// "8 spans · 11 logs · 0 skipped · 1 error".
    pub fn summary(&self) -> String {
        format!("{} · {} · {} skipped · {}", plural(self.spans, "span"), plural(self.logs, "log"), self.skipped, plural(self.errors, "error"))
    }
}

impl TelPreview {
    pub fn counts(&self) -> TelCounts {
        let mut n = TelCounts::default();
        for l in self.lines.iter().flatten() {
            n.spans += l.spans;
            n.logs += l.logs;
            if l.kind == LineKind::Skip && l.errors.is_empty() {
                n.skipped += 1;
            }
            if !l.errors.is_empty() {
                n.errors += 1;
            }
        }
        n
    }

    /// `n` lines the reader could not read: why, on the first.
    fn failed(n: usize, why: String) -> Self {
        let mut lines = vec![None; n];
        if let Some(first) = lines.first_mut() {
            *first = Some(LineTel { errors: vec![format!("plugin: {why}")], ..LineTel::of(LineKind::Skip) });
        }
        TelPreview { lines }
    }
}

/// The Preview's telemetry, as far as it is known.
pub(crate) enum TelState {
    /// The format has no reader.
    None,
    /// The Reader Plugin (its name) is reading the lines in the background.
    Reading(String),
    Done(TelPreview),
}

/// The Preview's lines read by `r` (the draft's reader, with the settings
/// being edited). A Reader Plugin reads them off the UI thread, so a plugin
/// that is slow or stuck never holds the editor: `Reading` until it has,
/// then the Preview is drawn again (`tel_read`).
pub(super) fn preview_tel(w: Ws, r: Option<&ReaderRef>, lines: &[String]) -> TelState {
    match r {
        None => TelState::None,
        Some(ReaderRef::Otlp) => TelState::Done(preview_otlp(lines)),
        Some(ReaderRef::Plugin(p)) => {
            w.fmt.tel_read.get();
            preview_plugin_bg(w, p, lines)
        }
    }
}

/// The OTLP reader over the Preview's lines: each line not a continuation
/// (one that starts with whitespace, after the first) read alone.
pub(crate) fn preview_otlp(lines: &[String]) -> TelPreview {
    let cont = |i: usize, l: &str| i > 0 && l.starts_with(|c: char| c.is_whitespace());
    let mut out = vec![None; lines.len()];
    for (i, l) in lines.iter().enumerate() {
        if cont(i, l) {
            continue;
        }
        let read = otlp::read(l, Src { file: 0, line: i as u64 });
        let kind = match read.records.first() {
            Some(Record::Log(_)) => LineKind::Log,
            Some(_) => LineKind::Span,
            None => LineKind::Skip,
        };
        let spans = read.records.iter().filter(|r| !matches!(r, Record::Log(_))).count();
        let logs = read.records.len() - spans;
        let errors = read.hits.iter().filter(|h| h.level == Level::Error).map(|h| format!("{}: {}", h.field, h.reason)).collect();
        out[i] = Some(LineTel { kind, spans, logs, errors, chunk: false });
    }
    TelPreview { lines: out }
}

type PreviewKey = (PluginRef, Vec<String>);

thread_local! {
    /// Previews read by Reader Plugins (UI thread): None while being read.
    static PLUGIN_PREVIEWS: RefCell<Vec<(PreviewKey, Option<TelPreview>)>> = const { RefCell::new(Vec::new()) };
}

/// [`preview_plugin`] of these lines, read once in the background and kept.
fn preview_plugin_bg(w: Ws, p: &PluginRef, lines: &[String]) -> TelState {
    let key: PreviewKey = (p.clone(), lines.to_vec());
    match PLUGIN_PREVIEWS.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, t)| t.clone())) {
        Some(Some(t)) => return TelState::Done(t),
        Some(None) => return TelState::Reading(p.name.clone()),
        None => {}
    }
    PLUGIN_PREVIEWS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= PREVIEWS_KEPT {
            c.remove(0);
        }
        c.push((key.clone(), None));
    });
    let n = lines.len();
    w.root.run(|| {
        spawn(async move {
            let (p, lines) = key.clone();
            let t = blocking(move || preview_plugin(&p, &lines)).await.unwrap_or_else(|_| TelPreview::failed(n, "the reading stopped".into()));
            PLUGIN_PREVIEWS.with(|c| {
                if let Some(e) = c.borrow_mut().iter_mut().find(|(k, _)| *k == key) {
                    e.1 = Some(t);
                }
            });
            w.fmt.tel_read.update(|n| *n += 1);
        })
    });
    TelState::Reading(p.name.clone())
}

/// The Preview's lines read by the Reader Plugin `p` names, with its
/// settings, in one batch read whole (`reread`). A plugin that cannot be
/// used, or fails or runs out of time (the host stops it), says so on the
/// first line. Blocking: [`preview_plugin_bg`] runs it off the UI thread.
pub(crate) fn preview_plugin(p: &PluginRef, lines: &[String]) -> TelPreview {
    let plugin = match crate::formats::plugins::load(&p.name) {
        Ok(l) => l,
        Err(why) => return TelPreview::failed(lines.len(), why),
    };
    let settings = plugin.manifest.settings_json(Some(&p.settings));
    let mut bytes = Vec::new();
    let mut lens = Vec::new();
    for l in lines {
        bytes.extend_from_slice(l.as_bytes());
        bytes.push(b'\n');
        lens.push(l.len() as u32 + 1);
    }
    let batch = log_core::plugin::Batch { first_line: 0, bytes, lens };
    match log_core::plugin::reread(&plugin, &batch, &settings) {
        Ok(full) => plugin_lines(&full, lines.len()),
        Err(e) => TelPreview::failed(lines.len(), e.0),
    }
}

/// The labels of `n` Preview lines from what a plugin read: every line of a
/// record (the Chunks of a Chunked Record) has the record's label, the record
/// counted at its first line; a record that lacks a required field is an
/// error at its first line, as the model drops it (`ReadOut::check`); a line
/// of no record is skipped.
pub(crate) fn plugin_lines(full: &log_core::plugin::FullOut, n: usize) -> TelPreview {
    use log_core::telemetry::SpanPart;
    let light = log_core::plugin::PluginOut {
        spans: full.spans.iter().map(|s| s.light.clone()).collect(),
        logs: full.logs.iter().map(|l| l.light.clone()).collect(),
        strings: full.strings.clone(),
        diags: full.diags.clone(),
        held_from: None,
        stopped: false,
    };
    let mut out = log_core::plugin::to_model::read_out(light);
    out.check();
    let mut lines: Vec<Option<LineTel>> = vec![None; n];
    let mut mark = |first: u64, count: u32, kind: LineKind, span: bool| {
        for k in 0..count.max(1) as u64 {
            let Some(slot) = lines.get_mut((first + k) as usize) else { break };
            let t = slot.get_or_insert_with(|| LineTel { chunk: k > 0, ..LineTel::of(kind) });
            if k == 0 {
                t.kind = kind;
                t.chunk = false;
                if span {
                    t.spans += 1;
                } else {
                    t.logs += 1;
                }
            }
        }
    };
    for s in &out.spans {
        let kind = match s.part {
            SpanPart::Whole => LineKind::Span,
            SpanPart::Start => LineKind::SpanStart,
            SpanPart::End => LineKind::SpanEnd,
        };
        mark(s.lines.first, s.lines.len(), kind, true);
    }
    for l in &out.logs {
        mark(l.lines.first, l.lines.len(), LineKind::Log, false);
    }
    for d in out.diags.iter().filter(|d| d.level == Level::Error) {
        let Some(slot) = lines.get_mut(d.line as usize) else { continue };
        slot.get_or_insert_with(|| LineTel::of(LineKind::Skip)).errors.push(format!("{}: {}", d.field, d.reason));
    }
    for l in &mut lines {
        l.get_or_insert_with(|| LineTel::of(LineKind::Skip));
    }
    TelPreview { lines }
}

/// The record-kind label at the end of a Preview line (the lines of one
/// record all have it); on a line with an error, red, and its field and
/// reason on hover.
pub(super) fn tel_label(i: usize, t: Option<&LineTel>) -> View {
    let slot = view().w(px(TEL_W)).flex_none().flex_row().justify_end().test_id(&format!("format-tel-line-{}", i + 1));
    let Some(t) = t else { return slot };
    let word = kind_label(t.kind).to_lowercase();
    if t.errors.is_empty() {
        let fg = if t.kind == LineKind::Skip { theme().faint() } else { theme().fg_2() };
        return slot.child(chip(word, fg, theme().muted));
    }
    let why = t.errors.join("; ");
    let said = if t.kind == LineKind::Skip { "error".to_string() } else { format!("{word} · error") };
    slot.child(view().label(why.clone()).tooltip(crate::kit::overlay::tip(why)).test_id(&format!("format-tel-error-{}", i + 1)).child(chip(said, theme().destructive, theme().error_soft())))
}

/// What the Telemetry section draws from: it is built again only when this
/// changes, not at each key typed in a setting (which would lose the focus).
#[derive(Clone, PartialEq)]
struct TelShape {
    open: bool,
    built_in: bool,
    title: String,
    /// What "Read with" shows.
    picked: String,
    /// The plugin picked: its name, and its settings when it is installed.
    plugin: Option<(String, Option<Vec<Setting>>)>,
    otlp: bool,
    mapping_gone: bool,
}

/// The Telemetry section of the editor, between Fields and Preview: folded at
/// first, its heading says what reads the format's lines ("Telemetry: none",
/// "Telemetry: logcat-otel 0.1.0"). Open: "Read with" (None, OTLP JSON
/// Lines, the installed Reader Plugins, Install Plugin…) and the settings of
/// the plugin picked, from its manifest's `[config]`. OTLP JSON Lines' is
/// the built-in reader and cannot be changed here. A format that had a
/// Telemetry Mapping says once that it is gone.
pub(super) fn telemetry_section(w: Ws, page: String, get: impl Fn() -> Draft + Clone + 'static) -> View {
    let p = page.clone();
    let shape = computed(move || {
        let d = get();
        let manifest = match &d.reader {
            Some(ReaderRef::Plugin(pr)) => manifest_of(&pr.name),
            _ => None,
        };
        let version = manifest.as_ref().map(|m| m.version.clone());
        TelShape {
            open: w.fmt.tel_open.with(|v| v.contains(&p)),
            built_in: d.id == formats::OTLP_FORMAT_ID,
            title: telemetry_title(d.reader.as_ref(), version.as_deref()),
            picked: reader_label(d.reader.as_ref(), version.as_deref()),
            plugin: match &d.reader {
                Some(ReaderRef::Plugin(pr)) => Some((pr.name.clone(), manifest.map(|m| m.config))),
                _ => None,
            },
            otlp: d.reader == Some(ReaderRef::Otlp),
            mapping_gone: d.mapping_gone,
        }
    });
    view().mt(px(BLOCK_GAP)).test_id("format-telemetry").child(dynamic(move || tel_body(w, &page, shape.get())))
}

pub(super) fn hint(t: impl Into<String>) -> Text {
    ui(t.into()).whitespace_normal().text_xs().text_color(theme().faint())
}

fn tel_body(w: Ws, page: &str, s: TelShape) -> View {
    let title = ui(s.title.clone()).font_weight(FontWeight::MEDIUM).text_color(theme().fg_2()).test_id("format-telemetry-title");
    if s.built_in {
        return view().child(
            view()
                .flex_row()
                .items_center()
                .gap_2p5()
                .test_id("format-telemetry-head")
                .child(title)
                .child(ui("Read by the built-in OTLP reader; it cannot be changed here.").text_xs().text_color(theme().faint())),
        );
    }
    let p = page.to_string();
    let s_open = s.open;
    let head = disclosure_trigger(row_btn()
        .gap_1p5()
        .py_1()
        .rounded_md()
        .label(if s.open { "Fold Telemetry" } else { "Open Telemetry" })
        .test_id("format-telemetry-head")
        .on_press(move || {
            w.fmt.tel_open.update(|v| {
                if let Some(i) = v.iter().position(|x| *x == p) {
                    v.remove(i);
                } else {
                    v.push(p.clone());
                }
            })
        })
        .child(icon(if s.open { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_SM).text_color(theme().muted_foreground))
        .child(title), move || s_open);
    let mut top = view().child(view().flex_row().child(head));
    // Said once, folded or not: it goes with the next Save.
    if s.mapping_gone {
        top = top.child(
            ui("Telemetry Mapping is gone: this format's mapping was not kept. To read its lines as spans and log records, choose a Reader Plugin in “Read with”.")
                .whitespace_normal()
                .mt_1()
                .text_xs()
                .text_color(theme().warn_text())
                .test_id("format-telemetry-mapping-gone"),
        );
    }
    // The nsh-base `Collapsible` holds the fold: the head and the note are always there, the rest only while open.
    let fold = |rest: View| collapsible().open(s_open).content(rest).child(top);
    if !s.open {
        return view().child(fold(view()));
    }
    let mut out = view();
    let pick = {
        let (p, now, plugin) = (page.to_string(), s.picked.clone(), s.plugin.clone());
        let (none, otlp) = (plugin.is_none() && !s.otlp, s.otlp);
        pick_btn(now, "format-tel-read-with".into(), move || read_with_items(w, &p, none, otlp, plugin.as_ref().map(|x| x.0.as_str())))
    };
    out = out.child(
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .mt_1p5()
            .child(ui("Read with").w(px(TEL_FIELD_W)).text_xs().text_color(theme().hint()))
            .child(pick),
    );
    let rest = match &s.plugin {
        None if s.otlp => out.child(hint("Each line is an OTLP/JSON request (resourceSpans, resourceLogs).").mt_1p5()),
        None => out.child(hint("The lines are not read as spans or log records. Choose OTLP JSON Lines, or a Reader Plugin that reads lines like these.").mt_1p5()),
        Some((name, None)) => out.child(
            view()
                .flex_row()
                .items_center()
                .gap_2p5()
                .mt_1p5()
                .test_id("format-tel-not-installed")
                .child(hint(format!("{name} is not installed: this format's lines are not read as telemetry until it is.")).flex_1())
                .child(text_btn("Open Plugins", "format-tel-open-plugins", move || open_plugins_page(w))),
        ),
        Some((_, Some(config))) if config.is_empty() => out.child(hint("This plugin has no settings.").mt_1p5()),
        Some((_, Some(config))) => {
            out = out.child(cap("Settings").mt_2().mb_1());
            for st in config {
                out = out.child(setting_row(w, page, st));
            }
            out
        }
    };
    view().child(fold(rest))
}

/// The items of "Read with": None, OTLP JSON Lines, every Reader Plugin
/// installed (one that cannot be used says why), Install Plugin….
fn read_with_items(w: Ws, page: &str, none: bool, otlp: bool, plugin: Option<&str>) -> Vec<MenuItem> {
    let pick = |r: Option<ReaderRef>| {
        let p = page.to_string();
        move || set_reader(w, &p, r.clone())
    };
    let mut items = vec![MenuItem::new("None").checked(none).on_select(pick(None)), MenuItem::new("OTLP JSON Lines").checked(otlp).on_select(pick(Some(ReaderRef::Otlp))), MenuItem::separator()];
    let listed = crate::formats::plugins::store().list();
    for l in &listed {
        items.push(match &l.manifest {
            Ok(m) => MenuItem::new(format!("{} {}", m.name, m.version)).checked(plugin == Some(m.name.as_str())).on_select(pick(Some(ReaderRef::Plugin(PluginRef { name: m.name.clone(), settings: Default::default() })))),
            Err(e) => MenuItem::new(format!("{} — {e}", l.name)).disabled(true),
        });
    }
    if let Some(name) = plugin.filter(|n| !listed.iter().any(|l| l.name == *n)) {
        items.push(MenuItem::new(format!("{name} (not installed)")).checked(true).disabled(true));
    }
    if listed.is_empty() && plugin.is_none() {
        items.push(MenuItem::new("No Reader Plugin installed").disabled(true));
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Install Plugin…").on_select(move || open_plugins_page(w)));
    items
}

/// One setting of the plugin picked: its label, and a text field, a number
/// field or a switch with its value (the default until it is changed).
fn setting_row(w: Ws, page: &str, st: &Setting) -> View {
    let id = format!("format-tel-setting-{}", st.key);
    let control = match st.kind {
        SettingKind::Toggle => {
            let (p, st2) = (page.to_string(), st.clone());
            let on = move |p: &str| match draft(w, p).and_then(|d| d.reader) {
                Some(ReaderRef::Plugin(pr)) => setting_value(&pr, &st2) == Value::Bool(true),
                _ => false,
            };
            let (p2, st3) = (p.clone(), st.clone());
            let on2 = on.clone();
            let flip = press_of(move || set_setting(w, &p2, &st3, Value::Bool(!on2(&p2))));
            let label = st.label.clone();
            pressable()
                .flex_none()
                .label(st.label.clone())
                .test_id(&id)
                .on_press(run_of(&flip))
                .child(dynamic(move || switch_in_row(on(&p), label.clone(), &flip)))
        }
        kind => {
            let (pv, pc, sv, sc) = (page.to_string(), page.to_string(), st.clone(), st.clone());
            view().child(
                input()
                    .w(px(TEL_INPUT_W))
                    .h(px(size::BTN))
                    .px_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(theme().border)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(st.label.clone())
                    .placeholder(setting_text(&PluginRef::default(), st))
                    .value(move || match draft(w, &pv).and_then(|d| d.reader) {
                        Some(ReaderRef::Plugin(pr)) => setting_text(&pr, &sv),
                        _ => String::new(),
                    })
                    .on_change(move |t: &str| set_setting(w, &pc, &sc, typed_value(kind, t)))
                    .test_id(&id),
            )
        }
    };
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .py_1()
        .border_b(px(1.0))
        .border_color(theme().line_faint())
        .test_id(&format!("{id}-row"))
        .child(ui(st.label.clone()).w(px(TEL_FIELD_W)).flex_none().text_xs().text_color(theme().fg_2()))
        .child(control)
}

/// Kept: a bordered drop-down (value + ▾), not a flat button; no other builder has this box.
/// A small button that opens a menu, saying what is picked.
fn pick_btn(label: String, id: String, items: impl Fn() -> Vec<MenuItem> + 'static) -> View {
    pressable()
        .h(px(size::BTN))
        .px_2()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .test_id(&id)
        .on_press(move || {
            let _ = popup_menu(items());
        })
        .child(mono(label).text_color(theme().fg_2()))
        .child(ui("▾").text_xs().text_color(theme().muted_foreground))
}

#[cfg(test)]
mod telemetry_tests {
    use super::*;
    use log_core::plugin::{FullLog, FullOut as PFull, FullSpan, Lines as PLines, PluginLog, PluginSpan, SpanKind as PKind, SpanPart as PPart, StatusCode as PStatus};

    fn span(first: u64, count: u32, span_id: u8) -> FullSpan {
        FullSpan {
            light: PluginSpan {
                lines: PLines { first, count },
                part: PPart::Whole,
                trace_id: [0xab; 16],
                span_id: [span_id; 8],
                parent: None,
                name: 0,
                service: 0,
                kind: PKind::Internal,
                status: PStatus::Unset,
                start_ns: Some(1_765_900_000_000_000_000),
                end_ns: Some(1_765_900_000_412_000_000),
            },
            status_message: String::new(),
            attrs: Vec::new(),
            resource: Vec::new(),
            events: Vec::new(),
        }
    }

    fn log(line: u64) -> FullLog {
        FullLog { light: PluginLog { lines: PLines { first: line, count: 1 }, time_ns: 1_765_900_000_000_000_000, severity: 9, trace_id: None, span_id: None, service: 0 }, body: "order placed".into(), attrs: Vec::new() }
    }

    #[test]
    fn the_heading_says_what_reads_the_format() {
        let p = ReaderRef::Plugin(PluginRef { name: "logcat-otel".into(), settings: Default::default() });
        assert_eq!(telemetry_title(None, None), "Telemetry: none");
        assert_eq!(telemetry_title(Some(&ReaderRef::Otlp), None), "Telemetry: OTLP (built-in)");
        assert_eq!(telemetry_title(Some(&p), Some("0.1.0")), "Telemetry: logcat-otel 0.1.0");
        assert_eq!(telemetry_title(Some(&p), None), "Telemetry: logcat-otel (not installed)");
        assert_eq!(reader_label(Some(&p), Some("0.1.0")), "logcat-otel 0.1.0");
    }

    // Spec log-format-editor, "Đếm trên Preview": 20 lines, 6 of them Chunks of 2 spans,
    // 11 log records, 2 lines of no record, 1 span without a span id.
    #[test]
    fn the_preview_counts_records_and_chunks_share_a_label() {
        let mut out = PFull { strings: vec!["GET /orders".into()], ..PFull::default() };
        out.spans.push(span(0, 3, 1));
        out.spans.push(span(3, 3, 2));
        for line in 6..17 {
            out.logs.push(log(line));
        }
        out.spans.push(span(19, 1, 0));
        let t = plugin_lines(&out, 20);
        assert_eq!(t.counts().summary(), "2 spans · 11 logs · 2 skipped · 1 error");
        for i in 0..6 {
            assert_eq!(t.lines[i].as_ref().unwrap().kind, LineKind::Span, "line {i}: every Chunk has the span's label");
        }
        assert!(t.lines[1].as_ref().unwrap().chunk && !t.lines[0].as_ref().unwrap().chunk);
        assert_eq!(t.lines[6].as_ref().unwrap().kind, LineKind::Log);
        assert_eq!(t.lines[17].as_ref().unwrap().kind, LineKind::Skip);
        let bad = t.lines[19].as_ref().unwrap();
        assert_eq!(bad.errors, vec!["span id: missing".to_string()]);
    }

    #[test]
    fn a_plugin_that_cannot_read_says_so_on_the_first_line() {
        let t = TelPreview::failed(5, "timed out".into());
        assert_eq!(t.lines[0].as_ref().unwrap().errors, vec!["plugin: timed out".to_string()]);
        assert_eq!(t.counts().errors, 1);
    }

    #[test]
    fn otlp_lines_are_counted_by_the_otlp_reader() {
        let lines = vec![
            r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","name":"POST /orders","startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000"}]}]}]}"#.to_string(),
            "not otlp".to_string(),
        ];
        let t = preview_otlp(&lines);
        assert_eq!(t.lines[0].as_ref().unwrap().kind, LineKind::Span);
        assert_eq!(t.counts().spans, 1);
    }

    #[test]
    fn a_setting_takes_the_formats_value_of_its_type_else_the_default() {
        let st = Setting { key: "tag".into(), kind: SettingKind::Text, default: json!("OTel"), label: "Log tag".into() };
        let mut p = PluginRef { name: "logcat-otel".into(), settings: Default::default() };
        assert_eq!(setting_value(&p, &st), json!("OTel"));
        p.settings.insert("tag".into(), json!("Trace"));
        assert_eq!(setting_value(&p, &st), json!("Trace"));
        p.settings.insert("tag".into(), json!(3));
        assert_eq!(setting_value(&p, &st), json!("OTel"), "a value of another type is not used");
        assert_eq!(typed_value(SettingKind::Number, "42"), json!(42));
        assert_eq!(typed_value(SettingKind::Number, "1.5"), json!(1.5));
        assert_eq!(typed_value(SettingKind::Number, "4x"), json!("4x"), "kept as typed; the plugin gets the default");
    }
}
