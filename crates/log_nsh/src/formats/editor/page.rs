//! The Log Format editor page: the form, the template line, the fields and the preview, the Format Tokens aside.

use crate::kit::tokens::AppTheme;
use crate::formats::editor::ASIDE_W;
use crate::formats::editor::BLOCK_GAP;
use crate::formats::editor::CTRL_H;
use crate::formats::editor::FIELD_COL_W;
use crate::formats::editor::LINE_NO_W;
use crate::formats::editor::MAIN_MAX_W;
use crate::formats::editor::MAIN_PB;
use crate::formats::editor::MAIN_PX;
use crate::formats::editor::NAME_W;
use crate::formats::editor::READ_ON_W;
use crate::formats::editor::SAVE_MIN_W;
use crate::formats::editor::STATE_W;
use crate::formats::editor::SWATCH;
use crate::formats::editor::TOP_H;
use crate::formats::editor::TelState;
use crate::formats::editor::close_now;
use crate::formats::editor::count_files;
use crate::formats::editor::draft;
use crate::formats::editor::edit;
use crate::formats::editor::file_uses;
use crate::formats::editor::origin_of;
use crate::formats::editor::preview_tel;
use crate::formats::editor::revert;
use crate::formats::editor::tel_label;
use crate::formats::editor::telemetry_section;
use crate::formats;
use crate::kit::tokens;
use log_core::log_format::CompiledFormat;
use log_core::log_format::FIXED_FIELDS;
use log_core::log_format::TOKENS;
use log_core::log_format::compile_template;
use log_core::log_format::preview_format;
use log_core::prefs::SetPage;
use nsh_base::theme;
use nsh_core::element::input;
use std::io::BufRead;
use std::path::Path;
use super::form::Apply;
use super::form::Draft;
use super::form::Origin;
use super::form::file_name;
use super::form::is_merged;
use super::form::save;
use super::form::space_name;
use super::form::users;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

// ----- the page ---------------------------------------------------------------


/// What each Format Token reads, and an example.
fn token_help(t: &str) -> (&'static str, &'static str) {
    match t {
        "TIMESTAMP" => ("A date and time", "2026-12-07 10:05:12.481"),
        "LEVEL" => ("A log level, word or letter", "INFO, WARN, E"),
        "WORD" => ("Letters, digits and _", "checkout"),
        "NOTSPACE" => ("Anything up to the next space", "c.s.api.CheckoutController"),
        "INT" => ("A whole number", "4121"),
        "NUMBER" => ("A number, with or without decimals", "4121, 0.25"),
        "IP" => ("An IPv4 or IPv6 address", "10.20.8.4"),
        "UUID" => ("A UUID", "3f2c…-9e1a"),
        "HEX" => ("A hex number", "0x7f3a, e3b0c442"),
        "QUOTED" => ("Text in double quotes, quotes included", "\"GET /health HTTP/1.1\""),
        "DATA" => ("Anything, as little as fits", "nio-8080-exec-3"),
        "GREEDY" => ("Everything to the end of the line", "the rest of the line"),
        _ => ("", ""),
    }
}

/// Lines to preview when no open file uses the format.
const SAMPLE: [&str; 6] = [
    "2026-12-07 10:05:12.481  INFO 4121 --- [nio-8080-exec-3] c.s.api.CheckoutController : POST /checkout user=alice took 182ms",
    "2026-12-07 10:05:12.733  WARN 4121 --- [pool-2-thread-1] c.s.pay.GatewayClient : retry 1/3 for order 88231",
    "2026-12-07 10:05:13.002 ERROR 4121 --- [pool-2-thread-1] c.s.pay.GatewayClient : timeout after 5000ms calling payment-gw",
    "\tat c.s.pay.GatewayClient.call(GatewayClient.java:88)",
    "GET /health 200 3ms",
    "2026-12-07 10:05:14.120 DEBUG 4121 --- [main] c.s.api.HealthCheck : ok",
];

/// The open files the format reads, the shown space's first: (label, path).
fn preview_files(w: Ws, d: &Draft) -> Vec<(String, std::path::PathBuf)> {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    let shown = w.file.with(|f| f.as_ref().map(|f| f.id));
    let mut spaces: Vec<_> = w.spaces.with(|v| v.iter().filter_map(|e| Some((e.id, e.loaded.clone()?))).collect());
    spaces.sort_by_key(|(id, _)| Some(*id) != shown);
    let mut out = Vec::new();
    for (_, space) in &spaces {
        for f in &space.files {
            if file_uses(&lib, &globs, d, space.is_merged(), space.reading.format.as_ref().map(|f| f.id.as_str()), &f.path) && !out.iter().any(|(_, p)| p == &f.path) {
                out.push((format!("{} › {}", space.name, f.name), f.path.clone()));
            }
        }
    }
    out
}

