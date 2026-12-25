//! The Device tab: laid out like a log tab. Its Shell is the middle (where
//! a log tab has its log); the right dock (Files / Transfers) runs the full
//! height beside it; its own status bar ([`super::status_bar`]) replaces the
//! Log Space's. No thin bar on top:
//! the Device's name is on its tab.
//!
//! Before it is connected, the middle shows where connecting is (each step,
//! a question the Device asks, a new host key, and Cancel), or Connect.
//! Closing the tab disconnects (`devices::tab_closed`), and so does the menu of the status bar's state.

use nsh_icon_lucide::Lucide;
use super::{Conn, DPanel, Retry, SHELL_LINES, View as DView};
use log_core::device::{Kind, ShellIn};
use crate::kit::key_label;
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use nsh_base::{ContextMenuEvents, Terminal, TerminalEvent, TerminalProps, context_menu};
use crate::kit::ansi::ProgramModes;
use crate::kit::overlay::{menu_list, menu_popup_style, menu_row, menu_sep};
use log_core::files::picker::Platform;
use log_core::keymap::TerminalPlace;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// Width of the Shell's right-click menu: fits "Paste" with "Ctrl+Shift+V", like no other menu.
const MENU_W: f32 = 180.0;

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
    // Over Device Settings too: the Shell runs on behind it.
    let ending = super::ending_ask(w, &n);
    view().flex_1().min_h(px(0.0)).bg(theme().background).test_id("device-tab").child(view().flex_1().min_h(px(0.0)).child(dynamic(move || match mode.get() {
        Mode::Missing => view().flex_1().p_6().child(note(format!("{n} is not a saved Device any more."), NoteTone::Muted)),
        Mode::Settings => super::settings::form(w, n.clone()),
        Mode::Unsupported => unsupported(w, n.clone()),
        Mode::Off => off(w, n.clone()),
        Mode::Shell => shell(w, n.clone()),
        Mode::Reads => reads(w, n.clone()),
    }))).child(ending)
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

