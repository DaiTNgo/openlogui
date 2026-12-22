//! One setting's row: name, where it applies, help, reset, and its control.

use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use nsh_base::theme;
use crate::settings::prefs::{Def, Kind};
use crate::ws::*;
use log_core::keymap::Command;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::{AccessibilityRole, AccessibilityState, Checked, EllipsizeMode};
use super::*;

// Heights kept whatever a row says, so nothing moves (ticket 11).
/// A line of small text: help, a count, a status.
const LINE_H: f32 = 16.0; // token-ok: the line of `text_xs`
/// A row's name line, and its help: two lines, never more.
const NAME_H: f32 = 20.0; // token-ok: the line of `text_sm`
const HELP_H: f32 = 2.0 * LINE_H;
/// The MCP Server's block, the same Off, Running and Failed.
const SERVER_H: f32 = 36.0; // token-ok: an `action_btn` and its room
/// The step a row under another switch is set in by.
const INDENT: f32 = 20.0; // token-ok: one step of the permission chain

/// The setting whose switch has to be on for `key`'s control to work: the
/// switch above it in the chain, and the MCP Server for its Port.
fn needs(key: &str) -> Option<&'static str> {
    if key == prefs::MCP_PORT { Some(prefs::MCP_SERVER) } else { prefs::switch_parent(key) }
}

/// A setting's row, and what hangs under it.
pub(crate) fn row(w: Ws, d: &'static Def, place: &'static str) -> View {
    match d.key {
        prefs::MCP_SERVER => view().child(line(w, d, place)).child(server_block(w)),
        prefs::MCP_DEVICES => view().child(line(w, d, place)).child(devices_for_agents(w)),
        prefs::ADB_PROGRAM => view().child(line(w, d, place)).child(adb_block(w)),
        _ => line(w, d, place),
    }
}