/// The first 20 lines of `path` (each cut to [`HEAD_LINE_MAX`] characters: whole, as
/// a reader of telemetry needs them, an OTLP request or a record's Chunks), kept per path:
/// the preview runs again at every template keystroke and must not open the
/// file on the UI thread each time. One `metadata` call tells if it changed;
/// a file that already had its 20 lines only grows at the end, so it is read
/// again only when it got shorter.
/// Longest a Preview line is kept; the rows cut what does not fit on screen.
const HEAD_LINE_MAX: usize = 64 * 1024;

pub(super) fn head_lines(path: &Path) -> Option<Vec<String>> {
    thread_local! {
        static HEADS: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, (u64, Vec<String>)>> = Default::default();
    }
    const HEAD: usize = 20;
    let len = std::fs::metadata(path).ok()?.len();
    let hit = HEADS.with(|h| h.borrow().get(path).filter(|(l, lines)| *l == len || (lines.len() >= HEAD && len >= *l)).map(|(_, lines)| lines.clone()));
    if hit.is_some() {
        return hit;
    }
    let file = std::fs::File::open(path).ok()?;
    let lines: Vec<String> = std::io::BufReader::new(file).lines().take(HEAD).map_while(Result::ok).map(|l| l.chars().take(HEAD_LINE_MAX).collect()).collect();
    HEADS.with(|h| {
        let mut h = h.borrow_mut();
        // A handful of files at most are previewed in a session; this only stops it from growing.
        if h.len() >= 64 {
            h.clear();
        }
        h.insert(path.to_path_buf(), (len, lines.clone()));
    });
    Some(lines)
}

/// Where the preview's lines come from, and the lines: the first 20 of the
/// file picked, else of an open file the format reads (`files`).
fn sample(w: Ws, d: &Draft, mut files: Vec<(String, std::path::PathBuf)>) -> (String, Vec<String>) {
    if let Some(p) = w.fmt.preview.with(|v| v.iter().find(|(pg, _)| *pg == d.page).map(|(_, p)| p.clone())) {
        match files.iter().position(|(_, x)| *x == p) {
            Some(i) => {
                let picked = files.remove(i);
                files.insert(0, picked);
            }
            // A file of a Log Space of several files, whose own format this is: its own lines (ADR-0022).
            None => {
                let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                files.insert(0, (label, p));
            }
        }
    }
    for (label, path) in &files {
        if let Some(lines) = head_lines(path) {
            return (label.clone(), lines);
        }
    }
    ("sample lines (no open file uses it)".to_string(), SAMPLE.iter().map(|s| s.to_string()).collect())
}

/// The token of each field of `template`: `%{TOKEN:field}`, or "regex" for a named group.
fn field_tokens(template: &str, fields: &[String]) -> Vec<String> {
    fields
        .iter()
        .map(|f| {
            let needle = format!(":{f}}}");
            match template.find(&needle).and_then(|end| template[..end].rfind("%{").map(|s| &template[s + 2..end])) {
                Some(tok) => format!("%{{{tok}}}"),
                None => "regex".to_string(),
            }
        })
        .collect()
}

