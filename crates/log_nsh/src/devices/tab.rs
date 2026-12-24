//! The Device tab: laid out like a log tab. Its Shell is the middle (where
//! a log tab has its log); the right dock (Files / Transfers) runs the full
//! height beside it; its own status bar (state, address, transfers, the
//! gear of Device Settings) replaces the Log Space's. No thin bar on top:
//! the Device's name is on its tab.
//!
//! Before it is connected, the middle shows where connecting is (each step,
//! a question the Device asks, a new host key, and Cancel), or Connect.
//! There is no Disconnect: closing the tab disconnects (`devices::tab_closed`).

use nsh_icon_lucide::Lucide;
use super::dock::dot_color;
use super::{Conn, DPanel, Retry, View as DView};
use log_core::device::{Device, Kind, ShellIn};
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use nsh_base::{Terminal, TerminalEvent, TerminalProps};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// Width of the Shell's right-click menu: fits "New Shell" with its padding, like no other menu.
const MENU_W: f32 = 180.0;
/// The status bar's connection dot, a notch bigger than `size::DOT` so its color reads at a glance.
const STATE_DOT: f32 = 8.0;

/// What the middle shows; it is made again only when this changes (the Terminal stays).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Missing,
    Unsupported,
    Settings,
    Off,
    Shell,
    /// A Device with no Shell (Serial, Telnet, Browser): what to read takes the whole tab.
    Reads,
}

pub fn center(w: Ws, name: String) -> View {
    let devs = w.dev;
    let n = name.clone();
    let mode = computed(move || {
        let Some(d) = devs.get(&n) else { return Mode::Missing };
        let (shows, conn, log) = devs.rt_with(&n, |rt| (rt.view, rt.conn, rt.log));
        if shows == DView::Settings {
            return Mode::Settings;
        }
        if !d.supported() {
            return Mode::Unsupported;
        }
        // Only SSH and ADB have a Shell (and Device Files): Serial, Telnet and Browser show what
        // to read in its place, and print their connecting steps and errors there.
        if !d.kind.has_shell() {
            return Mode::Reads;
        }
        // Connecting prints its steps and questions in the Shell, as `ssh` does in a terminal;
        // after a failure the Shell stays, with why and "Press Enter to try again".
        match conn {
            Conn::Off if !log => Mode::Off,
            _ => Mode::Shell,
        }
    });
    // ⌘⌥1 Files, ⌘⌥2 Transfers, ⌘⌥B hides or shows the dock, while this tab shows.
    for (key, f) in [("mod+alt+1", 1), ("mod+alt+2", 2), ("mod+alt+b", 3)] {
        let n = name.clone();
        on_key(key, move |_| {
            if super::shown(w).as_deref() != Some(n.as_str()) {
                return;
            }
            // Only a Device with Files has the dock.
            if !devs.get(&n).is_some_and(|d| d.kind.has_files()) {
                return;
            }
            // Hidden by a narrow window, ⌘⌥B shows the dock; it does not switch it off.
            let yields = w.dock_hidden.get().1;
            devs.update(&n, |rt| match f {
                1 => {
                    rt.dock = true;
                    rt.panel = DPanel::Files;
                }
                2 => {
                    rt.dock = true;
                    rt.panel = DPanel::Transfers;
                }
                _ => rt.dock = yields || !rt.dock,
            });
            if devs.rt_with(&n, |rt| rt.dock) {
                w.dock_front.set(Dock::Right);
            }
        });
    }
    // Files follows the Shell's folder.
    let n = name.clone();
    set_interval(std::time::Duration::from_millis(1500), move || super::sync_cwd(w, &n, false));
    let n = name.clone();
    let strip = super::forwards::strip(w, n.clone());
    view().flex_1().min_h(px(0.0)).bg(theme().background).test_id("device-tab").child(strip).child(view().flex_1().min_h(px(0.0)).child(dynamic(move || match mode.get() {
        Mode::Missing => view().flex_1().p_6().child(note(format!("{n} is not a saved Device any more."), NoteTone::Muted)),
        Mode::Settings => super::settings::form(w, n.clone()),
        Mode::Unsupported => unsupported(w, n.clone()),
        Mode::Off => off(w, n.clone()),
        Mode::Shell => shell(w, n.clone()),
        Mode::Reads => reads(w, n.clone()),
    })))
}

pub(super) fn centered(c: View) -> View {
    view().flex_1().items_center().justify_center().bg(theme().sidebar).child(c)
}

