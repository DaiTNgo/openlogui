//! The foot's Test (SSH, ADB, Browser): the button, the one line that says what came of it, the Details
//! popover, and the small dialog that answers what a running Test asks.

use crate::devices::settings::check_reach;
use crate::devices::settings::error_line;
use crate::devices::settings::split_host;
use crate::files::picker::DIALOG_TOP;
use crate::kit::*;
use crate::ws::*;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use log_core::device::SignIn;
use super::form::REVEAL_WAIT_MS;
use nsh_base::theme;
use super::form::draft;
use super::super::browser::{self, Note};
use super::super::{TestAsk, Tested};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use nsh_core::element::element_ref;

/// The Test button's width, the same while it reads Test or Stop.
const TEST_W: f32 = 56.0; // token-ok: wide enough for "Test" and "Stop"
/// The Details popover's width.
const DETAILS_W: f32 = 360.0; // token-ok: the popover's own measure

/// Where the answers to a running Test go (the senders are not comparable, so not in a signal).
#[derive(Default)]
struct TestReplies {
    key: Option<tokio::sync::oneshot::Sender<bool>>,
    secret: Option<tokio::sync::oneshot::Sender<Option<Vec<String>>>>,
    /// What this run answered to each question (title, prompt): held only while it runs, to show
    /// again an answer that was not taken.
    answered: HashMap<(String, String), String>,
    /// The password or passphrase ticked "Keep it in the Keychain".
    keep: Option<String>,
}

thread_local! {
    static REPLIES: RefCell<TestReplies> = RefCell::new(TestReplies::default());
    static RUNS: Cell<u64> = const { Cell::new(0) };
    /// A ticked secret whose Test signed in, with the draft it tried, until that is what is saved.
    static KEPT: RefCell<Option<(Device, String)>> = const { RefCell::new(None) };
}

