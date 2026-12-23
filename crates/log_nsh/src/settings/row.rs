//! One setting's row: name, where it applies, help, reset, and its control.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use nsh_base::theme;
use log_core::prefs::{Def, Kind};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::{AccessibilityState, EllipsizeMode};
use crate::settings::NUMBER_W;
use crate::settings::ROW_PY;
use crate::settings::UNIT_W;
use crate::settings::commit_number;
use crate::settings::copy;
use crate::settings::reset;
use crate::settings::set_value;
use crate::settings::stacked;
use log_core::prefs;

// Two heights, kept whatever a row says, so nothing moves: a row with help
// (name and help) and a row without (as tall as a field).
/// A line of small text: help, a count, a status.
const LINE_H: f32 = size::LINE_XS;
/// A row's name line, and its help: two lines, never more.
const NAME_H: f32 = size::LINE_SM;
const HELP_H: f32 = 2.0 * LINE_H;
/// The step a row under another switch is set in by.
const INDENT: f32 = 20.0; // token-ok: one step of the permission chain

/// The shrink factor of what gives way before the name beside it does.
const GIVES_FIRST: f32 = 1000.0;

/// The setting whose switch has to be on for `key`'s control to work: the
/// switch above it in the chain, and the MCP Server for its Port.
fn needs(key: &str) -> Option<&'static str> {
    if key == prefs::MCP_PORT { Some(prefs::MCP_SERVER) } else { prefs::switch_parent(key) }
}

/// A setting's row, and what hangs under it (`server_note`: under the MCP Server).
pub(crate) fn row(w: Ws, d: &'static Def, place: &'static str, server_note: fn(Ws) -> View) -> View {
    match d.key {
        prefs::MCP_SERVER => view().child(line(w, d, place)).child(server_note(w)),
        prefs::MCP_DEVICES => view().child(line(w, d, place)).child(devices_for_agents(w)),
        prefs::ADB_PROGRAM => view().child(line(w, d, place)).child(adb_block(w)),
        _ => line(w, d, place),
    }
}

/// The only rows with ↺: a default that is hard to get back to by hand (a limit
/// that costs memory, a port that breaks the connection, a path picked in a dialog).
const RESETTABLE: [&str; 8] = ["liveWindow", "fullRead", "warmBudget", "indexCacheLimit", prefs::MCP_PORT, prefs::ADB_PORT, prefs::DOWNLOAD_DIR, prefs::ADB_PROGRAM];

