//! The foot's Test (SSH, ADB): the button, the one line that says what came of it, the Details
//! popover, and the small dialog that answers what a running Test asks.

use crate::devices::settings::check_reach;
use crate::devices::settings::error_line;
use crate::devices::settings::split_host;
use crate::files::picker::DIALOG_TOP;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use nsh_core::element::input;
use super::form::draft;
use super::super::browser::Note;
use super::super::{TestAsk, Tested};
use std::cell::{Cell, RefCell};

/// The Test button's width, the same while it reads Test or Stop.
const TEST_W: f32 = 56.0; // token-ok: wide enough for "Test" and "Stop"
/// The Details popover's width.
const DETAILS_W: f32 = 360.0; // token-ok: the popover's own measure
/// The question dialog's width.
const ASK_W: f32 = 420.0; // token-ok: the small dialog's own measure

/// Where the answers to a running Test go (the senders are not comparable, so not in a signal).
#[derive(Default)]
struct TestReplies {
    key: Option<tokio::sync::oneshot::Sender<bool>>,
    secret: Option<tokio::sync::oneshot::Sender<Option<Vec<String>>>>,
}

thread_local! {
    static REPLIES: RefCell<TestReplies> = RefCell::new(TestReplies::default());
    static RUNS: Cell<u64> = const { Cell::new(0) };
}

/// Drops the Test there is: a running one is abandoned (its question, if any, is answered Cancel
/// by the dropped sender, and what it still says is not shown).
pub(in crate::devices) fn reset(w: Ws) {
    REPLIES.with(|r| *r.borrow_mut() = TestReplies::default());
    w.dev.test_ask.set(None);
    w.dev.test_details.set(false);
    w.dev.test.set(None);
}

/// Whether run `run` is still the one under way.
fn current(w: Ws, run: u64) -> bool {
    w.dev.test.with_untracked(|t| t.as_ref().is_some_and(|t| t.run == run && matches!(t.status, Note::Working(_))))
}

fn say(w: Ws, run: u64, status: Note) {
    if current(w, run) {
        w.dev.test.update(|t| {
            if let Some(t) = t {
                t.status = status;
            }
        });
    }
}

fn working(w: Ws, key: &str) -> bool {
    w.dev.test.with(|t| t.as_ref().is_some_and(|t| t.key == key && matches!(t.status, Note::Working(_))))
}

/// Test, or Stop while one runs for the form of `key`. It tries the draft, saved or not, saves
/// nothing and runs nothing on the device.
fn press(w: Ws, key: &str) {
    if untracked(|| working(w, key)) {
        return reset(w);
    }
    split_host(w, key);
    let Some(d) = draft(w, key) else { return };
    reset(w);
    // What Add would refuse about where to reach it is said the same way, and nothing is tried.
    if !check_reach(w, key, &d) {
        return;
    }
    w.dev.form_error.set(None);
    test_device(w, key, d);
}

/// The left of a form's foot: the Test button (SSH, ADB) and the status, which holds why the last
/// Save or Add failed (test id `error_id`) or what the Test says. It takes the room left.
pub(in crate::devices) fn test_and_status(w: Ws, key: &str, error_id: &'static str) -> View {
    let k = key.to_string();
    let testable = computed(move || draft(w, &k).is_some_and(|d| matches!(d.kind, Kind::Ssh | Kind::Adb)));
    let k = key.to_string();
    let button = dynamic(move || {
        if !testable.get() {
            return view();
        }
        let (a, b) = (k.clone(), k.clone());
        let label = move || SharedString::from(if working(w, &a) { "Stop" } else { "Test" });
        view().flex_none().child(crate::devices::tab::button_live(label, "set-test", false, move || press(w, &b)).w(px(TEST_W)))
    });
    let k = key.to_string();
    let status = dynamic(move || {
        if w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == k)) {
            return error_line(w, &k, error_id);
        }
        if !testable.get() {
            return view();
        }
        let said = w.dev.test.with(|t| t.as_ref().filter(|t| t.key == k).map(|t| t.status.clone()));
        let waiting = w.dev.test_ask.with(|a| a.is_some());
        match said {
            Some(Note::Working(_)) if waiting => line("Waiting for your answer…".to_string(), theme().hint(), None),
            Some(n @ Note::Working(_)) => line(n.text().to_string(), n.color(), None),
            Some(n @ (Note::Done(_) | Note::Failed(_))) => {
                let (short, _) = split(n.text());
                line(short.to_string(), n.color(), Some(details(w, n.clone())))
            }
            _ => line("Not tested yet".to_string(), theme().hint(), None),
        }
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2p5()
        .child(button)
        .child(view().flex_1().min_w(px(0.0)).test_id("set-test-result").child(status))
}

fn line(said: String, color: AdaptiveColor, more: Option<View>) -> View {
    let v = view().flex_row().items_center().gap_2().min_w(px(0.0)).child(view().min_w(px(0.0)).child(text(said).font_family(sans()).text_xs().truncate().text_color(color)));
    match more {
        Some(m) => v.child(view().flex_none().child(m)),
        None => v,
    }
}