fn off(w: Ws, name: String) -> View {
    let error = w.dev.rt_with(&name, |rt| rt.error.clone());
    let kind = w.dev.get(&name).map(|d| d.kind).unwrap_or(Kind::Ssh);
    let n = name.clone();
    let mut c = dialog_card(size::DIALOG_MD)
        .child(dialog_title(format!("{name} · {}", kind.label())))
        .child(note(format!("Not connected. Files show once {name} is connected."), NoteTone::Muted));
    if !error.is_empty() {
        c = c.child(note(format!("Last try: {error}"), NoteTone::Error).test_id("dev-error"));
    }
    centered(c.child(view().flex_row().child(btn("Connect", "dev-connect").primary(true).on_press(move || super::connect(w, &n)))))
}

/// The steps of connecting to `name`, then its Sign-in Prompt or a host key
/// to trust, when it asks: where a Terminal Command waits for the Device to
/// run on. (The Device's own tab asks in its Shell: `super::term_input`.)
pub(crate) fn sign_in(w: Ws, name: String) -> View {
    let devs = w.dev;
    // Both read the Device's runtime state through a memo of just what they show: a write of
    // `w.dev.rt` that changes neither (a transfer chunk, a cwd tick, another Device) runs
    // neither of them, so what is typed into the question's field stays.
    let n = name.clone();
    let steps_of = computed(move || devs.rt.with(|m| m.get(&n).map(|r| (r.steps.clone(), r.ask.is_none() && r.host_key.is_none()))).unwrap_or_default());
    let steps = dynamic(move || {
        let (list, idle) = steps_of.get();
        let mut v = view().gap_1p5().test_id("dev-steps");
        let count = list.len();
        for (i, s) in list.into_iter().enumerate() {
            let last = i + 1 == count && idle;
            v = v.child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(if last { view().child(ui("…").text_color(theme().foreground)) } else { view().child(icon(Lucide::Check, size::ICON_SM).text_color(theme().ok_text())) })
                    .child(ui(s).text_xs().text_color(theme().foreground)),
            );
        }
        v
    });
    let n = name.clone();
    let asked = computed(move || devs.rt.with(|m| m.get(&n).map(|r| (r.host_key.clone(), r.ask.clone()))).unwrap_or_default());
    let n = name.clone();
    let ask = dynamic(move || {
        let (host_key, ask) = asked.get();
        let n2 = n.clone();
        if let Some(fp) = host_key {
            let (a, b) = (n.clone(), n.clone());
            return view()
                .gap_1p5()
                .test_id("dev-host-key")
                .child(ui(format!("First time on {n2}: is this its key?")).text_color(theme().foreground))
                .child(mono(fp).text_xs().text_color(theme().muted_foreground))
                .child(view().flex_row().gap_2().child(btn("Refuse", "dev-distrust").on_press(move || super::trust(w, &b, false))).child(btn("Trust", "dev-trust").primary(true).on_press(move || super::trust(w, &a, true))));
        }
        let Some(q) = ask else { return view() };
        let answer = devs.rt.with_untracked(|m| m.get(&n).map(|r| r.answer.clone()).unwrap_or_default());
        let answer = signal(answer);
        let (p0, shown) = q.prompts.first().cloned().unwrap_or_else(|| ("Answer".into(), true));
        let go = {
            let n = n.clone();
            move || {
                let v = answer.get_untracked();
                super::answer(w, &n, Some(vec![v]));
            }
        };
        let go2 = go.clone();
        // Typed into at once, wherever it is asked.
        let answer_field = element_ref();
        set_timeout(std::time::Duration::from_millis(30), move || answer_field.focus());
        view()
            .gap_1p5()
            .test_id("dev-ask")
            .child(ui(format!("{p0} (asked by {n2})")).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
            .child(note_line(q.title, NoteTone::Hint))
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(
                        field()
                            .flex_1()
                            .masked(!shown)
                            .placeholder(if shown { "6 digits" } else { "" })
                            .label(p0.clone())
                            .value(answer)
                            .on_change(move |s: &str| answer.set(s.to_string()))
                            .on_submit(move |_: &str| go())
                            .element_ref(&answer_field)
                            .test_id("dev-answer"),
                    )
                    .child(btn("Continue", "dev-answer-go").primary(true).on_press(go2)),
            )
            .child(note("Answers are never stored.", NoteTone::Hint))
    });
    view().gap_2p5().child(steps).child(ask)
}

