//! Save Diagnostics…: reading the window into Facts, the command, the Settings block.

use nsh_base::theme;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::kit::*;
use super::logbuf;
use crate::spaces::entry::SpaceKind;
use crate::ws::Ws;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use serde_json::{Value, json};
use super::{FPS_LINES, Facts, FileRef, LOG_LINES, LogLine, TabInfo, Timed, default_file_name, file_name_of, include_full_paths, refresh_of, renderer_of, report, set_include_full_paths};

/// Reads the window and the app's log for the report. On the UI thread.
pub fn gather(w: Ws) -> Facts {
    let os = nsh_core::element::os();
    let (major, minor) = nsh_core::element::os_version();
    let os = format!("{} {major}.{minor}", os.name());
    let info = nsh_core::element::app_info();
    let version = info.as_ref().and_then(|i| i.version.clone()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let dev = info.as_ref().map_or(cfg!(debug_assertions), |i| i.development);
    let app = match info.as_ref().and_then(|i| i.build) {
        Some(b) => format!("{version} (build {b}), {}", if dev { "dev" } else { "release" }),
        None => format!("{version}, {}", if dev { "dev" } else { "release" }),
    };
    let size = untracked(nsh_core::element::window);
    let window = format!("{} x {} pt, pixel ratio {}", size.width.0.round(), size.height.0.round(), untracked(nsh_core::element::pixel_ratio));

    let info_log = logbuf::query(log::Level::Info, None, None, logbuf::MAX_LIMIT);
    let messages: Vec<String> = info_log.iter().map(|e| e.message.clone()).collect();
    let renderer = renderer_of(os.split(' ').next().unwrap_or(""), &messages);
    let fps: Vec<Timed> = logbuf::query(log::Level::Info, Some("nsh::fps"), None, FPS_LINES).into_iter().map(|e| Timed { time_ms: e.time_ms, message: e.message }).collect();
    let refresh_hz = fps.iter().rev().find_map(|l| refresh_of(&l.message));
    let log: Vec<LogLine> = logbuf::query(log::Level::Warn, None, None, LOG_LINES)
        .into_iter()
        .map(|e| LogLine { time_ms: e.time_ms, level: e.level.as_str().to_string(), module: e.module, message: e.message })
        .collect();

    let shown = w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part)));
    let mut tabs = Vec::new();
    for t in w.tabs.get_untracked() {
        let Some(e) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == t.space).cloned()) else { continue };
        let live = e.kind == SpaceKind::Live;
        let names: Vec<String> = (0..e.sources.len()).map(|i| e.names.get(i).cloned().unwrap_or_default()).collect();
        let loaded = e.loaded.clone();
        // A File View is the one file; a Log Space, every file.
        let picked: Vec<usize> = match t.part {
            Some(i) => vec![i],
            None => (0..e.sources.len()).collect(),
        };
        let files: Vec<FileRef> = picked
            .iter()
            .map(|&i| {
                let path = loaded.as_ref().and_then(|sp| sp.files.get(i)).map(|f| f.path.display().to_string()).unwrap_or_else(|| e.sources.get(i).map(|s| s.label()).unwrap_or_default());
                let name = loaded.as_ref().and_then(|sp| sp.files.get(i)).map(|f| f.name.clone()).or_else(|| names.get(i).cloned()).filter(|n| !n.is_empty()).unwrap_or_else(|| file_name_of(&path).to_string());
                FileRef { name, path }
            })
            .collect();
        let space = match (t.part, loaded.as_ref()) {
            (Some(i), Some(sp)) => sp.alone(i),
            (None, Some(sp)) => Some(sp.clone()),
            _ => None,
        };
        let bytes = if live { None } else { files.iter().map(|f| std::fs::metadata(&f.path).ok().map(|m| m.len())).sum::<Option<u64>>() };
        let format = space.as_ref().and_then(|sp| sp.reading.format.as_ref().map(|f| f.name.clone())).unwrap_or_else(|| "Auto-detect".to_string());
        let kind = if live { "Live" } else if files.len() > 1 { "Log Space" } else { "file" };
        let active = shown == Some((t.space, t.part));
        tabs.push(TabInfo { kind, files, rows: space.as_ref().map(|sp| sp.len()), bytes, loaded: space.is_some(), active, format, live });
    }

    let devices = log_core::device::Store::load().devices();
    let mut redact: Vec<String> = Vec::new();
    for d in &devices {
        redact.extend([d.host.clone(), d.user.clone(), d.name.clone(), d.adb_serial.clone(), d.serial_port.clone()]);
    }
    redact.push(w.query.get_untracked());
    w.fh.rules.with_untracked(|v| redact.extend(v.iter().map(|r| r.text.clone())));

    Facts {
        saved: chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z").to_string(),
        app,
        os,
        renderer,
        refresh_hz,
        window,
        tabs,
        devices: devices.len(),
        changed: w.set.prefs.with_untracked(|p| p.changed()),
        fps,
        activity: crate::diagnostics::activity::snapshot(),
        log,
        redact,
    }
}

