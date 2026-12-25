//! The Terminal button and the floating Log Terminal panel of a Terminal Log
//! Space (openspec change `terminal-log-space`, decisions D2–D4, as changed
//! 2026-12-19: the user types straight into the shell).
//!
//! The button takes the place of Sources in the log tab's top bar and says
//! only "Terminal". The panel floats over the window (ADR-0039, amendment
//! 2026-12-22): its head drags it, its bottom corners resize it, and its
//! place is kept ([`super::terminal_place`]). Its screen is a terminal (`nsh_base::Terminal`) that
//! shows what the shell draws at its prompt: the prompt and the line being
//! edited, with the shell's own editor, history and completion. What a
//! command prints is not drawn there: it is the log. Keys go straight to the
//! shell, while a command runs too. The head says how the command stands and
//! its pending line, and has Stop (while a command runs) and Hide. The panel stays open until Hide, the button or ⌃` (or Close, from the
//! Command Palette).

use nsh_icon_lucide::Lucide;
use super::terminal as logic;
use super::terminal_place::{self as place, Grip, Place, Rect};
use crate::kit::*;
use crate::kit::overlay::{question_at, question_card};
use nsh_core::overlay::{Align, Placement};
use nsh_base::theme;
use crate::ws::*;
use log_core::terminal::keys::SshTarget;
use log_core::terminal::{DisplayCursor, Phase, TerminalState};
use nsh_base::{Terminal, TerminalApi, TerminalEvent, TerminalProps};
use nsh_core::prelude::*;
use nsh_core::Cursor;
use crate::kit::tokens::AppTheme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    /// The screen of the panel open now, to give it the keyboard focus.
    static SCREEN: RefCell<Option<ComponentRef<Terminal>>> = const { RefCell::new(None) };
}

/// The height of a row of the screen.
const LINE_H: f32 = size::LINE_MONO;
/// The blink.
const BLINK: Duration = Duration::from_millis(500);

/// The panel's and the button's signals: one field of `Live`.
#[derive(Clone, Copy)]
pub struct TerminalUi {
    /// The panel is open (its button is the Terminal button).
    pub open: Signal<bool>,
    /// The Terminal button: the panel's first place is under it.
    pub anchor: ElementRef,
    /// Where the panel is and how big (kept for the next run).
    pub place: Signal<Place>,
    /// Close asks "End the shell and `command`?": the Log Space and the command.
    pub asking: Signal<Option<(u64, String)>>,
    /// Where the top bar ends, as the button was last measured.
    pub top: Signal<f32>,
    /// An `ssh` line named a host no Device has: the chip offers to save it.
    pub ssh_hint: Signal<Option<SshTarget>>,
    /// Moved on while the button blinks.
    pub blink: Signal<bool>,
    /// The program waits for input and the panel is collapsed.
    pub alert: Signal<bool>,
}

impl TerminalUi {
    pub fn new() -> Self {
        TerminalUi {
            open: signal(false),
            anchor: element_ref(),
            asking: signal(None),
            place: signal(Place::load()),
            top: signal(size::TITLE_BAR_H + size::BAR_H),
            ssh_hint: signal(None),
            blink: signal(false),
            alert: signal(false),
        }
    }
}

impl Default for TerminalUi {
    fn default() -> Self {
        Self::new()
    }
}

// ----- opening, focus, hiding ---------------------------------------------------

/// The room of the Terminal button and of the Sources button beside it: a
/// Terminal Log Space has the first, and keeps the second only when it also
/// follows files. Any other tab keeps Sources' room, as before.
pub fn button_rooms(terminal: bool, has_files: bool) -> (f32, f32) {
    match (terminal, has_files) {
        (false, _) => (0.0, size::BTN),
        (true, false) => (size::BTN, 0.0),
        (true, true) => (size::BTN, size::BTN),
    }
}