/// What to read from a Device with no Shell and no Device Files: the port
/// (Serial), the Log Command (Telnet) or the tabs (Browser, `browser::tab`).
/// An ADB Device is not here: it has Device Files beside a Device Shell, as
/// SSH does (Logcat is the first row of its Files). The
/// part takes the whole tab: no Shell, no dock, no Transfers. Each type fills
/// it when it is built; until then it says what is there.
fn reads(w: Ws, name: String) -> View {
    let kind = w.dev.get(&name).map(|d| d.kind).unwrap_or(Kind::Serial);
    if kind == Kind::Browser {
        return super::browser::tab(w, name);
    }
    let n = name.clone();
    centered(
        dialog_card(size::DIALOG_MD)
            .test_id("dev-reads")
            .child(dialog_title(format!("{name} · {}", kind.label())))
            .child(view().flex_row().child(btn("Settings", "dev-open-settings").long_tip("What to read is chosen here: the tab has no Shell and no Files.").on_press(move || w.dev.update(&n, |rt| rt.view = DView::Settings)))),
    )
}

fn unsupported(w: Ws, name: String) -> View {
    let kind = w.dev.get(&name).map(|d| d.kind).unwrap_or(Kind::Ssh);
    let what = match kind {
        Kind::Adb => "Reading logcat and files over ADB",
        Kind::Serial => "Reading a serial port",
        Kind::Telnet => "Signing in over Telnet and running its Log command",
        Kind::Browser => "Reading the Console of a browser's tabs",
        Kind::Ssh => "",
    };
    let n = name.clone();
    centered(
        dialog_card(size::DIALOG_MD)
            .test_id("dev-unsupported")
            .child(dialog_title(format!("{name} · {}", kind.label())))
            .child(note(format!("{what} is not built yet. This Device is saved: its Settings can be edited."), NoteTone::Muted))
            .child(view().flex_row().child(btn("Settings", "dev-open-settings").on_press(move || w.dev.update(&n, |rt| rt.view = DView::Settings)))),
    )
}

/// The Shell: a terminal on the Device's login shell. Right-click: Clear, New Shell.
fn shell(w: Ws, name: String) -> View {
    let devs = w.dev;
    let n = name.clone();
    let lost = when(move || devs.rt_with(&n, |rt| rt.conn) == Conn::Lost, {
        let n = name.clone();
        move || {
            let asks = devs.get(&n).is_some_and(|d| d.asks);
            let n2 = n.clone();
            // The text is a leaf binding: the banner is built once (this body is untracked), and
            // the retry count and the time go on changing while it shows.
            let what = {
                let n = n.clone();
                move || {
                    SharedString::from(devs.rt_with(&n, |rt| match rt.retry {
                        _ if asks => format!("Connection lost at {} — {n} asks questions when signing in, so it waits for you.", rt.lost_at),
                        Retry::Stopped => format!("Connection lost at {} — could not reconnect, so it stopped trying. Files shows what was there then.", rt.lost_at),
                        Retry::Waiting | Retry::Trying => format!("Connection lost at {} — retrying ({}). Files shows what was there then.", rt.lost_at, rt.retries + 1),
                    }))
                }
            };
            let retry = btn("Retry now", "dev-retry").on_press(move || super::connect(w, &n2));
            message_bar(MessageIntent::Warning, what, "dev-lost", vec![retry]).mx_3p5().my_2()
        }
    });
    let tref = component_ref::<Terminal>();
    super::attach_term(&name, tref);
    let (n1, n2) = (name.clone(), name.clone());
    // The cursor in the palette's text color: the theme's would follow a dark appearance onto this light page.
    let cursor = nsh_core::element::Style::from(nsh_core::element::StyleRefinement::default().bg(theme().foreground.opacity(0x99 as f32 / 255.0)));
    let term = Terminal::element(TerminalProps {
        font_family: Some(mono_stack()).into(),
        font_size: Points(font::TEXT_XS).into(),
        cursor_style: cursor.into(),
        ..Default::default()
    })
        .component_ref(&tref)
        .on_event(move |e: &TerminalEvent| match e {
            TerminalEvent::Data(s) => super::term_input(w, &n1, s),
            TerminalEvent::Resize(c, r) => super::shell_input(&n1, ShellIn::Resize(*c, *r)),
            _ => {}
        });
    let menu_at = signal((0.0f32, 0.0f32));
    let n3 = name.clone();
    let menu = when(move || devs.rt_with(&n3, |rt| rt.shell_menu), {
        let n = name.clone();
        move || {
            let (x, y) = menu_at.get();
            let item = |label: &'static str, id: &'static str, go: Box<dyn Fn()>| list_row(id).on_press(move || go()).child(ui(label).text_color(theme().foreground));
            let (a, b, c) = (n.clone(), n.clone(), n.clone());
            view()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .on_press(move || devs.update(&c, |rt| rt.shell_menu = false))
                .child(
                    popover_card(MENU_W)
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .test_id("dev-shell-menu")
                        .child(item("Copy all", "dev-shell-copy", Box::new(move || {
                            let _ = set_clipboard_text(super::shell_text(&a));
                            devs.update(&a, |rt| rt.shell_menu = false);
                        })))
                        .child(item("Clear", "dev-shell-clear", Box::new(move || {
                            super::clear_shell(&b);
                            devs.update(&b, |rt| rt.shell_menu = false);
                        })))
                        .child(item("New Shell", "dev-shell-new", Box::new({
                            let n = n.clone();
                            move || {
                                devs.update(&n, |rt| rt.shell_menu = false);
                                // Not connected: that comes first, as with Enter.
                                if devs.rt_with(&n, |rt| rt.conn) == Conn::On { super::start_shell(w, &n) } else { super::shell_again(w, &n) }
                            }
                        }))),
                )
        }
    });
    // The banner lies over the Shell's top, not above it: the Shell keeps its
    // rows (and the remote shell is not resized) when the connection drops
    // and comes back (ticket 23, row 1).
    view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .relative()
                .px_2p5()
                .py_1p5()
                .label("Shell — right-click: Copy all, Clear, New Shell")
                .test_id("dev-shell")
                .on_context_menu(move |e: &ContextMenuEvent| {
                    let p = e.position;
                    menu_at.set((p.x.0, p.y.0));
                    devs.update(&n2, |rt| rt.shell_menu = true);
                })
                .child(term.flex_1())
                .child(menu),
        )
        .child(view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).child(lost))
        .child(super::paste_ask(w, &name))
}