pub fn format_page(w: Ws, page: String, apply: Apply) -> View {
    let p = page.clone();
    // Read once: the page is built again only when another tab shows.
    let d0 = untracked(|| draft(w, &page));
    let Some(d0) = d0 else {
        return view().flex_1().p_6().bg(theme().background).test_id("page").child(ui(format!("No Log Format named {page}.")).text_color(theme().muted_foreground));
    };
    let get = {
        let p = p.clone();
        move || draft(w, &p).unwrap_or_else(|| d0.clone())
    };
    let crumb = |t: &'static str, id: &'static str| {
        view().cursor_pointer().test_id(id).on_press(move || w.open_settings(SetPage::Formats)).child(ui(t).text_xs().text_color(theme().hint()))
    };
    let g1 = get.clone();
    let g2 = get.clone();
    // A memo: how many open files use the format changes rarely, while
    // `w.spaces` is written by every Live batch.
    let used_n = computed({
        let g = get.clone();
        move || count_files(w, &g())
    });
    let (pr, ps) = (p.clone(), p.clone());
    let top = view()
        .h(px(TOP_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_3p5()
        .pr_2p5()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .child(crumb("Settings", "crumb-settings"))
        .child(ui("›").text_color(theme().ghost()))
        .child(crumb("Log Formats", "crumb-formats"))
        .child(ui("›").text_color(theme().ghost()))
        .child(ui(move || SharedString::from(g1().name)).text_xs())
        .child(spacer())
        .child(dynamic(move || {
            let d = g2();
            let n = used_n.get();
            let (t, c) = if compile_template(&d.template).is_err() {
                ("Fix the template to save".to_string(), theme().destructive)
            } else if d.dirty() {
                ("Preview only — the open files still use the saved template".to_string(), theme().warn_text())
            } else {
                (format!("Saved · used by {}", plural(n, "open file")), theme().ok_text())
            };
            let note = w.fmt.note.get();
            let mut v = view().flex_row().items_center().gap_1p5();
            if !note.is_empty() {
                v = v.child(ui(note).text_xs().text_color(theme().destructive).test_id("format-note"));
            }
            let ok = compile_template(&d.template).is_ok() && d.dirty();
            let label = if !d.dirty() {
                "Saved".to_string()
            } else if n == 0 {
                "Save".to_string()
            } else {
                format!("Save · re-reads {}", plural(n, "file"))
            };
            let (pr, ps) = (pr.clone(), ps.clone());
            v.child(view().w(px(STATE_W)).flex_row().justify_end().test_id("format-state-slot").child(ui(t).truncate().text_xs().text_color(c).test_id("format-state")))
                .child(
                    view()
                        .h(px(size::BTN))
                        .px_2p5()
                        .rounded_md()
                        .justify_center()
                        .border_1()
                        .border_color(theme().border)
                        .opacity(if d.dirty() { 1.0 } else { alpha::MUTED })
                        .cursor_pointer()
                        .test_id("format-revert")
                        .on_press(move || revert(w, &pr))
                        .child(ui("Revert").text_xs().text_color(theme().fg_2())),
                )
                .child(
                    view()
                        .h(px(size::BTN))
                        .min_w(px(SAVE_MIN_W))
                        .px_2p5()
                        .rounded_md()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .bg(if ok { theme().primary } else { theme().primary_off() })
                        .cursor_pointer()
                        .test_id("format-save")
                        .on_press(move || {
                            if ok {
                                save(w, &ps, apply.reread);
                            }
                        })
                        .child(ui(label).text_xs().text_color(theme().background).font_weight(FontWeight::MEDIUM)),
                )
        }));

    let pa = p.clone();
    let ask = dynamic(move || {
        if w.fmt.ask.get().as_deref() != Some(pa.as_str()) {
            return view();
        }
        let d = draft(w, &pa);
        let can = d.as_ref().is_some_and(|d| compile_template(&d.template).is_ok());
        let n = d.as_ref().map_or(0, |d| count_files(w, d));
        let name = d.map(|d| d.name).unwrap_or_default();
        let reads = match n {
            0 => String::new(),
            1 => " Saving re-reads 1 open file.".to_string(),
            n => format!(" Saving re-reads {n} open files."),
        };
        let btn = |t: &'static str, id: &'static str, fg: AdaptiveColor, bg: AdaptiveColor| {
            view().h(px(size::BTN)).px_2p5().rounded_md().justify_center().border_1().border_color(theme().border).bg(bg).cursor_pointer().test_id(id).child(ui(t).text_xs().text_color(fg))
        };
        let (pc, pd, ps) = (pa.clone(), pa.clone(), pa.clone());
        view()
            .flex_none()
            .flex_row()
            .items_center()
            .gap_2p5()
            .px_3p5()
            .py_2()
            .bg(theme().warn_soft())
            .border_b(px(1.0))
            .border_color(theme().warn_edge())
            .label("Unsaved changes")
            .test_id("format-ask")
            .child(ui(format!("{name} has changes that are not saved.{reads}")).text_color(theme().warn_ink()))
            .child(spacer())
            .child(btn("Cancel", "ask-cancel", theme().fg_2(), theme().background).on_press(move || {
                let _ = &pc;
                w.fmt.ask.set(None)
            }))
            .child(btn("Discard", "ask-discard", theme().destructive, theme().background).on_press(move || close_now(w, &pd)))
            .child(btn("Save", "ask-save", theme().background, if can { theme().primary } else { theme().primary_off() }).on_press(move || {
                if can && save(w, &ps, apply.reread) {
                    let name = draft(w, &ps).map(|d| d.page).unwrap_or(ps.clone());
                    close_now(w, &name);
                }
            }))
    });

    // The unsaved-changes bar lies over the editor's top, out of the flow:
    // the editor does not move as it comes and goes (ticket 22).
    let below_top = view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .child(origin_note(w, p.clone(), apply))
        .child(view().flex_1().min_h(px(0.0)).flex_row().child(scroll().flex_1().min_w(px(0.0)).child(main(w, p.clone(), get.clone()))).child(aside(w, p)))
        .child(view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).child(ask));
    view()
        .flex_1()
        .min_h(px(0.0))
        .bg(theme().background)
        .test_id("page")
        .child(top)
        .child(below_top)
}

/// A line at the top of the editor saying which Log Space reads with it
/// (ADR-0022): opened from a file row of a Log Space of several files, the
/// format is the file's own, used when it is opened on its own; opened for
/// such a Log Space, it reads all its files, and another can be picked.
fn origin_note(w: Ws, page: String, apply: Apply) -> View {
    view().flex_none().child(dynamic(move || {
        let link = |t: String, id: &'static str, go: Box<dyn Fn()>| {
            view().cursor_pointer().test_id(id).on_press(move || go()).child(ui(t).text_xs().text_color(theme().primary))
        };
        let (text, action) = match origin_of(w, &page) {
            Some(Origin::Space(id)) if is_merged(w, id) => {
                let name = space_name(w, id);
                (format!("{name} reads all its files with this Log Format."), link("Use another…".into(), "format-use-another", Box::new(move || (apply.choose_space_format)(w, id))))
            }
            // While a file is Shown Alone: it is this file that reads with the format (ADR-0029).
            Some(Origin::File(id, i)) if is_merged(w, id) => {
                let space = space_name(w, id);
                let file = file_name(w, id, i);
                (format!("{file} reads alone with this Log Format in {space}."), link("Use another…".into(), "format-use-another", Box::new(move || (apply.choose_source_format)(w, id, i))))
            }
            _ => return view(),
        };
        view()
            .flex_none()
            .flex_row()
            .items_center()
            .gap_2p5()
            .px_3p5()
            .py_1p5()
            .bg(theme().primary_soft())
            .border_b(px(1.0))
            .border_color(theme().line_soft())
            .test_id("format-origin")
            .child(ui(text).text_xs().text_color(theme().fg_2()).test_id("format-origin-text"))
            .child(action)
    }))
}