/// Whether the tab shown is a Terminal Log Space (its panel and button are there).
pub fn is_here(w: Ws) -> bool {
    logic::shown(w).is_some()
}

/// Shows the panel; `focus`: the keyboard focus goes to its field.
pub fn show(w: Ws, focus: bool) {
    w.live.terminal.open.set(true);
    if focus {
        focus_field(w);
    }
}

fn focus_field(_w: Ws) {
    set_timeout(Duration::from_millis(40), focus_now);
}

fn focus_now() {
    if let Some(api) = SCREEN.with(|s| s.borrow().clone()).and_then(|r| r.api::<TerminalApi>()) {
        api.focus();
    }
}

/// ⌃`: collapsed → open with the keyboard in the screen; open → collapsed.
pub fn toggle(w: Ws) {
    if w.live.terminal.open.get_untracked() {
        hide(w);
    } else {
        show(w, true);
    }
}

/// The button: opens a collapsed panel (with the focus), collapses an open one.
pub fn press_button(w: Ws) {
    toggle(w);
}

/// Hide: the panel collapses; the shell and what it runs live on.
pub fn hide(w: Ws) {
    w.live.terminal.open.set(false);
}

// ----- the words ----------------------------------------------------------------

/// What the panel says of how the shell stands, besides the prompt.
pub fn status_text(state: &TerminalState) -> String {
    if state.full_screen {
        return "Full-screen program (not drawn here) · Stop ends it".to_string();
    }
    match state.phase {
        Phase::Stopped => "Shell stopped · Enter to start".to_string(),
        Phase::Starting => "Starting the shell…".to_string(),
        Phase::Idle => state.greeting.clone(),
        Phase::Running => format!("{} · running · {} lines", state.command, super::held::grouped(state.run_lines)),
    }
}

/// The note shown under the status: no marks, a kill.
pub fn note_text(state: &TerminalState) -> Option<String> {
    if state.no_marks && state.scripts_blocked {
        return Some("A policy of this computer blocks PowerShell scripts, so each line runs on its own; `cd` is kept, variables and aliases are not.".to_string());
    }
    if state.no_marks {
        return Some("Your shell gives no command marks: each line runs on its own; `cd` is kept, `export` and aliases are not.".to_string());
    }
    Some(state.note.clone()).filter(|n| !n.is_empty())
}

// ----- the button ---------------------------------------------------------------

/// The Terminal button of a Terminal Log Space (nothing elsewhere), with the
/// panel hanging from it: an icon, with its tooltip.
pub(crate) fn button(w: Ws) -> View {
    let t = w.live.terminal;
    let here = computed(move || is_here(w));
    view().flex_none().relative().element_ref(&t.anchor).w(move || Length::from(px(if here.get() { size::BTN } else { 0.0 }))).h(px(size::BTN)).child(dynamic(move || {
        if !here.get() {
            return view();
        }
        let alert = t.alert;
        let name = "Terminal — type commands here; their output is this Log Space";
        view().flex_row().child(
            ibtn(Lucide::Terminal, name, "live-terminal")
                .size(BtnSize::Medium)
                .icon_color(theme().muted_foreground)
                .popup(move || t.open.get())
                // Waiting for input: amber and still with Reduce Motion, else blinking.
                .attention(move || amber(alert.get(), t.blink.get(), reduce_motion()))
                .on_press(move || press_button(w)),
        )
    }))
    .child(shell_dot(w))
    .child(panel_holder(w))
    .child(close_ask(w))
}