/// Drops the Test there is: a running one is abandoned (its question, if any, is answered Cancel
/// by the dropped sender, and what it still says is not shown).
pub(in crate::devices) fn reset(w: Ws) {
    REPLIES.with(|r| *r.borrow_mut() = TestReplies::default());
    KEPT.with(|k| k.borrow_mut().take());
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

/// The left of a form's foot: the Test button (SSH, ADB, Browser) and the status, which holds why the last
/// Save or Add failed (test id `error_id`) or what the Test says. It takes the room left.
pub(in crate::devices) fn test_and_status(w: Ws, key: &str, error_id: &'static str) -> View {
    let k = key.to_string();
    let testable = computed(move || draft(w, &k).is_some_and(|d| matches!(d.kind, Kind::Ssh | Kind::Adb | Kind::Browser)));
    let k = key.to_string();
    let button = dynamic(move || {
        if !testable.get() {
            return view();
        }
        let (a, b) = (k.clone(), k.clone());
        let label = move || SharedString::from(if working(w, &a) { "Stop" } else { "Test" });
        view().flex_none().child(btn(label, "set-test").width(TEST_W).on_press(move || press(w, &b)))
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
            Some(Note::Working(_)) if waiting => status_line("Waiting for your answer…".to_string(), NoteTone::Hint, None),
            Some(n @ Note::Working(_)) => status_line(n.text().to_string(), n.tone(), None),
            Some(n @ (Note::Done(_) | Note::Failed(_))) => {
                let (short, _) = split(n.text());
                status_line(short.to_string(), n.tone(), Some(details(w, n.clone())))
            }
            _ => status_line("Not tested yet".to_string(), NoteTone::Hint, None),
        }
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2p5()
        .child(button)
        .child(view().flex_1().min_w(px(0.0)).overflow_hidden().test_id("set-test-result").child(status))
}

fn status_line(said: String, tone: NoteTone, more: Option<View>) -> View {
    // The words give way before Revert and Save: cut, whole on hover.
    let words = note_line(said.clone(), tone).flex_shrink(1.0).min_w(px(0.0)).tooltip(crate::kit::overlay::tip_wrapped(said));
    let v = view().flex_row().items_center().gap_2().min_w(px(0.0)).child(view().flex_shrink(1.0).min_w(px(0.0)).child(words));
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
        Some("If the server was reinstalled, Test again and press Replace key. Otherwise do not connect.")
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
        .child(view().element_ref(&anchor).child(link_btn("Details", "set-test-details").on_press(move || open.set(!open.get_untracked()))))
        .child(when(move || open.get(), move || crate::kit::overlay::popover_at(&anchor, Placement::Top, Align::Start, sp::XS, move || open.set(false), details_card(w, &note))))
}

fn details_card(w: Ws, result: &Note) -> View {
    let (words, raw) = split(result.text());
    let step = matches!(result, Note::Failed(_)).then(|| next_step(words)).flatten();
    let copy = [Some(words), step, raw].into_iter().flatten().collect::<Vec<_>>().join("\n");
    let mut v = card().test_id("set-test-popover").child(note(words.to_string(), result.tone()));
    if let Some(step) = step {
        v = v.child(note(step, NoteTone::Muted));
    }
    if let Some(raw) = raw {
        v = v.child(text(raw.to_string()).font_family(mono_family()).text_xs().text_color(theme().muted_foreground));
    }
    let v = v.child(dialog_foot(vec![
        btn("Copy details", "set-test-copy").on_press(move || {
            let _ = set_clipboard_text(copy.clone());
            w.say("Copied the details".to_string());
        }),
        btn("Close", "set-test-close").on_press(move || w.dev.test_details.set(false)),
    ]));
    view().w(px(DETAILS_W)).child(v)
}

/// Answers the question there is: `Some` trusts (or replaces) the key or gives the secret, `None`
/// refuses or cancels.
pub(in crate::devices) fn answer_question(w: Ws, answer: Option<String>) {
    let Some(ask) = w.dev.test_ask.get_untracked() else { return };
    REPLIES.with(|r| match ask {
        TestAsk::HostKey { .. } => {
            if let Some(tx) = r.borrow_mut().key.take() {
                let _ = tx.send(answer.is_some());
            }
        }
        TestAsk::Secret { title, prompt, .. } => {
            let mut r = r.borrow_mut();
            if let Some(a) = &answer {
                r.answered.insert((title, prompt), a.clone());
            }
            if let Some(tx) = r.secret.take() {
                let _ = tx.send(answer.map(|v| vec![v]));
            }
        }
    });
    w.dev.test_ask.set(None);
}

/// [`answer_question`] with a password or passphrase, kept in the Keychain when `keep` is ticked.
fn answer_secret(w: Ws, secret: String, keep: bool) {
    REPLIES.with(|r| r.borrow_mut().keep = keep.then(|| secret.clone()));
    answer_question(w, Some(secret));
}

/// Keeps the ticked secret once the saved Device `name` is what the Test signed in to; Test itself
/// saves nothing, so until then it waits (for Add or Save).
pub(in crate::devices) fn keep_secret(w: Ws, name: &str) {
    let Some(saved) = w.dev.get(name) else { return };
    let reach = |d: &Device| (d.host.trim().to_string(), d.port, d.user.trim().to_string(), d.sign_in, d.key_path.clone(), d.jump.clone());
    let Some((_, secret)) = KEPT.with(|k| k.borrow_mut().take_if(|(tried, _)| reach(tried) == reach(&saved))) else { return };
    if let Err(e) = log_core::device::remote().need_connection(&saved).and_then(|c| c.remember_secret(name, &secret)) {
        w.say(format!("Could not keep it in the Keychain: {e}"));
    }
}

/// The dialog of a Test's question, over the form. Esc refuses or cancels.
pub(crate) fn questions(w: Ws) -> impl IntoElement {
    when(move || w.dev.test_ask.with(|a| a.is_some()), move || {
        let card = dialog_card(size::DIALOG_MD).child(dynamic(move || match w.dev.test_ask.get() {
            None => view(),
            Some(TestAsk::HostKey { at, fingerprint, was: None }) => view()
                .gap_2p5()
                .test_id("set-test-hostkey")
                .child(dialog_title("Trust this host?"))
                .child(note(format!("{at} has not been seen before. Its key is {fingerprint}."), NoteTone::Warn))
                .child(dialog_foot(vec![
                    btn("Refuse", "set-test-refuse").on_press(move || answer_question(w, None)),
                    btn("Trust and continue", "set-test-trust").primary(true).on_press(move || answer_question(w, Some(String::new()))),
                ])),
            Some(TestAsk::HostKey { at, fingerprint, was: Some(was) }) => {
                view()
                    .gap_2p5()
                    .test_id("set-test-hostkey-changed")
                    .child(dialog_title("The host key changed"))
                    .child(note(format!("{at} shows another key than the one you trusted. Someone may be between you and the server. Replace it only if you know the server got a new key."), NoteTone::Warn))
                    .child(mono(format!("Trusted: {was}")).text_xs().text_color(theme().muted_foreground))
                    .child(mono(format!("Now: {fingerprint}")).text_xs().text_color(theme().foreground))
                    .child(dialog_foot(vec![
                        // Refuse comes first, so the dialog's first focus and its Enter are Refuse.
                        btn("Refuse", "set-test-refuse").primary(true).on_press(move || answer_question(w, None)),
                        btn("Replace key", "set-test-replace").tone(BtnTone::Danger).on_press(move || answer_question(w, Some(String::new()))),
                    ]))
            }
            Some(TestAsk::Secret { title, prompt, shown, again, keep }) => secret_question(w, title, prompt, shown, again, keep),
        }));
        dialog(DIALOG_TOP, Scrim::new().inert().backdrop_id("set-test-question-backdrop"), move || answer_question(w, None), card)
    })
}

/// A password, passphrase or code. One that was not taken is there again, selected.
fn secret_question(w: Ws, title: String, prompt: String, shown: bool, again: Option<String>, keep: bool) -> View {
    let refused = again.is_some();
    let secret = signal(again.unwrap_or_default());
    let ticked = signal(false);
    let go = move || answer_secret(w, secret.get_untracked(), ticked.get_untracked());
    let input = element_ref();
    if refused {
        let end = secret.get_untracked().encode_utf16().count() as u32;
        set_timeout(std::time::Duration::from_millis(REVEAL_WAIT_MS), move || {
            input.focus();
            input.set_selection(0, end);
        });
    }
    let mut v = view()
        .gap_2p5()
        .test_id("set-test-ask")
        .child(dialog_title(title).whitespace_normal())
        .child(
            field()
                .masked(!shown)
                .label(prompt)
                .value(secret)
                .auto_focus(true)
                .element_ref(&input)
                .on_change(move |s: &str| secret.set(s.to_string()))
                .on_submit(move |_: &str| go())
                .test_id("set-test-secret"),
        );
    if refused {
        v = v.child(note("That was not accepted. Try again.", NoteTone::Error).test_id("set-test-again"));
    }
    v = v.child(if keep {
        view().child(
            checkbox("Keep it in the Keychain", "set-test-keep")
                .checked(ticked)
                .label(ui("Keep it in the Keychain").text_color(theme().foreground))
                .on_change(move |_| ticked.set(!ticked.get_untracked())),
        )
    } else {
        view().child(note("Answers are never stored.", NoteTone::Hint))
    });
    v.child(dialog_foot(vec![
        btn("Cancel", "set-test-secret-cancel").on_press(move || answer_question(w, None)),
        btn("Continue", "set-test-secret-go").primary(true).on_press(go),
    ]))
}

/// Asks about the host key of `server`: the draft's own (`own`, reached at `at`) or a Jump Server's.
fn ask_key(w: Ws, own: &str, at: &str, server: String, fingerprint: String, was: Option<String>, reply: tokio::sync::oneshot::Sender<bool>) {
    REPLIES.with(|r| r.borrow_mut().key = Some(reply));
    let jump = (server != own).then(|| w.dev.list.with_untracked(|l| l.iter().find(|o| o.name == server).map(|o| format!("Jump Server {server} ({}:{})", o.host, o.port)))).flatten();
    w.dev.test_ask.set(Some(TestAsk::HostKey { at: jump.unwrap_or_else(|| at.to_string()), fingerprint, was }));
}

/// Runs Test on `d` (the draft of the form of `key`) off the UI thread. Its steps and its result
/// go to `w.dev.test`, its questions to `w.dev.test_ask`.
fn test_device(w: Ws, key: &str, d: Device) {
    use log_core::device::ConnEvent;
    let run = RUNS.with(|r| {
        r.set(r.get() + 1);
        r.get()
    });
    // A Browser is reached by its debugging port, not through `Remote`: no steps and no questions.
    if d.kind.has_tabs() {
        return test_port(w, key, run, d);
    }
    let at = match d.kind { Kind::Adb if !d.adb_serial.trim().is_empty() => d.adb_serial.trim().to_string(), Kind::Adb | Kind::Ssh | Kind::Serial | Kind::Telnet | Kind::Browser => format!("{}:{}", d.host.trim(), d.port) };
    w.dev.test.set(Some(Tested { key: key.to_string(), run, status: Note::Working(format!("Testing {at}…")), tried: d.clone() }));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ConnEvent>();
    // The name the draft itself asks under: another is a Jump Server's.
    let own = if d.name.trim().is_empty() { d.host.trim().to_string() } else { d.name.clone() };
    let ssh = d.kind == Kind::Ssh;
    let sign_in = d.sign_in;
    let (form, tried) = (key.to_string(), d.clone());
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
                        let (prompt, shown) = prompts.first().cloned().unwrap_or_else(|| ("Answer".to_string(), false));
                        let again = REPLIES.with(|r| {
                            let mut r = r.borrow_mut();
                            r.secret = Some(reply);
                            r.answered.get(&(title.clone(), prompt.clone())).cloned()
                        });
                        // Only the Device's own password or passphrase: never a code, a proxy's or a Jump Server's.
                        let kept_way = (prompt == "Password" && sign_in == SignIn::Password) || (prompt == "Passphrase of the key" && sign_in == SignIn::Key);
                        let keep = ssh && !shown && kept_way && title == format!("{own} asks for a {}", prompt.to_lowercase());
                        w.dev.test_ask.set(Some(TestAsk::Secret { title, prompt, shown, again, keep }));
                    }
                    ConnEvent::HostKey { server, fingerprint, reply } => {
                        asked.set(true);
                        ask_key(w, &own, &at, server, fingerprint, None, reply);
                    }
                    ConnEvent::HostKeyChanged { server, was, fingerprint, reply } => {
                        asked.set(true);
                        ask_key(w, &own, &at, server, fingerprint, Some(was), reply);
                    }
                    ConnEvent::Ready(_) | ConnEvent::Failed(_) => {}
                }
            }
        })
    });
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().need_connection(&d)?.probe(&d, tx)).await.unwrap_or_else(|e| Err(e.to_string()));
            if !current(w, run) {
                return;
            }
            w.dev.test_ask.set(None);
            let ticked = REPLIES.with(|r| {
                let mut r = r.borrow_mut();
                r.answered.clear();
                r.keep.take()
            });
            if let (true, Some(secret)) = (r.is_ok(), ticked) {
                KEPT.with(|k| *k.borrow_mut() = Some((tried, secret)));
                // A saved Device's Test keeps it now when the form says what is saved.
                if !form.is_empty() {
                    keep_secret(w, &form);
                }
            }
            say(w, run, match r {
                // The time taken, unless some of it was the user's answering.
                Ok(said) if ssh && !was_asked.get() => Note::Done(format!("{said} · {} ms", nsh_core::time::now().duration_since(started).as_millis())),
                Ok(said) => Note::Done(said),
                Err(e) => Note::Failed(e),
            });
        })
    });
}

/// Run `run` for a Browser: asks the debugging port of the draft for its version and tabs.
fn test_port(w: Ws, key: &str, run: u64, d: Device) {
    let endpoint = browser::endpoint_of(&d);
    w.dev.test.set(Some(Tested { key: key.to_string(), run, status: Note::Working(format!("Connecting to {endpoint}…")), tried: d }));
    w.root.run(|| {
        spawn(async move {
            let r = browser::test_off_ui(endpoint).await;
            say(w, run, match r {
                Ok(said) => Note::Done(said),
                Err(e) => Note::Failed(e),
            });
        })
    });
}