fn label_input(label: &'static str, field: nsh_core::element::Input) -> View {
    view().gap_1().child(ui(label).text_xs().text_color(theme().hint())).child(field)
}

fn field_box() -> nsh_core::element::Input {
    input().h(px(CTRL_H)).px_2().rounded_md().border_1().border_color(theme().border).text_xs()
}

fn main(w: Ws, page: String, get: impl Fn() -> Draft + Clone + 'static) -> View {
    let (pn, pg, pt) = (page.clone(), page.clone(), page.clone());
    let (g1, g2, g3, g4, g5, g6) = (get.clone(), get.clone(), get.clone(), get.clone(), get.clone(), get.clone());
    // The open files the format reads, as a memo: `w.spaces` and `w.file` are
    // written by every Live batch, the list changes rarely, so the preview below
    // does not run again (nor reads a file) for a batch that leaves it alone.
    let files_now = computed({
        let g = get.clone();
        move || preview_files(w, &g())
    });
    // A memo, so a Live batch that does not change who uses the format leaves "Used by" alone.
    let users_now = computed(move || {
        let d = g6();
        w.fmt.lib.get();
        if d.id.is_empty() { Vec::new() } else { users(w, &d.id) }
    });
    view()
        .w_full()
        .max_w(px(MAIN_MAX_W))
        .px(px(MAIN_PX))
        .pt(px(BLOCK_GAP))
        .pb(px(MAIN_PB))
        .child(
            view()
                .flex_row()
                .gap_3p5()
                .items_end()
                .child(label_input("Name", field_box().w(px(NAME_W)).font_family(sans()).label("Name").value(move || g1().name).on_change(move |t: &str| edit(w, &pn, |d| d.name = t.to_string())).test_id("format-name")).w(px(NAME_W)))
                .child(
                    label_input(
                        "Applies on its own to files named",
                        field_box().font_family(crate::kit::mono_family()).label("File names").placeholder("app*.log, access*.log").value(move || g2().globs).on_change(move |t: &str| edit(w, &pg, |d| d.globs = t.to_string())).test_id("format-globs"),
                    )
                    .flex_1(),
                )
                .child(view().gap_1().child(ui("Used by").text_xs().text_color(theme().hint())).child(dynamic(move || {
                    let u = users_now.get();
                    let mut v = view().h(px(CTRL_H)).flex_row().items_center().gap_1p5();
                    if u.is_empty() {
                        return v.child(ui("no open file").text_xs().text_color(theme().faint()));
                    }
                    let files: usize = u.iter().map(|x| x.1).sum();
                    for (name, _) in u {
                        v = v.child(view().px_2().py_0p5().rounded_md().bg(theme().ok_soft()).child(ui(name).text_xs().text_color(theme().ok_text())));
                    }
                    v.child(ui(format!("{} open", plural(files, "file"))).text_xs().text_color(theme().hint()))
                }))),
        )
        .child(cap("Template").mt(px(BLOCK_GAP)).mb_1p5())
        .child(
            input()
                .h(px(CTRL_H))
                .px_2p5()
                .rounded_md()
                .border_1()
                .border_color(move || if compile_template(&g3().template).is_err() { theme().error_edge() } else { theme().primary_border() })
                .font_family(crate::kit::mono_family())
                .text_sm()
                .label("Template")
                .value(move || g4().template)
                .on_change(move |t: &str| edit(w, &pt, |d| d.template = t.to_string()))
                .test_id("format-template"),
        )
        .child(dynamic(move || template_line(&g5().template)))
        .child(
            ui("Write %{TOKEN:field} for each part; everything else is matched as written, and a space matches one or more spaces. Fields named timestamp, level, module and message fill the fixed columns; any other field becomes a column of its own.")
                .whitespace_normal()
                .mt_1p5()
                .text_xs()
                .text_color(theme().faint()),
        )
        .child(dynamic({
            let g = get.clone();
            move || fields_and_preview(w, &g(), files_now.get(), Part::Fields)
        }))
        // Between Fields and Preview (spec log-format-editor, "Bố cục trình soạn").
        .child(telemetry_section(w, page.clone(), get.clone()))
        .child(dynamic(move || fields_and_preview(w, &get(), files_now.get(), Part::Preview)))
}