/// "End the shell and `command`?", asked by Close while a command runs, under the Terminal button and above the
/// panel. Cancel has the focus, so Enter, Esc and a press outside keep the shell.
fn close_ask(w: Ws) -> View {
    let (asking, anchor) = (w.live.terminal.asking, w.live.terminal.anchor);
    view().absolute().child(when(move || asking.with(|a| a.is_some()), move || {
        let Some((id, command)) = asking.get_untracked() else { return view() };
        let cancel = move || asking.set(None);
        let end = move || {
            asking.set(None);
            logic::close_now(w, id);
        };
        let keep = element_ref();
        let buttons = vec![
            // `face()`: the focus needs a ref on the button itself.
            btn("Cancel", "log-terminal-ask-cancel").face().on_press(cancel).focusable(true).element_ref(&keep),
            btn("Close", "log-terminal-ask-go").primary(true).tone(BtnTone::Danger).on_press(end),
        ];
        let card = question_card("log-terminal-ask", format!("End the shell and `{command}`?"), Vec::new(), buttons);
        view().child(question_at(&anchor, Placement::Bottom, Align::End, keep, move |_| cancel(), card))
    }))
}

/// The dot beside the button of a hidden panel: lit while the shell lives, dimmed once it is stopped (Close).
fn shell_dot(w: Ws) -> View {
    let t = w.live.terminal;
    // None: no dot; else whether the shell lives.
    let lives = computed(move || logic::shown(w).filter(|_| !t.open.get()).map(|(_, s)| s.phase != Phase::Stopped));
    view().absolute().top_0p5().right_1().pointer_events(PointerEvents::None).child(dynamic(move || match lives.get() {
        Some(lit) => dot(if lit { theme().ok_dot() } else { theme().ghost() }, size::DOT)
            .label(if lit { "Shell running" } else { "Shell stopped" })
            .test_id("live-terminal-dot"),
        None => view(),
    }))
}

/// Whether the button is amber now: it says the program waits for input
/// (`alert`) and either blinks (`blink_on` is the lit half) or, with Reduce
/// Motion, stays lit.
pub fn amber(alert: bool, blink_on: bool, reduce_motion: bool) -> bool {
    alert && (reduce_motion || blink_on)
}

/// Keeps `alert` and `blink` right: while the panel is collapsed and the
/// program waits for input the button blinks, or stays amber with Reduce
/// Motion. Looked at often only while a command runs.
pub fn install(w: Ws) {
    use crate::command::Command;
    let t = w.live.terminal;
    // The user's own: MCP neither lists nor runs them (`mcp::cmds`, task 5.3). ⌃` itself is `terminal.toggle`.
    w.palette.add(Command { log_only: true, ..Command::window("log_terminal.toggle", "Terminal", "Show / Hide the Log Terminal", toggle) });
    // No Shortcut by default: one key that ends the shell is too easy to hit.
    w.palette.add(Command { log_only: true, ..Command::window("log_terminal.close", "Terminal", "Close Log Terminal", logic::close) });
    fn tick(w: Ws) {
        let t = w.live.terminal;
        let waiting = logic::shown(w).is_some_and(|(id, s)| logic::waits(id, &s)) && !t.open.get_untracked();
        if t.alert.get_untracked() != waiting {
            t.alert.set(waiting);
        }
        if waiting && !reduce_motion() {
            t.blink.set(!t.blink.get_untracked());
        } else if t.blink.get_untracked() {
            t.blink.set(false);
        }
        set_timeout(BLINK, move || tick(w));
    }
    tick(w);
    // Opening the panel ends the blink at once.
    effect(move || {
        if t.open.get() {
            untracked(|| {
                t.alert.set(false);
                t.blink.set(false);
            });
        }
    });
}

// ----- the panel ----------------------------------------------------------------

fn panel_holder(w: Ws) -> View {
    let t = w.live.terminal;
    // The Open picker is a dialog of its own: the panel gives way to it (and is there again after).
    view().absolute().child(when(move || t.open.get() && is_here(w) && !w.pk.open().get(), move || {
        measure_top(w);
        let rect = computed(move || t.place.get().rect(surface(), t.top.get()));
        overlay()
            .left(move || Length::from(px(rect.get().x)))
            .top(move || Length::from(px(rect.get().y)))
            .child(panel(w, rect))
    }))
}