fn line(w: Ws, d: &'static Def, place: &'static str) -> View {
    let s = w.set;
    let key = d.key;
    let changed = move || s.prefs.with(|p| p.is_changed(key));
    // Its parent switch is off: dimmed, and it takes no press.
    let blocked = move || needs(key).is_some_and(|parent| !s.prefs.with(|p| p.switch(parent)));
    let dim = move || if blocked() { alpha::DISABLED } else { 1.0_f32 };
    let bad = move || s.bad.with(|v| v.iter().find(|(k, _)| k == key).map(|(_, t)| t.clone()));
    // A number that was not one is said in place of the help, on one line
    // laid over it: the help keeps its room, so nothing moves (ticket 22).
    let help = view()
        .relative()
        .mt_1()
        .h(px(HELP_H))
        .pl(px(UNDER_NAME))
        .child(
            view().h(px(HELP_H)).overflow_hidden().tooltip(tip_wrapped(d.help)).opacity(move || if bad().is_some() { 0.0_f32 } else { 1.0 }).child(
                ui(d.help)
                    .whitespace_normal()
                    .text_xs()
                    .line_height(px(LINE_H))
                    .number_of_lines(2u32)
                    .text_overflow(EllipsizeMode::Tail)
                    .text_color(theme().hint())
                    .test_id(&format!("set-{key}-help")),
            ),
        )
        .child(dynamic(move || match bad() {
            Some(t) => view()
                .absolute()
                .top(px(0.0))
                .left(px(UNDER_NAME))
                .right(px(0.0))
                .child(ui(match prefs::range(key) {
                    Some(r) => format!("“{t}” is not a whole number from {} to {} — kept the value before.", r.start(), r.end()),
                    None => format!("“{t}” is not a whole number — kept the value before."),
                }).truncate().text_xs().text_color(theme().destructive).test_id(&format!("set-{key}-error"))),
            None => view(),
        }));
    let info = view()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .h(px(NAME_H))
                .flex_row()
                .items_center()
                .gap(px(DOT_GAP))
                .child(dot(theme().primary, CHANGED_DOT).opacity(move || if changed() { 1.0_f32 } else { 0.0 }))
                .child(ui(d.label).text_sm().font_weight(FontWeight::MEDIUM).opacity(dim).test_id(&format!("set-{key}-name")))
                .child(mono(place).text_xs().text_color(theme().ghost())),
        )
        .child(help);
    let control: View = match d.kind {
        Kind::Switch(_) => {
            let on = move || s.prefs.with(|p| p.switch(key));
            let lbl = d.label;
            let flip = press_of(move || {
                if !blocked() {
                    set_value(w, key, (!on()).to_string())
                }
            });
            view()
                .cursor(move || if blocked() { Cursor::Default } else { Cursor::Pointer })
                .opacity(dim)
                .label(d.label)
                .role(AccessibilityRole::Switch)
                .accessibility_state(move || AccessibilityState { checked: Some(if on() { Checked::True } else { Checked::False }), ..AccessibilityState::default() })
                // `accessibility_state` keeps `disabled` from here, not its own.
                .disabled(blocked)
                .test_id(&format!("set-{key}"))
                .on_press(run_of(&flip))
                .child(dynamic(move || switch_in_row(on(), lbl, &flip).w(px(SWITCH_W)).h(px(SWITCH_H))))
        }
        // The adb server port while an environment variable decides it: shown, greyed, and said.
        Kind::Number { .. } if key == prefs::ADB_PORT && log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).is_some() => {
            let var = log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).unwrap_or_default();
            let port = log_core::adb::AdbServer::local(None).port();
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .opacity(alpha::DISABLED)
                .label(format!("{}, set by {var}", d.label))
                .accessibility_state(AccessibilityState { disabled: true, ..AccessibilityState::default() })
                .child(mono(port.to_string()).text_xs().text_color(theme().fg_2()).test_id(&format!("set-{key}-value")))
                .child(ui(format!("Set by {var}")).text_xs().text_color(theme().hint()).test_id(&format!("set-{key}-env")))
        }
        // A number with a step (the Data Font size) is a `NumberInput`.
        Kind::Number { unit, .. } if prefs::step(key).is_some() => stepper_number(w, key, d.label, unit),
        Kind::Number { unit, .. } => {
            let typed = signal(prefs::shown(key, s.prefs.get_untracked().number(key)));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(prefs::shown(key, s.prefs.with(|p| p.number(key)))));
            let line = view().flex_row().items_center().gap_1p5().opacity(dim);
            line.child(
                    input()
                        .disabled(blocked)
                        .w(px(NUMBER_W))
                        .h(px(size::ROW_H))
                        .px_2()
                        .rounded_md()
                        .border_1()
                        .border_color(move || if s.bad.with(|v| v.iter().any(|(k, _)| k == key)) { theme().error_edge() } else { theme().border })
                        .font_family(crate::kit::mono_family())
                        .text_xs()
                        .label(d.label)
                        .value(typed)
                        .on_change(move |t: &str| typed.set(t.to_string()))
                        .on_submit(move |t: &str| commit_number(w, key, t, typed))
                        .on_blur(move || commit_number(w, key, &typed.get_untracked(), typed))
                        .test_id(&format!("set-{key}-input")),
                )
                .child(ui(unit).w(px(UNIT_W)).text_xs().text_color(theme().hint()))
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
            view().flex_row().items_center().gap_1p5().child(
                input()
                    .w(px(NUMBER_W * 2.0))
                    .h(px(size::ROW_H))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme().border)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(d.label)
                    .placeholder(default)
                    .value(typed)
                    .on_change(move |t: &str| typed.set(t.to_string()))
                    .on_submit(move |t: &str| commit(t))
                    .on_blur(move || commit(&typed.get_untracked()))
                    .test_id(&format!("set-{key}-input")),
            )
        }
        Kind::Folder { default } => view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                mono(move || {
                    let v = s.prefs.with(|p| p.choice(key));
                    SharedString::from(if v.is_empty() { default.to_string() } else { v })
                })
                .w(px(NUMBER_W * 2.0))
                .truncate()
                .text_xs()
                .text_color(theme().fg_2())
                .test_id(&format!("set-{key}-path")),
            )
            .child(crate::devices::tab::button("Choose…", &format!("set-{key}-choose"), false, move || {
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
            view().flex_row().items_center().gap_1p5().child(
                input()
                    .w(px(NUMBER_W * 2.0))
                    .h(px(size::ROW_H))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme().border)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(d.label)
                    .placeholder(default)
                    .value(typed)
                    .on_change(move |t: &str| typed.set(t.to_string()))
                    .on_submit(move |t: &str| commit(t))
                    .on_blur(move || commit(&typed.get_untracked()))
                    .test_id(&format!("set-{key}-input")),
            )
        }
        Kind::Path { default } => view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                mono(move || {
                    let v = s.prefs.with(|p| p.choice(key));
                    SharedString::from(if v.is_empty() { default.to_string() } else { v })
                })
                .w(px(NUMBER_W * 2.0))
                .truncate()
                .text_xs()
                .text_color(theme().fg_2())
                .test_id(&format!("set-{key}-path")),
            )
            .child(crate::devices::tab::button("Choose…", &format!("set-{key}-choose"), false, move || {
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
        Kind::Choice { opts, .. } => segments(
            "Choice",
            SegSize::Small,
            opts.iter()
                .map(|&(id, label)| Seg::live(label, format!("set-{key}-{id}"), move || s.prefs.with(|p| p.choice(key) == id), move || set_value(w, key, id.to_string())))
                .collect(),
        ),
    };
    let tip = prefs::default_text(d);
    view()
        .flex_row()
        .items_center()
        .gap_5()
        .py(px(ROW_PY))
        .pl(px(if prefs::switch_parent(key).is_some() { INDENT } else { 0.0 }))
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .test_id(&format!("row-{key}"))
        .child(info)
        .child(
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
                        .opacity(move || if changed() { 1.0_f32 } else { 0.0 })
                        .label("Reset to default")
                        .tooltip(crate::kit::overlay::tip(tip))
                        .test_id(&format!("reset-{key}"))
                        .on_press(move || {
                            if changed() {
                                reset(w, key)
                            }
                        })
                        .child(ui("↺").text_sm().text_color(theme().muted_foreground)),
                )
                .child(control),
        )
}