fn line(w: Ws, d: &'static Def, place: &'static str) -> View {
    let s = w.set;
    let key = d.key;
    let changed = move || s.prefs.with(|p| p.is_changed(key));
    // Its parent switch is off: dimmed, and it takes no press.
    let blocked = move || needs(key).is_some_and(|parent| !s.prefs.with(|p| p.switch(parent)));
    let dim = move || if blocked() { alpha::DISABLED } else { 1.0_f32 };
    let bad = move || s.bad.with(|v| v.iter().find(|(k, _)| k == key).map(|(_, t)| t.clone()));
    // A switch is narrow enough to stay beside its text at every width.
    let narrow_page = stacked(w);
    let is_switch = matches!(d.kind, Kind::Switch(_));
    let stacked = computed(move || !is_switch && narrow_page.get());
    // The place gives way first, then the name; a row with no place has no box for one.
    let mut head = view()
        .h(px(NAME_H))
        .flex_row()
        .items_center()
        .gap(px(sp::SM))
        .child(
            view()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .tooltip(tip_wrapped(d.help))
                .child(ui(d.label).truncate().text_sm().font_weight(FontWeight::MEDIUM).opacity(dim).test_id(&format!("set-{key}-label"))),
        );
    let place_text = move || {
        if place.is_empty() {
            return view();
        }
        view().min_w(px(0.0)).child(mono(place).truncate().text_xs().text_color(theme().ghost()).test_id(&format!("set-{key}-place")))
    };
    let said = move |t: String| note_line(not_a_number(key, &t), NoteTone::Error).test_id(&format!("set-{key}-error"));
    // A row without help has no line under the name: there a number that was
    // not one is said where the place is.
    let after_name = view().flex_shrink(GIVES_FIRST).min_w(px(0.0));
    head = head.child(if d.short.is_empty() {
        after_name.child(dynamic(move || match bad() {
            Some(t) => view().min_w(px(0.0)).tooltip(tip_wrapped(not_a_number(key, &t))).child(said(t)),
            None => place_text(),
        }))
    } else {
        after_name.child(place_text())
    });
    let info = view()
        .flex_1()
        // Stacked, the text takes a line of its own and the control wraps under it.
        .min_w(move || if stacked.get() { Length::from(relative(1.0)) } else { Length::from(px(0.0)) })
        .test_id(&format!("set-{key}-info"));
    let info = if d.short.is_empty() {
        info.h(px(size::FIELD_H)).justify_center().child(head)
    } else {
        // A number that was not one is said in place of the help, on one line
        // laid over it: the help keeps its room, so nothing moves (ticket 22).
        let help = view()
            .relative()
            .mt_1()
            .h(px(HELP_H))
            .child(
                view().h(px(HELP_H)).overflow_hidden().tooltip(tip_wrapped(d.help)).opacity(move || if bad().is_some() { 0.0_f32 } else { 1.0 }).child(
                    note(d.short, NoteTone::Hint)
                        .number_of_lines(2u32)
                        .text_overflow(EllipsizeMode::Tail)
                        .test_id(&format!("set-{key}-help")),
                ),
            )
            .child(dynamic(move || match bad() {
                Some(t) => view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).child(said(t)),
                None => view(),
            }));
        info.child(head).child(help)
    };
    let control: View = match d.kind {
        Kind::Switch(_) => {
            let on = move || s.prefs.with(|p| p.switch(key));
            // Dimmed by the switch itself while its parent is off.
            switch(d.label, format!("set-{key}"))
                .checked(on)
                .disabled(blocked)
                .on_change(move |v| set_value(w, key, v.to_string()))
        }
        // The adb server port while an environment variable decides it: shown, greyed, and said.
        Kind::Number { .. } if key == prefs::ADB_PORT && log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).is_some() => {
            let var = log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).unwrap_or_default();
            let port = log_core::adb::AdbServer::local(None).port();
            view()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_1p5()
                .opacity(alpha::DISABLED)
                .label(format!("{}, set by {var}", d.label))
                .accessibility_state(AccessibilityState { disabled: true, ..AccessibilityState::default() })
                .child(mono(port.to_string()).text_xs().text_color(theme().fg_2()).test_id(&format!("set-{key}-value")))
                .child(note_line(format!("Set by {var}"), NoteTone::Hint).flex_shrink(1.0).min_w(px(0.0)).test_id(&format!("set-{key}-env")))
        }
        // A number with a step (the Data Font size) is a `NumberInput`.
        Kind::Number { unit, .. } if prefs::step(key).is_some() => stepper_number(w, key, d.label, unit),
        Kind::Number { unit, .. } => {
            let typed = signal(copy::shown(key, s.prefs.get_untracked().number(key)));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(copy::shown(key, s.prefs.with(|p| p.number(key)))));
            let line = view().flex_row().items_center().gap_1p5().opacity(dim);
            line.child(
                view().w(px(NUMBER_W)).child(
                    field()
                        .error_when(move || s.bad.with(|v| v.iter().any(|(k, _)| k == key)))
                        .disabled(blocked)
                        .w_full()
                        .label(d.label)
                        .value(typed)
                        .on_change(move |t: &str| typed.set(t.to_string()))
                        .on_submit(move |t: &str| commit_number(w, key, t, typed))
                        .on_blur(move || commit_number(w, key, &typed.get_untracked(), typed))
                        .test_id(&format!("set-{key}-input")),
                ),
            )
            .child(view().w(px(UNIT_W)).child(note_line(unit, NoteTone::Hint)))
        }
        Kind::Theme => crate::settings::appearance::control(w),
        // The Data Font is picked from the fonts of this computer.
        Kind::Text { .. } if key == prefs::DATA_FONT => crate::settings::font_picker::control(w),
        Kind::Text { default } => {
            let typed = signal(s.prefs.get_untracked().choice(key));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(s.prefs.with(|p| p.choice(key))));
            let commit = move |t: &str| {
                let t = t.trim().to_string();
                if t != s.prefs.with_untracked(|p| p.choice(key)) {
                    set_value(w, key, t);
                }
            };
            view().flex_shrink(1.0).min_w(px(0.0)).flex_row().items_center().gap_1p5().child(
                view().w(px(size::NAME_W)).flex_shrink(1.0).min_w(px(0.0)).child(
                    field()
                        .w_full()
                        .label(d.label)
                        .placeholder(default)
                        .value(typed)
                        .on_change(move |t: &str| typed.set(t.to_string()))
                        .on_submit(move |t: &str| commit(t))
                        .on_blur(move || commit(&typed.get_untracked()))
                        .test_id(&format!("set-{key}-input")),
                ),
            )
        }
        Kind::Folder { default } => view()
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                mono(move || {
                    let v = s.prefs.with(|p| p.choice(key));
                    SharedString::from(if v.is_empty() { default.to_string() } else { v })
                })
                .w(px(size::NAME_W))
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .truncate()
                .text_xs()
                .text_color(theme().fg_2())
                .test_id(&format!("set-{key}-path")),
            )
            .child(btn("Choose…", format!("set-{key}-choose")).on_press(move || {
                w.root.run(|| {
                    spawn(async move {
                        let dialog = nsh_core::file_dialog::OpenDialog::folders().title("Download folder").button_label("Choose");
                        if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                            if let Some(p) = paths.pop() {
                                set_value(w, key, p.display().to_string());
                            }
                        }
                    })
                });
            })),
        Kind::Command { default } => {
            let typed = signal(s.prefs.get_untracked().choice(key));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(s.prefs.with(|p| p.choice(key))));
            let commit = move |t: &str| {
                let t = t.trim().to_string();
                if t != s.prefs.with_untracked(|p| p.choice(key)) {
                    set_value(w, key, t);
                }
            };
            view().flex_shrink(1.0).min_w(px(0.0)).flex_row().items_center().gap_1p5().child(
                view().w(px(size::NAME_W)).flex_shrink(1.0).min_w(px(0.0)).child(
                    field()
                        .w_full()
                        .label(d.label)
                        .placeholder(default)
                        .value(typed)
                        .on_change(move |t: &str| typed.set(t.to_string()))
                        .on_submit(move |t: &str| commit(t))
                        .on_blur(move || commit(&typed.get_untracked()))
                        .test_id(&format!("set-{key}-input")),
                ),
            )
        }
        Kind::Path { default } => view()
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                mono(move || {
                    let v = s.prefs.with(|p| p.choice(key));
                    SharedString::from(if v.is_empty() { default.to_string() } else { v })
                })
                .w(px(size::NAME_W))
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .truncate()
                .text_xs()
                .text_color(theme().fg_2())
                .test_id(&format!("set-{key}-path")),
            )
            .child(btn("Choose…", format!("set-{key}-choose")).on_press(move || {
                w.root.run(|| {
                    spawn(async move {
                        let dialog = nsh_core::file_dialog::OpenDialog::files().title("ADB program").button_label("Choose");
                        if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                            if let Some(p) = paths.pop() {
                                set_value(w, key, p.display().to_string());
                            }
                        }
                    })
                });
            })),
        Kind::Choice { opts, .. } => segments(d.label, opts.iter().map(|&(id, label)| segment(id.to_string(), label, format!("set-{key}-{id}"))).collect())
            .value(move || s.prefs.with(|p| p.choice(key)))
            .size(SegSize::Small)
            .on_change(move |id| set_value(w, key, id)),
    };
    let mut side = view().flex_shrink(1.0).min_w(px(0.0)).max_w(relative(1.0)).min_h(px(size::FIELD_H)).flex_row().items_center().gap_1p5().test_id(&format!("set-{key}-control"));
    if RESETTABLE.contains(&key) {
        let tip = copy::default_text(d);
        // The slot keeps its room; the button is there only while the value is not the default.
        side = side.child(view().w(px(size::BTN)).h(px(size::BTN)).child(dynamic(move || {
            if !changed() {
                return view();
            }
            view().tooltip(crate::kit::overlay::tip(tip.clone())).child(ibtn(Lucide::RotateCcw, "Reset to default", format!("reset-{key}")).no_tip().on_press(move || reset(w, key)))
        })));
    }
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        // Wrapped under the text, the control keeps the right edge it has beside it.
        .justify_end()
        .gap_x_5()
        .gap_y_2()
        .py(px(ROW_PY))
        .pl(px(if prefs::switch_parent(key).is_some() { INDENT } else { 0.0 }))
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .test_id(&format!("row-{key}"))
        .child(info)
        .child(side.child(control))
}

