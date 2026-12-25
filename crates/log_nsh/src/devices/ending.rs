//! Devices: ending a Shell by hand (closing the tab, Disconnect, Reconnect, New Shell) asks first while a
//! command runs in it.

use super::shell::{focus_term, shell_again, start_shell};
use super::{Conn, side};
use crate::kit::Appearance;
use crate::kit::*;
use crate::kit::overlay::{Left, question_at, question_card};
use crate::ws::*;
use log_core::device::{self, Foreground};
use nsh_core::keymap::When;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// How long the Device has to say what runs: past it, the Shell ends with no question.
const CHECK_WITHIN: Duration = Duration::from_secs(1);
/// Until the dialog is laid out: a button not on screen takes no focus.
const FOCUS_WAIT: Duration = Duration::from_millis(30);

/// What the user does that ends the Shell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum End {
    CloseTab,
    Disconnect,
    Reconnect,
    NewShell,
}

/// What the user pressed to end it: the question opens there (ADR-0054).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum From {
    /// The Device's tab: its ×, a middle click, the close Shortcut.
    Tab,
    /// The state in the Device's status bar, whose menu ends the connection.
    State,
    /// The Shell's right-click menu.
    Shell,
    /// The Command, which an agent runs: a dialog in the window.
    Command,
}

impl End {
    /// The button that does it all the same.
    fn label(self) -> &'static str {
        match self {
            End::CloseTab => "Close Tab",
            End::Disconnect => "Disconnect",
            End::Reconnect => "Reconnect",
            End::NewShell => "New Shell",
        }
    }

    fn question(self, name: &str) -> String {
        match self {
            End::CloseTab => format!("Close the tab of {name}?"),
            End::Disconnect => format!("Disconnect {name}?"),
            End::Reconnect => format!("Reconnect {name}?"),
            End::NewShell => format!("Start a new shell on {name}?"),
        }
    }
}

/// An end that waits: for the Device to say what runs, then for the user.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Ending {
    what: End,
    from: From,
    /// The Shell it ends (`Side::shell_gen`).
    shell: u64,
    /// The program that runs, by name when it is known; None: the Device is being asked.
    runs: Option<Option<String>>,
}

/// The Shell of `name` that can be asked what it runs, and its pid. None: there is no Shell, the
/// connection is lost, or no pid is known (ADB).
fn askable(w: Ws, name: &str) -> Option<(u64, u32)> {
    if w.dev.rt.with_untracked(|m| m.get(name).is_none_or(|rt| rt.conn != Conn::On)) {
        return None;
    }
    side(name, |s| {
        s.shell.as_ref()?;
        let pid = s.pid.as_ref()?.load(Ordering::SeqCst);
        (pid != 0).then_some((s.shell_gen, pid))
    })
}

/// Tells `then`, once, what runs in the Shell of `name`: None when the Device cannot tell, or not
/// within a second. At once when there is nobody to ask.
pub(super) fn foreground(w: Ws, name: &str, then: impl FnOnce(Option<Foreground>) + 'static) {
    let (Some((_, pid)), Some(d)) = (askable(w, name), w.dev.get(name)) else { return then(None) };
    let then = Rc::new(Cell::new(Some(then)));
    let late = then.clone();
    // The window's: the tab that asked may close meanwhile.
    w.root.run(|| {
        set_timeout(CHECK_WITHIN, move || {
            if let Some(then) = late.take() {
                then(None);
            }
        });
        spawn(async move {
            let said = blocking(move || device::remote().shell_foreground(&d, pid)).await.ok().flatten();
            if let Some(then) = then.take() {
                then(said);
            }
        });
    });
}

fn ending(w: Ws, name: &str) -> Option<Ending> {
    w.dev.rt.with_untracked(|m| m.get(name).and_then(|rt| rt.ending.clone()))
}