fn surface() -> (f32, f32) {
    let s = nsh_core::element::window();
    (s.width.0, s.height.0)
}

/// Where the top bar ends: under the Terminal button.
fn measure_top(w: Ws) {
    let t = w.live.terminal;
    w.root.run(|| {
        spawn(async move {
            if let Some(m) = t.anchor.measure().await {
                t.top.set(m.page.y.0 + m.frame.size.height.0 + sp::MD);
            }
        })
    });
}

/// The panel, opaque: the head, the screen (built once for a Log Space,
/// so it keeps the keyboard focus while the shell draws), what changes with
/// the shell's state, and the two corners that resize it.
fn panel(w: Ws, rect: Memo<Rect>) -> View {
    let shown_id = computed(move || logic::shown(w).map(|(id, _)| id));
    floating_card(move || rect.get().w, move || rect.get().h)
        .test_id("log-terminal")
        .child(title_bar(w))
        .child(dynamic(move || match shown_id.get() {
            Some(id) => screen(w, id),
            None => view(),
        }))
        .child(dynamic(move || body(w)))
        .child(corner(w, Grip::Left))
        .child(corner(w, Grip::Right))
}

/// The head: how the shell stands (the handle that drags the panel), then
/// Stop (while a command runs) and Hide. Close is in the Command Palette only.
fn title_bar(w: Ws) -> View {
    let state = computed(move || logic::shown(w).map(|(_, s)| s));
    let running = computed(move || state.with(|s| s.as_ref().is_some_and(|s| s.phase == Phase::Running)));
    let lives = computed(move || state.with(|s| s.as_ref().is_some_and(|s| s.phase != Phase::Stopped)));
    let pending = computed(move || state.with(|s| s.as_ref().map(|s| s.pending.clone()).unwrap_or_default()));
    // An idle shell with no greeting has nothing to say: the panel's name.
    let said = move || {
        let text = state.with(|s| s.as_ref().map(status_text).unwrap_or_default());
        SharedString::from(if text.is_empty() { "Terminal".to_string() } else { text })
    };
    // The handle is made once: a drag goes on while the words change.
    let handle = view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(size::BTN_SM))
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_1p5()
        .cursor(Cursor::Grab)
        .test_id("log-terminal-title")
        .child(dynamic(move || {
            let lit = lives.get();
            dot(if lit { theme().ok_dot() } else { theme().ghost() }, size::DOT).label(if lit { "Shell running" } else { "Shell stopped" })
        }))
        .child(note_line(said, NoteTone::Muted).flex_1().test_id("log-terminal-status"));
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .px_1p5()
        .py_1()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .child(grip(w, handle, Grip::Move))
        .child(dynamic(move || {
            let text = pending.get();
            if text.is_empty() {
                return view();
            }
            view().child(mono(text).text_xs().text_color(theme().warn_text()).test_id("log-terminal-pending"))
        }))
        // Stop: ⌃C, and the program is killed if it stays (vim and other full-screen programs do not leave on ⌃C).
        .child(when(move || running.get(), move || ibtn(Lucide::Square, "Stop", "log-terminal-stop").icon_size(size::ICON_SM).icon_color(theme().muted_foreground).tip(crate::terminal::input::stop_tip()).on_press(move || logic::stop(w))))
        .child(ibtn(Lucide::EyeOff, "Hide", "log-terminal-hide").icon_size(size::ICON_SM).icon_color(theme().muted_foreground).tip(hide_tip(w)).on_press(move || hide(w)))
}

/// Hide's words, with the shortcut the user has for it now (none: the words alone).
fn hide_tip(w: Ws) -> String {
    let key = w.palette.shortcut(log_core::keymap::Command::ToggleTerminal);
    if key.is_empty() { "Hide, the shell lives on".to_string() } else { format!("Hide, the shell lives on · {key}") }
}