/// A result's words, and the error as it came when the words say it another way.
fn split(said: &str) -> (&str, Option<&str>) {
    match said.split_once('\n') {
        Some((words, raw)) => (words, Some(raw)),
        None => (said, None),
    }
}

/// What to do about a failure, for the failures `log_core::remote` tells apart.
fn next_step(words: &str) -> Option<&'static str> {
    if words.starts_with("Jump Server ") {
        Some("Check the Jump Server under Route.")
    } else if words.starts_with("Proxy") {
        Some("Check the Route.")
    } else if words.ends_with("refused the connection") {
        Some("Check the port, and that an SSH server runs there.")
    } else if words.starts_with("No answer from") || words.starts_with("Can't connect to") {
        Some("Check the host and port, and that this computer can reach it.")
    } else if words.starts_with("Sign-in") {
        Some("Check the user and Sign in.")
    } else if words == "Host key changed" {
        Some("If the server was reinstalled, remove its old key. Otherwise do not connect.")
    } else if words == "Host key refused" {
        Some("Test again and trust the key if its fingerprint is right.")
    } else {
        None
    }
}

/// The fields (or "sign-in", "route") a failed SSH Test is about.
fn points_at(words: &str) -> &'static [&'static str] {
    if words.starts_with("Jump Server ") || words.starts_with("Proxy") {
        &["route"]
    } else if words.ends_with("refused the connection") {
        &["set-port"]
    } else if words.starts_with("Can't connect to") && ["resolve", "lookup", "not known", "No such host"].iter().any(|w| words.contains(w)) {
        &["set-host"]
    } else if words.starts_with("No answer from") || words.starts_with("Can't connect to") {
        &["set-host", "set-port"]
    } else if words.starts_with("Sign-in") {
        &["sign-in"]
    } else {
        &[]
    }
}

/// Whether the last Test of the form of `key` failed at `part`, and the form still says what it
/// tried.
pub(super) fn pointed(w: Ws, key: &str, part: &str) -> bool {
    let tried = w.dev.test.with(|t| match t.as_ref() {
        Some(Tested { key: k, status: Note::Failed(words), tried, .. }) if k == key && points_at(split(words).0).contains(&part) => Some(tried.clone()),
        _ => None,
    });
    tried.is_some_and(|tried| draft(w, key).as_ref() == Some(&tried))
}

/// "Details" and the popover it opens over the form.
fn details(w: Ws, note: Note) -> View {
    let anchor = element_ref();
    let open = w.dev.test_details;
    view()
        .child(view().element_ref(&anchor).child(text_btn("Details", "set-test-details", move || open.set(!open.get_untracked()))))
        .child(when(move || open.get(), move || crate::kit::overlay::popover_at(&anchor, Placement::Top, Align::Start, sp::XS, move || open.set(false), details_card(w, &note))))
}

fn details_card(w: Ws, note: &Note) -> View {
    let (words, raw) = split(note.text());
    let step = matches!(note, Note::Failed(_)).then(|| next_step(words)).flatten();
    let copy = [Some(words), step, raw].into_iter().flatten().collect::<Vec<_>>().join("\n");
    let mut v = view()
        .w(px(DETAILS_W))
        .p_2p5()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .test_id("set-test-popover")
        .child(text(words.to_string()).font_family(sans()).text_xs().text_color(note.color()));
    if let Some(step) = step {
        v = v.child(text(step.to_string()).font_family(sans()).text_xs().text_color(theme().foreground));
    }
    if let Some(raw) = raw {
        v = v.child(text(raw.to_string()).font_family(mono_family()).text_xs().text_color(theme().muted_foreground));
    }
    v.child(
        view()
            .flex_row()
            .gap_2()
            .justify_end()
            .child(crate::devices::tab::button("Copy details", "set-test-copy", false, move || {
                let _ = set_clipboard_text(copy.clone());
                w.say("Copied the details".to_string());
            }))
            .child(crate::devices::tab::button("Close", "set-test-close", false, move || w.dev.test_details.set(false))),
    )
}

/// Answers the question there is: `Some` trusts the key or gives the secret, `None` refuses or
/// cancels.
pub(in crate::devices) fn answer_question(w: Ws, answer: Option<String>) {
    let Some(ask) = w.dev.test_ask.get_untracked() else { return };
    REPLIES.with(|r| match ask {
        TestAsk::HostKey { .. } => {
            if let Some(tx) = r.borrow_mut().key.take() {
                let _ = tx.send(answer.is_some());
            }
        }
        TestAsk::Secret { .. } => {
            if let Some(tx) = r.borrow_mut().secret.take() {
                let _ = tx.send(answer.map(|v| vec![v]));
            }
        }
    });
    w.dev.test_ask.set(None);
}