/// Does `what` to the Shell of `name`, asking first when a command runs in it. One question at a
/// time: `what` of a second call takes the first's place while the Device is asked, and is
/// dropped while the user is.
pub(crate) fn end_shell(w: Ws, name: &str, what: End, from: From) {
    let Some((shell, _)) = askable(w, name) else { return act(w, name, what) };
    if let Some(e) = ending(w, name).filter(|e| e.shell == shell) {
        if e.runs.is_none() {
            w.dev.update(name, |rt| rt.ending = Some(Ending { what, from, ..e }));
        } else {
            show_page(w, Page::Device(name.to_string()));
        }
        return;
    }
    w.dev.update(name, |rt| {
        rt.shell_menu = false;
        rt.ending = Some(Ending { what, from, shell, runs: None });
    });
    let n = name.to_string();
    foreground(w, name, move |said| {
        // None: the tab was closed or the Device disconnected in another way meanwhile.
        let Some(e) = ending(w, &n).filter(|e| e.shell == shell && e.runs.is_none()) else { return };
        let same = side(&n, |s| s.shell.is_some() && s.shell_gen == shell);
        match said {
            Some(Foreground::Busy(program)) if same => {
                w.dev.update(&n, |rt| rt.ending = Some(Ending { runs: Some(program), ..e }));
                show_page(w, Page::Device(n));
            }
            // That Shell is gone already: nothing is left to replace.
            _ if !same && e.what == End::NewShell => w.dev.update(&n, |rt| rt.ending = None),
            _ => act(w, &n, e.what),
        }
    });
}

/// The tab of `name` is closing. True: it stays for now, and closes by itself unless a command
/// runs in its Shell; then the user is asked.
pub(super) fn ask_before_close(w: Ws, name: &str) -> bool {
    let asks = askable(w, name).is_some();
    if asks {
        end_shell(w, name, End::CloseTab, From::Tab);
    }
    asks
}

/// Whether the Device is being asked what runs, before an end.
pub(crate) fn checking(w: Ws, name: &str) -> bool {
    ending(w, name).is_some_and(|e| e.runs.is_none())
}

/// Whether the tab of `name` stays for an answer: what its Shell runs, or changes not uploaded. Tracked.
pub(crate) fn asks_to_close(w: Ws, name: &str) -> bool {
    w.dev.rt.with(|m| m.get(name).is_some_and(|rt| rt.ending.is_some() || !rt.edit_asks.is_empty()))
}

/// Whether the user is being asked about the command that runs.
pub(crate) fn shell_asked(w: Ws, name: &str) -> bool {
    untracked(|| asked(w, name)).is_some()
}

fn act(w: Ws, name: &str, what: End) {
    // Not made again for a Device whose tab is closed.
    if ending(w, name).is_some() {
        w.dev.update(name, |rt| rt.ending = None);
    }
    match what {
        // Closing the tab is its disconnect (`conn::watch_tabs`).
        End::CloseTab => close_page(w, &Page::Device(name.to_string())),
        End::Disconnect => super::disconnect(w, name),
        End::Reconnect => super::reconnect(w, name),
        End::NewShell if w.dev.rt_with(name, |rt| rt.conn == Conn::On) => start_shell(w, name),
        // Not connected: that comes first, as with Enter.
        End::NewShell => shell_again(w, name),
    }
}

/// The end the user is asked about, while its Shell runs.
fn asked(w: Ws, name: &str) -> Option<Ending> {
    let e = w.dev.rt_with(name, |rt| if rt.conn == Conn::On && !rt.shell_ended { rt.ending.clone() } else { None }).filter(|e| e.runs.is_some())?;
    side(name, |s| s.shell.is_some() && s.shell_gen == e.shell).then_some(e)
}

/// The question left without a button is Cancel. A press outside keeps the focus where it went.
fn leave(w: Ws, name: &str, how: Left) {
    match how {
        Left::Escape => answer(w, name, false),
        Left::Outside => w.dev.update(name, |rt| rt.ending = None),
    }
}