/// Under Allow devices: how many Devices are marked for agents, and where
/// that box is when none is. One line.
fn devices_for_agents(w: Ws) -> View {
    view().h(px(LINE_H)).mb_2().pl(px(INDENT + UNDER_NAME)).child(dynamic(move || {
        let n = w.dev.list.with(|l| l.iter().filter(|d| d.agents).count());
        let t = match n {
            0 => "0 Devices marked for agents. Tick \"Agents may use this Device\" in each Device's Settings.".to_string(),
            1 => "1 Device marked for agents.".to_string(),
            n => format!("{n} Devices marked for agents."),
        };
        view().tooltip(tip_wrapped(t.clone())).child(ui(t).truncate().text_xs().line_height(px(LINE_H)).text_color(theme().hint()).test_id("set-mcpDevices-count"))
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
        .pl(px(UNDER_NAME))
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

/// The page puts nothing under the Agents rows: the MCP Server's block is
/// under its own row ([`row`]). Kept while `page.rs` still calls it.
pub(crate) fn mcp_server(_w: Ws) -> View {
    view()
}

/// Under the MCP Server row: its address while it runs, with a button that
/// copies the config an agent needs (the token goes to the clipboard only,
/// never on the page); why it could not start; or, when it is off, a hint.
fn server_block(w: Ws) -> View {
    view().h(px(SERVER_H)).justify_center().pl(px(UNDER_NAME)).test_id("mcp-server").child(dynamic(move || server_state(w)))
}

fn server_state(w: Ws) -> View {
    use crate::mcp::status::{self, Status};
    let note = |t: String, color: AdaptiveColor, id: &str| view().tooltip(tip_wrapped(t.clone())).child(ui(t).truncate().text_xs().line_height(px(LINE_H)).text_color(color).test_id(id));
    match status::status(w) {
        Status::Off => note("The MCP Server is off. Turn it on to see its address and copy the config for your agent.".to_string(), theme().hint(), "mcp-server-off"),
        Status::Failed(why) => note(format!("The MCP Server is not running: {why}"), theme().warn_text(), "mcp-server-failed"),
        Status::Running { port } => view()
            .flex_row()
            .items_center()
            .gap_5()
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(ui("Server:").text_sm().font_weight(FontWeight::MEDIUM))
                    .child(mono(format!("http://127.0.0.1:{port}/mcp")).truncate().selectable(true).text_xs().test_id("mcp-server-url")),
            )
            .child(action_btn("Copy connection config", "mcp-copy-config", false, move || {
                if let Some(config) = status::connect_config(w) {
                    let _ = set_clipboard_text(config);
                    w.say("Copied the MCP connection config (with its token)".to_string());
                }
            })),
    }
}

/// A number field was left or Enter pressed: a whole number applies; anything else is kept out and said.
/// A number with a step on nsh-base's `NumberInput`: − field +, Up/Down/PageUp/PageDown, a value held to the range on Enter or blur. The look is the app's (the − / + are the slots, the field is `input_style`).
/// Gaps in `NumberInput` 0.10.1: it has no wheel stepping, so the row keeps the app's `on_wheel`; it holds a typed number to the range instead of marking it wrong, so a stepper number never shows the error edge.
fn stepper_number(w: Ws, key: &'static str, label: &'static str, unit: &'static str) -> View {
    let s = w.set;
    let by = prefs::step(key).unwrap_or(1);
    let range = prefs::range(key);
    let bump_range = range.clone();
    let bump = move |up: bool| {
        let now = s.prefs.get_untracked().number(key);
        let next = if up { now.saturating_add(by) } else { now.saturating_sub(by) };
        let next = bump_range.as_ref().map_or(next, |r| next.clamp(*r.start(), *r.end()));
        if next != now {
            s.bad.update(|v| v.retain(|(k, _)| k != key));
            set_value(w, key, next.to_string());
        }
    };
    let at_limit = move |up: bool| {
        let now = s.prefs.with(|p| p.number(key));
        prefs::range(key).is_some_and(|r| if up { now >= *r.end() } else { now <= *r.start() })
    };
    // The button itself is NumberInput's (it steps and is disabled at a limit); this is what is drawn in it.
    let face = move |up: bool| {
        box_btn(size::BTN_SM, size::BTN_SM)
            .rounded_md()
            .opacity(move || if at_limit(up) { alpha::DISABLED } else { 1.0 })
            .hover_bg()
            .test_id(&format!("set-{key}-{}", if up { "plus" } else { "minus" }))
            .child(ui(if up { "+" } else { "−" }).text_xs().text_color(theme().fg_2()))
    };
    let mut field = nsh_base::number_input()
        .value(move || Some(s.prefs.with(|p| p.number(key)) as f64))
        .step(by as f64)
        .accessibility_label(label)
        .decrement_button(face(false))
        .increment_button(face(true))
        .input_style(|st| {
            st.w(px(NUMBER_W))
                .h(px(size::ROW_H))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .font_family(crate::kit::mono_family())
                .text_xs()
        })
        // Typing reports numbers on the way (`1` on the way to `16`); only one in range is a value (Enter or blur holds the rest to it).
        .on_change(move |v: &Option<f64>| {
            let Some(n) = v.filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u64) else { return };
            if range.as_ref().is_none_or(|r| r.contains(&n)) && n != s.prefs.get_untracked().number(key) {
                s.bad.update(|v| v.retain(|(k, _)| k != key));
                set_value(w, key, n.to_string());
            }
        });
    if let Some(r) = prefs::range(key) {
        field = field.min(*r.start() as f64).max(*r.end() as f64);
    }
    // A notch of a mouse wheel is a step; a touchpad adds up to one every WHEEL_STEP points.
    let rest = signal(0.0_f32);
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .on_wheel(move |e: &nsh_core::WheelEvent| {
            let y = e.delta.points(Points(WHEEL_STEP)).y.0;
            let mut acc = rest.get_untracked() + y;
            // Up (negative) is more, as a spin box's.
            while acc <= -WHEEL_STEP {
                bump(true);
                acc += WHEEL_STEP;
            }
            while acc >= WHEEL_STEP {
                bump(false);
                acc -= WHEEL_STEP;
            }
            rest.set(acc);
        })
        .child(field.test_id(&format!("set-{key}-input")))
        .child(ui(unit).w(px(UNIT_W)).text_xs().text_color(theme().hint()))
}