/// Which half of [`fields_and_preview`] to draw: the Telemetry section lies between them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Fields,
    Preview,
}

/// The template again under its field, each field in its color, the wrong
/// part red and the reason under it. Both are one line, the reason's kept
/// while there is none, so nothing below moves as the user types (ticket 22).
fn template_line(t: &str) -> View {
    let mut line = mono("").text_xs().text_color(theme().muted_foreground).truncate();
    let (err_span, err) = match compile_template(t) {
        Ok(_) => (None, None),
        Err(e) => (Some(e.span.clone()), Some(e.message)),
    };
    let mut i = 0;
    let mut field = 0usize;
    while i < t.len() {
        let rest = &t[i..];
        let end = if rest.starts_with("%{") { rest.find('}').map_or(t.len(), |c| i + c + 1) } else { rest.find("%{").map_or(t.len(), |c| i + c) };
        let end = end.max(i + rest.chars().next().map_or(1, char::len_utf8));
        let piece = &t[i..end];
        let bad = err_span.as_ref().is_some_and(|s| s.start < end && (s.end > i || (s.start == s.end && s.start >= i && s.start < end)));
        let mut span = text(SharedString::from(piece.to_string()));
        if bad {
            span = span.text_color(theme().destructive).underline().text_decoration_wavy().text_decoration_color(theme().destructive);
        } else if piece.starts_with("%{") && piece.contains(':') {
            span = span.text_color(theme().field_fg(field % tokens::FIELDS)).font_weight(FontWeight::SEMIBOLD);
            field += 1;
        } else if piece.starts_with("%{") {
            span = span.text_color(theme().fg_2());
        }
        line = line.child(span);
        i = end;
    }
    let reason = match err {
        Some(e) => ui(e).text_color(theme().destructive).test_id("format-error"),
        None => ui(" "),
    };
    view().mt_1p5().test_id("format-echo").child(line).child(view().mt_1p5().child(reason.truncate().text_xs()))
}