/// The address the status bar shows. An ADB Device that is any USB device (or any emulator) names
/// the phone it reached once connected: `adb · Any USB · Pixel 7 (R58N123ABC)`.
pub fn address_with_phone(d: &Device, conn: Conn) -> String {
    let phone = match (d.adb_any, conn) {
        (Some(any), Conn::On) => log_core::device::remote().adb_info(d).and_then(|i| i.phone).map(|p| (any, p)),
        _ => None,
    };
    match phone {
        Some((any, p)) => {
            let on = d.adb_server.on_words().map(|o| format!(" {o}")).unwrap_or_default();
            format!("adb · {} · {p}{on}", any.short_label())
        }
        None => d.address(),
    }
}

/// The Device tab's status bar: the dock icons, then ● state and address,
/// (it gives way by the bar's own width, ADR-0050: under `Medium` the address
/// is hidden, at `Tight` the state is in short words (no latency) and the chip is an icon and a count;
/// while the note has a button the state is its dot)
/// the gear of Device Settings; at the far end the transfers chip and (while the right
/// dock is hidden) the button that shows it. Connect and Cancel are in the
/// middle of the tab; closing the tab disconnects.
pub fn status_bar(w: Ws, name: String, toast: AnyElement) -> View {
    let Ws { left, dev: devs, .. } = w;
    let width = BarWidth::new(w.toast_has_button());
    // In the order they give way; what stays at every tier: the docks, the state and the gear.
    let no_addr = width.below(BarTier::Medium);
    let tight = width.below(BarTier::Narrow);
    let noted = width.noted();
    // The bar reads the Device's runtime state through memos of what it shows: a transfer chunk,
    // a cwd tick or another Device's write runs neither of its two regions.
    let n = name.clone();
    let linked = computed(move || devs.rt_with(&n, |rt| (rt.conn, rt.latency, rt.retry)));
    let n = name.clone();
    let state = dynamic(move || {
        let Some(d) = devs.get(&n) else { return view() };
        let (conn, latency, retry) = linked.get();
        let (t, c) = match (d.supported(), conn) {
            (false, _) => (format!("{} · not built yet", d.kind.label()), theme().hint()),
            (_, Conn::On) => (latency.map_or("Connected".to_string(), |l| format!("Connected · {l} ms")), theme().ok_text()),
            (_, Conn::Lost) => (super::lost_words(&d, retry), theme().warn_text()),
            (_, Conn::Connecting) => ("Connecting…".to_string(), theme().hint()),
            (_, Conn::Off) => ("Not connected".to_string(), theme().hint()),
        };
        // At `Tight` in short words, and while the note has a button the dot alone: the label and the
        // tooltip still say all of it.
        let brief = match (d.supported(), conn) {
            _ if !tight.get() => None,
            (false, _) => Some("Not built yet"),
            (_, Conn::On) => latency.map(|_| "Connected"),
            (_, Conn::Lost) => Some("Connection lost"),
            _ => None,
        };
        let mut v = view().flex_row().items_center().gap_2().min_w(px(0.0)).flex_shrink(1.0);
        if noted.get() {
            v = v.child(
                view()
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .w(px(size::BADGE_H))
                    .h(px(size::BADGE_H))
                    .child(dot(dot_color(conn), STATE_DOT))
                    .label(t.clone())
                    .tooltip(crate::kit::overlay::tip(t))
                    .test_id("dev-state"),
            );
        } else {
            let mut said = view().flex_none().child(ui(brief.map_or_else(|| t.clone(), str::to_string)).text_xs().text_color(c).label(t.clone()).test_id("dev-state"));
            if brief.is_some() {
                said = said.tooltip(crate::kit::overlay::tip(t));
            }
            v = v.child(dot(dot_color(conn), STATE_DOT)).child(said);
        }
        // Cut with "…" while it shows.
        if !no_addr.get() {
            v = v.child(mono(address_with_phone(&d, conn)).text_xs().min_w(px(0.0)).flex_shrink(1.0).truncate().text_color(theme().faint()).label("Address and user of this Device").test_id("dev-addr"));
        }
        v
    });
    let n = name.clone();
    let shape = computed(move || devs.rt_with(&n, |rt| (rt.view, rt.running(), rt.dock, rt.panel)));
    // The gear stands right after the Device it is about, not alone at the far end.
    let n = name.clone();
    let gear = dynamic(move || {
        let Some(d) = devs.get(&n) else { return view() };
        let settings = shape.get().0 == DView::Settings;
        let n = n.clone();
        let said = if !settings {
            "Settings of this Device"
        } else if d.kind.has_shell() {
            "Back to the Shell and Files"
        } else {
            "Back to what is read"
        };
        view().flex_none().child(
            dock_btn(Lucide::Settings, said, "dev-gear", settings).on_press(move || devs.update(&n, |rt| rt.view = if rt.view == DView::Settings { DView::Shell } else { DView::Settings })),
        )
    });
    let n = name.clone();
    let right = dynamic(move || {
        let Some(d) = devs.get(&n) else { return view() };
        let (vw, running, dock_on, panel) = shape.get();
        let settings = vw == DView::Settings;
        let mut v = view().flex_row().items_center().gap_1p5();
        // Uploads do not take over the dock: this chip says they run, and opens Transfers.
        let yields = w.dock_hidden.get().1;
        let transfers_shown = dock_on && !yields && panel == DPanel::Transfers && !settings && d.supported() && d.kind.has_files();
        if running > 0 && !transfers_shown {
            let n2 = n.clone();
            let said = format!("↑↓ {}", plural(running, "transfer"));
            let compact = tight.get();
            let mut chip = btn(if compact { running.to_string() } else { said.clone() }, "dev-xchip").tone(BtnTone::Accent).size(BtnSize::Xs).name("Show Transfers");
            if compact {
                chip = chip.icon(Lucide::ArrowDownUp).tip(said);
            }
            v = v.child(chip.on_press(move || {
                devs.update(&n2, |rt| {
                    rt.dock = true;
                    rt.panel = DPanel::Transfers;
                    rt.view = DView::Shell;
                });
                w.dock_front.set(Dock::Right);
            }));
        }
        // In the corner where the dock's own hide button sits while it shows.
        if (!dock_on || yields) && !settings && d.supported() && d.kind.has_files() {
            let n4 = n.clone();
            v = v.child(dock_btn(Lucide::PanelRight, format!("Show the right dock: Files, Transfers  {}", crate::kit::key_label("mod+alt+b")), "dev-show-dock", false).on_press(move || {
                devs.update(&n4, |rt| rt.dock = true);
                w.dock_front.set(Dock::Right);
            }));
        }
        v
    });
    let panels = [LeftPanel::Spaces, LeftPanel::Devices, LeftPanel::Commands];
    view().flex_none().child(status_frame("statusbar-device", left, panels, move || w.dock_hidden.get().0, width, Some(view().child(state).child(gear)), toast, Some(view().child(right))))
}