/// The Shell: a terminal on the Device's login shell. Right-click: Copy, Paste, Copy all, Clear, New Shell.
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
    // The emulator of the Terminal below keeps it; Paste and the wheel ask it.
    let mode = ProgramModes::default();
    provide_context(mode.clone());
    let modes_for_wheel = mode.clone();
    let tref = component_ref::<Terminal>();
    super::attach_term(&name, tref);
    let (n1, n2) = (name.clone(), name.clone());
    // The cursor in the palette's text color: the theme's would follow a dark appearance onto this light page.
    let cursor = nsh_core::element::Style::from(nsh_core::element::StyleRefinement::default().bg(theme().foreground.opacity(0x99 as f32 / 255.0)));
    let term = Terminal::element(TerminalProps {
        font_family: Some(mono_stack()).into(),
        font_size: Points(font::TEXT_XS).into(),
        cursor_style: cursor.into(),
        scrollback: SHELL_LINES.into(),
        ..Default::default()
    })
        .component_ref(&tref)
        .on_event(move |e: &TerminalEvent| match e {
            TerminalEvent::Data(s) => super::term_input(w, &n1, s),
            TerminalEvent::Resize(c, r) => super::shell_input(&n1, ShellIn::Resize(*c, *r)),
            _ => {}
        });
    // The selected text as a copy gives it, and what it was as the menu opened: a press may let go of the first.
    let (selected, to_copy) = (signal(String::new()), signal(String::new()));
    let can_paste = signal(false);
    let (n3, n4, n5, n6, n7, n9) = (name.clone(), name.clone(), name.clone(), name.clone(), name.clone(), name.clone());
    let opened = move || {
        to_copy.set(selected.get_untracked());
        can_paste.set(false);
        w.root.run(|| {
            let has = clipboard_has_text();
            spawn(async move {
                let has = has.await;
                // The tab may be closed by now, and the signal with it.
                can_paste.try_set(has);
            });
        });
        devs.update(&n2, |rt| rt.shell_menu = true);
    };
    let items = move || {
        let (a, b, c, d, e) = (n3.clone(), n3.clone(), n3.clone(), n3.clone(), n3.clone());
        let mode = mode.clone();
        // The Terminal's own keys: they are no Commands, so the Keymap has none for them.
        let (copy, paste) = if Platform::current() == Platform::MacOs { ("mod+c", "mod+v") } else { ("ctrl+shift+c", "ctrl+shift+v") };
        let copy = menu_row("Copy", key_label(copy), false, false, "dev-shell-copy-text", move || {
            let _ = set_clipboard_text(to_copy.get_untracked());
        });
        let paste = menu_row("Paste", key_label(paste), false, false, "dev-shell-paste", move || super::paste_clipboard(w, &a, &mode));
        let copy_all = menu_row("Copy all", "", false, false, "dev-shell-copy", move || {
            let _ = set_clipboard_text(super::shell_text(&c));
        });
        menu_list("dev-shell-menu")
            .child(copy.disabled(move || to_copy.with(|t| t.is_empty())))
            .child(paste.disabled(move || !can_paste.get() || devs.rt_with(&b, |rt| rt.conn != Conn::On || rt.shell_ended)))
            .child(copy_all)
            .child(menu_sep())
            .child(menu_row("Clear", "", false, false, "dev-shell-clear", move || super::clear_shell(w, &d)))
            .child(menu_row("New Shell", "", false, false, "dev-shell-new", move || super::end_shell(w, &e, super::End::NewShell, super::EndFrom::Shell)))
    };
    let at = element_ref();
    w.palette.watch_terminal(at, TerminalPlace::Tab);
    let (wheel, wheel_modes, n8) = (super::wheel::WheelKeys::default(), modes_for_wheel, name.clone());
    let area = view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .px_2p5()
        .py_1p5()
        .label("Shell — right-click: Copy, Paste, Copy all, Clear, New Shell")
        .test_id("dev-shell")
        // Where New Shell asks, when a command runs.
        .on_context_menu(move |e: &ContextMenuEvent| devs.update(&n9, |rt| rt.shell_menu_at = (e.page_position.x.0, e.page_position.y.0)))
        // Around the Terminal's list it only listens: where that can scroll, it does.
        .on_wheel(move |e: &nsh_core::WheelEvent| {
            if let Some(keys) = wheel.keys(&wheel_modes, e) {
                super::send_text(w, &n8, &keys);
            }
        })
        // Around the Terminal alone: the menu's rows are not its keys.
        .child(view().element_ref(&at).flex_1().min_h(px(0.0)).child(term.flex_1()));
    let menu = context_menu()
        .open(move || Some(devs.rt_with(&n4, |rt| rt.shell_menu)))
        .on_open_change(move |e: &ContextMenuEvents| {
            match e {
                ContextMenuEvents::OpenChange(true, _) => opened(),
                ContextMenuEvents::OpenChange(false, _) => devs.update(&n5, |rt| rt.shell_menu = false),
                _ => {}
            }
        })
        .popup_style(menu_popup_style(MENU_W))
        .trigger(area)
        .child(dynamic(move || untracked(|| items())))
        .flex_1()
        .min_h(px(0.0));
    // The app's own Esc (`lib.rs`) and the Terminal's would hear the key before the menu.
    let escape = when(move || devs.rt_with(&n6, |rt| rt.shell_menu), move || {
        let n = n7.clone();
        on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| devs.update(&n, |rt| rt.shell_menu = false));
        view().absolute()
    });
    // The banner lies over the Shell's top, not above it: the Shell keeps its
    // rows (and the remote shell is not resized) when the connection drops
    // and comes back (ticket 23, row 1).
    view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        // Selectable around the Terminal, whose rows select by themselves: the outermost area tells its
        // selection, and only a menu inside it comes before the system's edit menu on a right click.
        .child(view().flex_1().min_h(px(0.0)).selectable(true).on_text_selection_change(move |e: &TextSelectionEvent| selected.set(e.text.to_string())).child(menu))
        .child(escape)
        .child(view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).child(lost))
        .child(super::paste_ask(w, &name))
}