fn fields_and_preview(w: Ws, d: &Draft, files: Vec<(String, std::path::PathBuf)>, part: Part) -> View {
    let cur = compile_template(&d.template);
    let stale = cur.is_err();
    let used: Option<CompiledFormat> = cur.ok().or_else(|| compile_template(&d.good).ok());
    let (source, lines) = sample(w, d, files.clone());
    // A line that starts with whitespace, after the first, goes with the line above.
    let cont = |i: usize, l: &str| i > 0 && l.starts_with(|c: char| c.is_whitespace());
    let parents: Vec<(usize, &str)> = lines.iter().enumerate().filter(|(i, l)| !cont(*i, l)).map(|(i, l)| (i, l.as_str())).collect();
    let mut out = view();
    let Some(c) = used else {
        if part == Part::Preview {
            return out;
        }
        return out.child(ui("The preview starts once the template can be read.").mt(px(BLOCK_GAP)).text_color(theme().faint()));
    };
    let preview = preview_format(&c, &parents, parents.iter().map(|(i, l)| (*i, *l)));
    // Fields: name, token, the column it fills, and how many lines it was read on.
    let total = parents.len();
    if part == Part::Fields {
        let toks = field_tokens(if stale { &d.good } else { &d.template }, &c.fields);
        out = out.child(cap("Fields").mt(px(BLOCK_GAP)).mb_1p5().test_id("format-fields-cap"));
        let head = |t: &'static str| ui(t).text_xs().text_color(theme().faint());
        out = out.child(
            view()
                .flex_row()
                .py_1()
                .border_b(px(1.0))
                .border_color(theme().line_soft())
                .child(head("Field").w(px(FIELD_COL_W)))
                .child(head("Token").w(px(FIELD_COL_W)))
                .child(head("Column").flex_1())
                .child(head("Read on").w(px(READ_ON_W))),
        );
        for (fi, f) in c.fields.iter().enumerate() {
            let hits = preview.lines.iter().filter(|l| l.fields.iter().any(|(r, k)| *k == fi && r.start < r.end)).count();
            let fixed = FIXED_FIELDS.contains(&f.as_str());
            let col = if fixed { format!("{} (fixed column)", f.to_uppercase()) } else { format!("New column “{f}”") };
            let cov_c = if hits == total { theme().ok_text() } else if hits > 0 { theme().warn_text() } else { theme().destructive };
            out = out.child(
                view()
                    .flex_row()
                    .items_center()
                    .py_1p5()
                    .border_b(px(1.0))
                    .border_color(theme().line_faint())
                    .test_id(&format!("format-field-{f}"))
                    .child(view().w(px(FIELD_COL_W)).flex_row().items_center().gap_1p5().child(view().w(px(SWATCH)).h(px(SWATCH)).rounded_sm().bg(theme().field_bg(fi % tokens::FIELDS))).child(mono(f.clone())))
                    .child(mono(toks[fi].clone()).w(px(FIELD_COL_W)).text_color(theme().muted_foreground))
                    .child(ui(col).flex_1().text_color(if fixed { theme().fg_2() } else { theme().primary_text() }))
                    .child(mono(format!("{hits} of {total} lines")).w(px(READ_ON_W)).text_right().text_color(cov_c)),
            );
        }
        return out;
    }
    // What the format's reader makes of each line, when it has one (a Reader
    // Plugin reads in the background: `None` until it has).
    let (tel, reading) = match preview_tel(w, d.reader.as_ref(), &lines) {
        TelState::Done(t) => (Some(t), None),
        TelState::Reading(name) => (None, Some(name)),
        TelState::None => (None, None),
    };
    // Preview: each line with its fields in their colors; a line not matched says so.
    let summary = preview.summary();
    let all = preview.matched() == total;
    // A stale preview says so in this heading row, not on a line of its own
    // that would push the preview down (ticket 22).
    let mut said = view().flex_1().min_w(px(0.0)).flex_row().items_center().gap_2p5().child(ui(format!("· first {} lines", lines.len())).text_xs().text_color(theme().hint()).flex_none());
    if stale {
        said = said.child(ui("Showing last valid pattern — the preview updates again once the template is fixed.").truncate().min_w(px(0.0)).text_xs().text_color(theme().warn_text()).test_id("format-stale"));
    }
    out = out.child(
        view()
            .flex_row()
            .items_center()
            .gap_2p5()
            .mt(px(BLOCK_GAP))
            .mb_1p5()
            .child(cap("Preview"))
            .child(ui("sample from").text_xs().text_color(theme().hint()))
            .child(preview_pick(w, d, source, files))
            .child(said)
            .child(ui(summary).text_xs().text_color(if all { theme().ok_text() } else { theme().warn_text() }).test_id("format-count")),
    );
    if let Some(name) = reading {
        out = out.child(
            view()
                .flex_row()
                .justify_end()
                .mb_1p5()
                .child(ui(format!("Reading with {name}…")).text_xs().text_color(theme().hint()).test_id("format-tel-count")),
        );
    }
    if let Some(t) = &tel {
        let n = t.counts();
        out = out.child(
            view()
                .flex_row()
                .justify_end()
                .mb_1p5()
                .child(ui(n.summary()).text_xs().text_color(if n.errors == 0 { theme().ok_text() } else { theme().destructive }).test_id("format-tel-count")),
        );
    }
    let mut box_ = view().rounded_md().border_1().border_color(theme().line_soft()).overflow_hidden().opacity(if stale { alpha::DISABLED } else { 1.0 }).test_id("format-preview");
    let mut pi = 0usize;
    for (i, l) in lines.iter().enumerate() {
        let (body, note, note_c, bg) = if cont(i, l) {
            (mono(l.clone()).text_color(theme().foreground), "goes with the line above", theme().faint(), theme().background)
        } else {
            let pl = &preview.lines[pi];
            pi += 1;
            if pl.matched {
                let mut t = mono("").text_color(theme().foreground);
                let mut at = 0;
                for (r, k) in &pl.fields {
                    if r.start < at {
                        continue;
                    }
                    if r.start > at {
                        t = t.child(SharedString::from(l[at..r.start].to_string()));
                    }
                    t = t.child(text(SharedString::from(l[r.clone()].to_string())).text_color(theme().field_fg(k % tokens::FIELDS)));
                    at = r.end;
                }
                if at < l.len() {
                    t = t.child(SharedString::from(l[at..].to_string()));
                }
                (t, "", theme().faint(), theme().background)
            } else {
                (mono(l.clone()).text_color(theme().foreground), "not matched — stays in MESSAGE", theme().warn_text(), theme().warn_soft())
            }
        };
        let mut row = view()
            .flex_row()
            .items_start()
            .gap_2p5()
            .px_2p5()
            .py_1()
            .border_t(px(1.0))
            .border_color(theme().line_faint())
            .bg(bg)
            .child(mono(format!("{}", i + 1)).w(px(LINE_NO_W)).text_right().text_xs().text_color(theme().ghost()))
            .child(view().flex_1().min_w(px(0.0)).child(body.text_xs().whitespace_normal()))
            .child(ui(note).text_xs().text_color(note_c));
        if let Some(t) = &tel {
            row = row.child(tel_label(i, t.lines.get(i).and_then(|x| x.as_ref())));
        }
        box_ = box_.child(row);
    }
    out.child(box_).child(
        ui("A line the template does not match is read by Auto-detect; continuation lines go with the line above. Saving re-reads the open files that use the format.")
            .whitespace_normal()
            .mt_1p5()
            .text_xs()
            .text_color(theme().faint()),
    )
}