/// The dialog of a Test's question, over the form. Esc refuses or cancels.
pub(crate) fn questions(w: Ws) -> impl IntoElement {
    when(move || w.dev.test_ask.with(|a| a.is_some()), move || {
        let card = dialog_surface(ASK_W).p_4().gap_2p5().child(dynamic(move || match w.dev.test_ask.get() {
            None => view(),
            Some(TestAsk::HostKey { at, fingerprint }) => view()
                .gap_2p5()
                .test_id("set-test-hostkey")
                .child(ui("Trust this host?").text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
                .child(text(format!("{at} has not been seen before. Its key is {fingerprint}.")).font_family(sans()).text_xs().text_color(theme().warn_text()))
                .child(
                    view()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .child(crate::devices::tab::button("Refuse", "set-test-refuse", false, move || answer_question(w, None)))
                        .child(crate::devices::tab::button("Trust", "set-test-trust", true, move || answer_question(w, Some(String::new())))),
                ),
            Some(TestAsk::Secret { title, prompt }) => {
                let secret = signal(String::new());
                view()
                    .gap_2p5()
                    .test_id("set-test-ask")
                    .child(text(title).font_family(sans()).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
                    .child(
                        input()
                            .h(px(size::SMALL_BAR_H))
                            .px_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme().primary_border())
                            .font_family(crate::kit::mono_family())
                            .text_xs()
                            .masked(true)
                            .label(prompt)
                            .value(secret)
                            .auto_focus(true)
                            .on_change(move |s: &str| secret.set(s.to_string()))
                            .on_submit(move |s: &str| answer_question(w, Some(s.to_string())))
                            .test_id("set-test-secret"),
                    )
                    .child(text("Answers are never stored.").font_family(sans()).text_xs().text_color(theme().hint()))
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(crate::devices::tab::button("Cancel", "set-test-secret-cancel", false, move || answer_question(w, None)))
                            .child(crate::devices::tab::button("Continue", "set-test-secret-go", true, move || answer_question(w, Some(secret.get_untracked())))),
                    )
            }
        }));
        dialog(DIALOG_TOP, Scrim::new().inert().backdrop_id("set-test-question-backdrop"), move || answer_question(w, None), card)
    })
}

/// Runs Test on `d` (the draft of the form of `key`) off the UI thread. Its steps and its result
/// go to `w.dev.test`, its questions to `w.dev.test_ask`.
fn test_device(w: Ws, key: &str, d: Device) {
    use log_core::device::ConnEvent;
    let run = RUNS.with(|r| {
        r.set(r.get() + 1);
        r.get()
    });
    let at = if d.kind == Kind::Adb && !d.adb_serial.trim().is_empty() { d.adb_serial.trim().to_string() } else { format!("{}:{}", d.host.trim(), d.port) };
    w.dev.test.set(Some(Tested { key: key.to_string(), run, status: Note::Working(format!("Testing {at}…")), tried: d.clone() }));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ConnEvent>();
    // The name the draft itself asks under: another is a Jump Server's.
    let own = if d.name.trim().is_empty() { d.host.trim().to_string() } else { d.name.clone() };
    let ssh = d.kind == Kind::Ssh;
    let asked = std::rc::Rc::new(Cell::new(false));
    let was_asked = asked.clone();
    let started = nsh_core::time::now();
    w.root.run(|| {
        spawn(async move {
            while let Some(ev) = rx.recv().await {
                // Stopped, or the result came first: what is left is dropped (and so answered Cancel).
                if !current(w, run) {
                    return;
                }
                match ev {
                    ConnEvent::Step(t) => say(w, run, Note::Working(t)),
                    ConnEvent::Ask { title, prompts, reply } => {
                        asked.set(true);
                        REPLIES.with(|r| r.borrow_mut().secret = Some(reply));
                        let prompt = prompts.first().map(|p| p.0.clone()).unwrap_or_else(|| "Answer".to_string());
                        w.dev.test_ask.set(Some(TestAsk::Secret { title, prompt }));
                    }
                    ConnEvent::HostKey { server, fingerprint, reply } => {
                        asked.set(true);
                        REPLIES.with(|r| r.borrow_mut().key = Some(reply));
                        let jump = (server != own).then(|| w.dev.list.with_untracked(|l| l.iter().find(|o| o.name == server).map(|o| format!("Jump Server {server} ({}:{})", o.host, o.port)))).flatten();
                        w.dev.test_ask.set(Some(TestAsk::HostKey { at: jump.unwrap_or_else(|| at.clone()), fingerprint }));
                    }
                    ConnEvent::Ready(_) | ConnEvent::Failed(_) => {}
                }
            }
        })
    });
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().probe(&d, tx)).await.unwrap_or_else(|e| Err(e.to_string()));
            if !current(w, run) {
                return;
            }
            w.dev.test_ask.set(None);
            say(w, run, match r {
                // The time taken, unless some of it was the user's answering.
                Ok(said) if ssh && !was_asked.get() => Note::Done(format!("{said} · {} ms", nsh_core::time::now().duration_since(started).as_millis())),
                Ok(said) => Note::Done(said),
                Err(e) => Note::Failed(e),
            });
        })
    });
}