/// What runs and will be cut, as the question says it.
fn cut_note(e: &Ending) -> View {
    let program = e.runs.clone().flatten().unwrap_or_else(|| "A command".to_string());
    view().child(note(format!("{program} is running in its shell and will be cut."), NoteTone::Muted))
}

/// Cancel, which `keep` gives the focus to, and the button that ends the Shell.
fn buttons(w: Ws, name: &str, e: &Ending, keep: &ElementRef) -> Vec<View> {
    let (n1, n2) = (name.to_string(), name.to_string());
    vec![
        // `face()`: the focus needs a ref on the button itself.
        btn("Cancel", "dev-ending-cancel").face().on_press(move || answer(w, &n1, false)).focusable(true).element_ref(keep),
        btn(e.what.label(), "dev-ending-go").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(move || answer(w, &n2, true)),
    ]
}

/// "Disconnect prod-2?" hung from `anchor`, while the end that waits came `from` there.
pub(crate) fn ending_at(w: Ws, name: &str, from: From, anchor: ElementRef) -> View {
    let (n, on) = (name.to_string(), name.to_string());
    let placement = if from == From::State { Placement::Top } else { Placement::Bottom };
    view().absolute().child(when(move || asked(w, &on).is_some_and(|e| e.from == from), move || {
        let Some(e) = untracked(|| asked(w, &n)) else { return view() };
        let (keep, gone) = (element_ref(), n.clone());
        let card = question_card("dev-ending", e.what.question(&n), vec![cut_note(&e)], buttons(w, &n, &e, &keep));
        view().child(question_at(&anchor, placement, Align::Start, keep, move |how| leave(w, &gone, how), card))
    }))
}

/// Cancel (the Shell and its command go on), or `yes`.
fn answer(w: Ws, name: &str, yes: bool) {
    let e = asked(w, name);
    w.dev.update(name, |rt| rt.ending = None);
    if let Some(e) = e.filter(|_| yes) {
        act(w, name, e.what);
        if e.what != End::NewShell {
            return;
        }
    }
    let name = name.to_string();
    // Once the dialog, which holds the focus, is gone (and with it the owner of this press).
    w.root.run(|| {
        set_timeout(FOCUS_WAIT, move || focus_term(&name));
    });
}

/// The questions the Device's page shows itself, over whatever it shows: at the point where the Shell's menu was
/// opened, or (an agent ran the Command) a dialog in the window. Cancel has the focus, so Enter, Esc and a press
/// outside keep the Shell. It goes with the tab, and when the Shell ends.
pub(crate) fn ending_ask(w: Ws, name: &str) -> View {
    let (n, on) = (name.to_string(), name.to_string());
    let spot = element_ref();
    let (n0, at) = (name.to_string(), name.to_string());
    let mark = when(move || asked(w, &at).is_some_and(|e| e.from == From::Shell), move || {
        let (x, y) = untracked(|| w.dev.rt_with(&n0, |rt| rt.shell_menu_at));
        overlay().left(px(x)).top(px(y)).w(px(1.0)).h(px(1.0)).pointer_events(PointerEvents::None).element_ref(&spot)
    });
    view().absolute().child(mark).child(ending_at(w, name, From::Shell, spot)).child(when(move || asked(w, &on).is_some_and(|e| e.from == From::Command), move || {
        let Some(e) = untracked(|| asked(w, &n)) else { return view().into_element() };
        let (n3, n4) = (n.clone(), n.clone());
        // The focus is on a button, not in a field: the app's own Esc (`lib.rs`) would hear the key before the dialog.
        on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| answer(w, &n4, false));
        let keep = element_ref();
        set_timeout(FOCUS_WAIT, move || keep.focus());
        let card = dialog_card(size::DIALOG_MD)
            .test_id("dev-ending")
            .on_press(|| {})
            .child(dialog_title(e.what.question(&n)))
            .child(cut_note(&e))
            .child(dialog_foot(buttons(w, &n, &e, &keep)));
        dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("dev-ending-backdrop"), move || answer(w, &n3, false), card).into_element()
    }))
}