/// "sample from api-prod › app.log ▾": another open file this Log Format reads.
fn preview_pick(w: Ws, d: &Draft, source: String, files: Vec<(String, std::path::PathBuf)>) -> View {
    let page = d.page.clone();
    let mut v = view().flex_row().items_center().gap_1().px_1().rounded_md().test_id("format-preview-pick").child(mono(source).text_xs().text_color(theme().fg_2()));
    if files.len() > 1 {
        v = v.cursor_pointer().hover_bg().label("Pick another open file this Log Format reads").child(ui("▾").text_xs().text_color(theme().muted_foreground)).on_press(move || {
            let items: Vec<nsh_core::element::desktop::MenuItem> = files
                .iter()
                .map(|(label, path)| {
                    let (page, path) = (page.clone(), path.clone());
                    nsh_core::element::desktop::MenuItem::new(label.clone()).on_select(move || {
                        w.fmt.preview.update(|v| {
                            v.retain(|(p, _)| *p != page);
                            v.push((page.clone(), path.clone()));
                        });
                    })
                })
                .collect();
            let _ = nsh_core::element::desktop::popup_menu(items);
        });
    }
    v
}

/// The Format Tokens whose name or help has `q` (any case).
pub fn tokens_matching(q: &str) -> Vec<&'static str> {
    let q = q.trim().to_lowercase();
    TOKENS.iter().map(|(t, _)| *t).filter(|t| {
        let (d, ex) = token_help(t);
        q.is_empty() || format!("{t} {d} {ex}").to_lowercase().contains(&q)
    }).collect()
}