/// `v` drags the panel as `what` says; the place is kept once it is let go.
fn grip(w: Ws, v: View, what: Grip) -> View {
    let t = w.live.terminal;
    // The place when it was taken, and the rectangle drawn for it.
    let taken: Rc<Cell<(Place, Rect)>> = Rc::default();
    let (on_start, on_move) = (taken.clone(), taken.clone());
    let pointer = match what {
        Grip::Move => Cursor::Grabbing,
        Grip::Left => Cursor::NeswResize,
        Grip::Right => Cursor::NwseResize,
    };
    Drag::new(
        pointer,
        move || {
            let now = t.place.get_untracked();
            on_start.set((now, now.rect(surface(), t.top.get_untracked())));
            true
        },
        move |dx, dy| t.place.update(|p| p.free = Some(place::dragged(what, on_move.get().1, dx, dy, surface()))),
        move |kept| {
            if kept {
                t.place.get_untracked().save();
            } else if t.place.get_untracked() != taken.get().0 {
                t.place.set(taken.get().0);
            }
        },
    )
    .on(v)
}

/// A bottom corner of the panel: it resizes it.
fn corner(w: Ws, what: Grip) -> View {
    let left = what == Grip::Left;
    let v = view()
        .absolute()
        .bottom(px(0.0))
        .w(px(size::SCROLL_TRACK))
        .h(px(size::SCROLL_TRACK))
        .label("Drag to resize the Log Terminal")
        .test_id(if left { "log-terminal-resize-left" } else { "log-terminal-resize-right" });
    let v = if left { v.left(px(0.0)).cursor(Cursor::NeswResize) } else { v.right(px(0.0)).cursor(Cursor::NwseResize) };
    grip(w, v, what)
}

/// Takes what the shell drew since the reader last looked, and shows it.
fn pump_display(id: u64, screen: ComponentRef<Terminal>, cursor: &Cell<DisplayCursor>) {
    let Some(api) = screen.api::<TerminalApi>() else { return };
    let Some(link) = logic::link_of(id) else { return };
    let mut at = cursor.get();
    let bytes = link.read_display(&mut at);
    cursor.set(at);
    if !bytes.is_empty() {
        api.write_bytes(&bytes);
    }
}

/// The screen of the Terminal Log Space `id`.
fn screen(w: Ws, id: u64) -> View {
    let tref = component_ref::<Terminal>();
    SCREEN.with(|s| *s.borrow_mut() = Some(tref.clone()));
    let cursor = Rc::new(Cell::new(DisplayCursor::default()));
    let pump: Rc<dyn Fn()> = {
        let (tref, cursor) = (tref.clone(), cursor.clone());
        Rc::new(move || pump_display(id, tref.clone(), &cursor))
    };
    // The shell drew something (its state moves a revision on): show it.
    {
        let pump = pump.clone();
        effect(move || {
            let _rev = logic::shown(w).map(|(_, s)| s.display_rev);
            let pump = pump.clone();
            untracked(move || pump());
        });
    }
    // What the shell drew is shown as it comes, not at the next tick of the
    // Live pump (that was ~150 ms between a key and its echo): a task awaits
    // the core's wake. It ends with the screen (its owner).
    if let Some(link) = logic::link_of(id) {
        let wake = link.display_wake();
        let pump = pump.clone();
        spawn(async move {
            while wake.recv().await.is_ok() {
                pump();
            }
        });
    }
    // The screen's API is there once it is mounted: what the shell drew before is written then.
    {
        let pump = pump.clone();
        set_timeout(Duration::from_millis(1), move || {
            pump();
            focus_now();
        });
    }
    // The cursor in the palette's text color, as the Device tab's Shell has.
    let cursor_style = nsh_core::element::Style::from(nsh_core::element::StyleRefinement::default().bg(theme().foreground.opacity(0x99 as f32 / 255.0)));
    let term = Terminal::element(TerminalProps {
        font_family: Some(mono_stack()).into(),
        font_size: Points(font::TEXT_XS).into(),
        line_height: Points(LINE_H).into(),
        cursor_style: cursor_style.into(),
        ..Default::default()
    })
    .component_ref(&tref)
    .on_event(move |e: &TerminalEvent| match e {
        TerminalEvent::Data(s) => logic::keys(w, s),
        TerminalEvent::Resize(c, r) => logic::resize(w, *c, *r),
        _ => {}
    });
    view()
        .flex_1()
        .min_h(px(0.0))
        .px_3()
        .py_1p5()
        .label("Log Terminal — keys go to the shell; what a command prints is this Log Space")
        .test_id("log-terminal-screen")
        .child(term.flex_1())
}