/// Why what was typed in number `key` was not taken.
fn not_a_number(key: &str, typed: &str) -> String {
    match prefs::range(key) {
        Some(r) => format!("“{typed}” is not a whole number from {} to {} — kept the value before.", r.start(), r.end()),
        None => format!("“{typed}” is not a whole number — kept the value before."),
    }
}

/// Under Allow devices: how many Devices are marked for agents, and where
/// that box is when none is. One line.
fn devices_for_agents(w: Ws) -> View {
    view().h(px(LINE_H)).mb_2().pl(px(INDENT)).child(dynamic(move || {
        let n = w.dev.list().with(|l| l.iter().filter(|d| d.agents).count());
        let t = match n {
            0 => "0 Devices marked for agents. Tick \"Agents may use this Device\" in each Device's Settings.".to_string(),
            1 => "1 Device marked for agents.".to_string(),
            n => format!("{n} Devices marked for agents."),
        };
        view().tooltip(tip_wrapped(t.clone())).child(note_line(t, NoteTone::Hint).test_id("set-mcpDevices-count"))
    }))
}

/// Under the ADB program: what is found now (the program, and the server
/// running: read from it, nothing run), on one line, and the server's buttons.
fn adb_block(w: Ws) -> View {
    let found = signal(String::new());
    let refresh: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
        w.root.run(|| {
            spawn(async move {
                let line = blocking(|| log_core::device::remote().adb_status_line(&log_core::device::AdbHost::Local)).await.unwrap_or_default();
                found.set(line);
            })
        });
    });
    refresh();
    view()
        .pb_2()
        .gap_1()
        .child(
            view().h(px(LINE_H)).tooltip(tip_wrapped(move || SharedString::from(found.get()))).child(
                mono(move || SharedString::from(found.get()))
                    .truncate()
                    .text_xs()
                    .line_height(px(LINE_H))
                    .text_color(theme().hint())
                    .test_id("set-adbProgram-found"),
            ),
        )
        .child(crate::devices::adb_server::controls(w, std::rc::Rc::new(|| log_core::device::AdbHost::Local), "set-adb", true, refresh))
}

/// A number with a step, on the kit's `spin_button`, its unit after it.
fn stepper_number(w: Ws, key: &'static str, label: &'static str, unit: &'static str) -> View {
    let s = w.set;
    let mut spin = spin_button(label, format!("set-{key}"), move || s.prefs.with(|p| p.number(key))).step(prefs::step(key).unwrap_or(1)).width(NUMBER_W);
    if let Some(r) = prefs::range(key) {
        spin = spin.range(r);
    }
    let spin = spin.on_change(move |n| {
        s.bad.update(|v| v.retain(|(k, _)| k != key));
        set_value(w, key, n.to_string());
    });
    view().flex_row().items_center().gap_1p5().child(spin).child(view().w(px(UNIT_W)).child(note_line(unit, NoteTone::Hint)))
}