/// "+ Custom token (name + regex)…": a named group `(?<name>regex)` at the end of the template.
fn custom_token(w: Ws, page: String) -> View {
    let c = w.fmt.custom;
    let form = move || {
        let page = page.clone();
        let field = |placeholder: &'static str, id: &'static str, get: fn(&(String, String)) -> String, set: fn(&mut (String, String), String)| {
            input()
                .h(px(size::BTN))
                .px_1p5()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .font_family(crate::kit::mono_family())
                .text_xs()
                .placeholder(placeholder)
                .value(move || c.with(|v| v.as_ref().map(get).unwrap_or_default()))
                .on_change(move |t: &str| c.update(|v| if let Some(v) = v { set(v, t.to_string()) }))
                .test_id(id)
        };
        let add = move || {
            let Some((name, re)) = c.get_untracked() else { return };
            let (name, re) = (name.trim().to_string(), re.trim().to_string());
            if name.is_empty() || re.is_empty() || !name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
                w.say("A custom token needs a name (letters, digits, _) and a regex".into());
                return;
            }
            edit(w, &page, |d| d.template = format!("{} (?<{name}>{re})", d.template.trim_end()));
            c.set(None);
        };
        view()
            .gap_1p5()
            .mb_1p5()
            .child(field("name", "custom-token-name", |v| v.0.clone(), |v, t| v.0 = t))
            .child(field("regex, such as [A-Z]{3}-\\d+", "custom-token-regex", |v| v.1.clone(), |v, t| v.1 = t))
            .child(
                view()
                    .flex_row()
                    .gap_1p5()
                    .child(view().px_2().py_1().rounded_md().bg(theme().primary).cursor_pointer().test_id("custom-token-add").on_press(add).child(ui("Add").text_xs().text_color(theme().background)))
                    .child(view().px_2().py_1().rounded_md().border_1().border_color(theme().border).cursor_pointer().on_press(move || c.set(None)).child(ui("Cancel").text_xs())),
            )
    };
    // The form opens above the link: the box grows upward from the window's
    // bottom, so the link and its note stay where they are (ticket 22).
    view()
        .px_3()
        .py_2p5()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .child(when(move || c.get().is_some(), form))
        .child(
            view()
                .cursor_pointer()
                .test_id("custom-token")
                .on_press(move || c.set(if c.get_untracked().is_some() { None } else { Some(Default::default()) }))
                .child(ui("+ Custom token (name + regex)…").text_xs().text_color(theme().primary)),
        )
        .child(ui("Regex lives only here, to say which stretch of a line a field takes.").whitespace_normal().mt_1().text_xs().text_color(theme().hint()))
}

/// The right side: templates to start from, then the Format Tokens (a click adds one at the end).
fn aside(w: Ws, page: String) -> View {
    let mut starts = view().px_3().pt_3().pb_2p5().border_b(px(1.0)).border_color(theme().line_soft()).child(cap("Start from").mb_1p5());
    for (i, (name, t, _)) in log_core::log_format::BUILT_IN.iter().enumerate() {
        let p = page.clone();
        starts = starts.child(
            pressable()
                .px_2()
                .py_1()
                .rounded_md()
                .test_id(&format!("format-start-{i}"))
                .on_press(move || edit(w, &p, |d| d.template = t.to_string()))
                .child(ui(*name).text_color(theme().foreground))
                .child(mono(*t).truncate().text_xs().text_color(theme().faint())),
        );
    }
    let p2 = page.clone();
    let toks = dynamic(move || {
    let page = p2.clone();
    let mut toks = view().px_1p5().pb_2();
    let found = tokens_matching(&w.fmt.tok_q.get());
    if found.is_empty() {
        toks = toks.child(ui("No token has that").px_2().py_1p5().text_xs().text_color(theme().faint()));
    }
    for tok in found {
        let p = page.clone();
        let (d, ex) = token_help(tok);
        toks = toks.child(
            pressable()
                .px_2()
                .py_1p5()
                .rounded_md()
                .test_id(&format!("token-{tok}"))
                .on_press(move || {
                    edit(w, &p, |d| {
                        // A field name of its own: level, level2, ...
                        let base = tok.to_lowercase();
                        let taken = |n: &str| d.template.contains(&format!(":{n}}}"));
                        let name = if !taken(&base) { base.clone() } else { (2..).map(|i| format!("{base}{i}")).find(|n| !taken(n)).unwrap() };
                        d.template = format!("{} %{{{tok}:{name}}}", d.template.trim_end());
                    })
                })
                .child(mono(tok).font_weight(FontWeight::SEMIBOLD).text_color(theme().primary_text()))
                .child(ui(d).text_xs().text_color(theme().fg_2()))
                .child(mono(ex).truncate().text_xs().text_color(theme().faint())),
        );
    }
    toks
    });
    let find = input()
        .mt_1p5()
        .h(px(size::BTN))
        .px_1p5()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .text_xs()
        .placeholder("Find a token")
        .value(w.fmt.tok_q)
        .on_change(move |t: &str| w.fmt.tok_q.set(t.to_string()))
        .test_id("token-find");
    view()
        .w(px(ASIDE_W))
        .flex_none()
        .bg(theme().sunk())
        .border_l(px(1.0))
        .border_color(theme().line_soft())
        .child(starts)
        .child(view().px_3().pt_3().pb_2().child(cap("Format Tokens")).child(find))
        .child(scroll().flex_1().min_h(px(0.0)).child(toks))
        .child(custom_token(w, page))
}