/// What is said under the screen, only when there is something: a note and the SSH hint.
fn body(w: Ws) -> View {
    let t = w.live.terminal;
    let Some((_, state)) = logic::shown(w) else { return view() };
    let mut v = view().flex_none().gap_1();
    if let Some(said) = note_text(&state) {
        v = v.child(note_line(said, NoteTone::Hint).mx_3().mb_1p5().test_id("log-terminal-note"));
    }
    if let Some(target) = t.ssh_hint.get() {
        v = v.child(ssh_chip(w, target).mb_1p5());
    }
    v
}

fn ssh_chip(w: Ws, target: SshTarget) -> View {
    let host = target.host.clone();
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_1p5()
        .child(
            btn(format!("Save {host} as an SSH Device"), "log-terminal-ssh-hint")
                .tone(BtnTone::Accent)
                .shape(Shape::Circular)
                .size(BtnSize::Small)
                .on_press(move || logic::save_ssh(w))
                .tooltip(crate::kit::overlay::tip("An SSH Device reads files with history, reconnects, and has its own Terminal")),
        )
        // × : not now (it is offered once per host).
        .child(ibtn(Lucide::X, "Dismiss", "log-terminal-ssh-dismiss").icon_size(size::ICON_XS).shape(Shape::Circular).no_tip().on_press(move || logic::dismiss_ssh(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_blinks_and_with_reduce_motion_stays_amber() {
        // Nothing waits: never amber.
        assert!(!amber(false, true, false) && !amber(false, true, true));
        // Waiting: lit on one half of the blink, dark on the other.
        assert!(amber(true, true, false) && !amber(true, false, false));
        // Reduce Motion: amber and still, whatever half it is.
        assert!(amber(true, false, true) && amber(true, true, true));
    }

    #[test]
    fn the_words_of_the_panel_follow_the_shell() {
        let mut s = TerminalState { phase: Phase::Stopped, folder: "/Users/me".into(), command: String::new(), pending: String::new(), full_screen: false, no_marks: false, scripts_blocked: false, run_lines: 0, process_id: None, note: String::new(), greeting: String::new(), display_rev: 0 };
        assert_eq!(status_text(&s), "Shell stopped · Enter to start");
        s.phase = Phase::Starting;
        assert_eq!(status_text(&s), "Starting the shell…");
        s.phase = Phase::Running;
        s.command = "npm run dev".into();
        s.run_lines = 1200;
        assert_eq!(status_text(&s), "npm run dev · running · 1,200 lines");
        s.full_screen = true;
        assert!(status_text(&s).starts_with("Full-screen program"), "{}", status_text(&s));
        s.full_screen = false;
        assert_eq!(note_text(&s), None);
        s.no_marks = true;
        assert!(note_text(&s).unwrap().contains("no command marks"), "{:?}", note_text(&s));
        s.scripts_blocked = true;
        assert!(note_text(&s).unwrap().contains("policy"), "{:?}", note_text(&s));
        s.no_marks = false;
        s.note = "Stopped by force and started again".into();
        assert_eq!(note_text(&s).as_deref(), Some("Stopped by force and started again"));
    }
}