/// What Save Diagnostics… takes instead of the save dialog.
const SAVE_ARGS: &[Arg] = &[
    Arg::required("path", ArgKind::Path, "The text file to write (made, or replaced). It holds no line of the logs, no Search or Highlight text, no passwords and no Device hosts."),
    Arg::optional("full_paths", ArgKind::Bool, "true: the file's paths in full; false: file names only. Without it, what \"Include full paths\" on the Settings page says (it is not changed)."),
];

/// Save Diagnostics…: asks where (a dated name) and saves there; the
/// button of Settings › Appearance too.
pub fn save(w: Ws) {
    let _ = save_cmd(&Ctx::shown(w));
}

/// Save Diagnostics… with `path`: writes the file off the UI thread and
/// shows it in Finder / Explorer (not for an agent). Without, the save
/// dialog asks where; it calls this again with the place picked. The
/// app's, not a View's: whatever the View.
fn save_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some(typed) = cx.text("path") else {
        crate::diagnostics::activity::record("save-diagnostics", "asked".to_string());
        let cx = cx.clone();
        w.root.run(|| {
            spawn(async move {
                let dialog = nsh_core::file_dialog::SaveDialog::new().file_name(default_file_name(chrono::Local::now().date_naive())).title("Save Diagnostics");
                let Ok(Some(path)) = nsh_core::element::pick_save_path(dialog).await else { return };
                let mut args = json!({ "path": path.to_string_lossy().into_owned() });
                if let Some(full) = cx.flag("full_paths") {
                    args["full_paths"] = json!(full);
                }
                let _ = save_cmd(&cx.with_args(args));
            })
        });
        return Ok(Value::Null);
    };
    let path = log_core::files::picker::expand(typed.trim());
    if path.is_dir() {
        return Err(format!("{} is a folder: give the file's path", path.display()));
    }
    let full = cx.flag("full_paths").unwrap_or_else(include_full_paths);
    let text = report(&gather(w), full);
    let reveal = cx.actor.is_none();
    let out = json!({ "path": path.to_string_lossy().into_owned() });
    w.root.run(|| {
        spawn(async move {
            let to = path.clone();
            match log_core::files::disk::write_off_ui(move || std::fs::write(&to, text)).await {
                Ok(()) if !reveal => w.say(format!("Saved diagnostics to {}", path.display())),
                Ok(()) => match nsh_core::element::reveal_path(path.clone()).await {
                    Ok(()) => w.say(format!("Saved diagnostics to {}", path.display())),
                    Err(e) => w.say(format!("Saved diagnostics to {}, but could not show it: {e}", path.display())),
                },
                Err(e) => w.say(format!("Could not save diagnostics: {e}")),
            }
        })
    });
    Ok(out)
}

/// The Palette's command.
pub fn command() -> crate::command::Command {
    crate::command::Command { asks: true, args: SAVE_ARGS, ..crate::command::Command::view("diagnostics.save", "Diagnostics", "Save Diagnostics…", save_cmd) }
}

/// Under the rows of Appearance: the button, its tick, and what the file holds.
pub fn settings_block(w: Ws) -> View {
    let full = signal(include_full_paths());
    view()
        .pt_3()
        .gap_1p5()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .test_id("diagnostics")
        .child(ui("Diagnostics").text_sm().font_weight(FontWeight::MEDIUM))
        .child(
            ui("Save a text file with the app's version, OS, renderer, the tabs' sizes, the settings you changed, the monitor's latest numbers and the app's warnings. It holds no line of your logs, no Search or Highlight text, no passwords and no Device hosts. Read it, then attach it to a report; nothing is sent by the app.")
                .whitespace_normal()
                .text_xs()
                .text_color(theme().hint()),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(action_btn("Save Diagnostics…", "diagnostics-save", false, move || save(w)))
                .child({
                    let flip = press_of(move || {
                        let on = !full.get_untracked();
                        set_include_full_paths(on);
                        full.set(on);
                    });
                    let sw = flip.clone();
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .label("Include full paths")
                        .test_id("diagnostics-full-paths")
                        .on_press(run_of(&flip))
                        .child(dynamic(move || switch_in_row(full.get(), "Include full paths", &sw)))
                        .child(ui("Include full paths (file names only otherwise)").text_xs().text_color(theme().fg_2()))
                }),
        )
}
