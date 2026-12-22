//! Device Settings: the Test button and what a running Test asks.

use crate::devices::settings::FORM_MAX_W;
use crate::devices::settings::beside;
use crate::devices::settings::check_reach;
use crate::devices::settings::section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use nsh_core::element::input;
use super::form::draft;
use super::super::browser::Note;

/// What a running Test asks, besides its note.
#[derive(Clone, PartialEq)]
pub(super) enum TestAsk {
    /// A host key never seen: its place and fingerprint.
    HostKey { at: String, fingerprint: String },
    /// A password or passphrase (never kept).
    Secret { title: String, prompt: String },
}

/// Where the answers to a running Test go (the senders are not comparable, so not in the signal).
#[derive(Default)]
pub(super) struct TestReplies {
    pub(super) key: Option<tokio::sync::oneshot::Sender<bool>>,
    pub(super) secret: Option<tokio::sync::oneshot::Sender<Option<Vec<String>>>>,
}

/// Test (SSH, ADB): tries the draft, saved or not, and says on one line what
/// it found or which step failed. It saves nothing and runs nothing on the
/// device; a host key never seen, and a password or passphrase, are asked
/// under the button (the secret is not kept). It runs off the UI thread.
pub(super) fn test_row(v: View, w: Ws, n: &str) -> View {
    let note = signal(Note::None);
    let asking: Signal<Option<TestAsk>> = signal(None);
    let replies: std::sync::Arc<std::sync::Mutex<TestReplies>> = Default::default();
    let name = n.to_string();
    let r = replies.clone();
    let test = crate::devices::tab::button("Test", "set-test", false, move || {
        if matches!(note.get_untracked(), Note::Working(_)) {
            return;
        }
        let Some(d) = draft(w, &name) else { return };
        // What Add would refuse about where to reach it is said the same way, and nothing is tried.
        if !check_reach(w, &name, &d) {
            return note.set(Note::None);
        }
        test_device(w, d, note, asking, r.clone());
    });
    let secret = signal(String::new());
    let question = dynamic(move || match asking.get() {
        None => view(),
        Some(TestAsk::HostKey { at, fingerprint }) => {
            let (r1, r2) = (replies.clone(), replies.clone());
            let answer = move |r: &std::sync::Arc<std::sync::Mutex<TestReplies>>, yes: bool| {
                if let Some(tx) = r.lock().unwrap().key.take() {
                    let _ = tx.send(yes);
                }
                asking.set(None);
            };
            let answer2 = answer.clone();
            view()
                .gap_1p5()
                .pt_1p5()
                .max_w(px(FORM_MAX_W))
                .test_id("set-test-hostkey")
                .child(text(format!("{at} has not been seen before. Its key is {fingerprint}. Trust it?")).font_family(sans()).text_xs().text_color(theme().warn_text()))
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(crate::devices::tab::button("Trust it", "set-test-trust", true, move || answer(&r1, true)))
                        .child(crate::devices::tab::button("Refuse", "set-test-refuse", false, move || answer2(&r2, false))),
                )
        }
        Some(TestAsk::Secret { title, prompt }) => {
            secret.set(String::new());
            let (r1, r2, r3) = (replies.clone(), replies.clone(), replies.clone());
            let send = move |r: &std::sync::Arc<std::sync::Mutex<TestReplies>>, v: Option<String>| {
                if let Some(tx) = r.lock().unwrap().secret.take() {
                    let _ = tx.send(v.map(|v| vec![v]));
                }
                asking.set(None);
            };
            let (send2, send3) = (send.clone(), send.clone());
            view()
                .gap_1p5()
                .pt_1p5()
                .max_w(px(FORM_MAX_W))
                .test_id("set-test-ask")
                .child(text(title).font_family(sans()).text_xs().text_color(theme().warn_text()))
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(
                            input()
                                .flex_1()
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
                                .on_submit(move |s: &str| send3(&r3, Some(s.to_string())))
                                .test_id("set-test-secret"),
                        )
                        .child(crate::devices::tab::button("Continue", "set-test-secret-go", true, move || send(&r1, Some(secret.get_untracked()))))
                        .child(crate::devices::tab::button("Cancel", "set-test-secret-cancel", false, move || send2(&r2, None))),
                )
        }
    });
    v.child(section("Test")).child(beside(view().flex_row().child(test), note, "set-test-result")).child(question)
}

/// Runs Test on `d` (the draft) off the UI thread, and says on `note` what
/// came of it. The questions it asks go to `asking`, their answers back
/// through `replies`.
pub(super) fn test_device(w: Ws, d: Device, note: Signal<Note>, asking: Signal<Option<TestAsk>>, replies: std::sync::Arc<std::sync::Mutex<TestReplies>>) {
    use log_core::device::ConnEvent;
    let at = if d.kind == Kind::Adb && !d.adb_serial.trim().is_empty() { d.adb_serial.trim().to_string() } else { format!("{}:{}", d.host.trim(), d.port) };
    note.set(Note::Working(format!("Testing {at}…")));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ConnEvent>();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let over = done.clone();
    w.root.run(|| {
        spawn(async move {
            while let Some(ev) = rx.recv().await {
                // The result came first: what is left is not shown.
                if over.load(std::sync::atomic::Ordering::SeqCst) {
                    return;
                }
                match ev {
                    ConnEvent::Step(t) => note.set(Note::Working(t)),
                    ConnEvent::Ask { title, prompts, reply } => {
                        replies.lock().unwrap().secret = Some(reply);
                        let prompt = prompts.first().map(|p| p.0.clone()).unwrap_or_else(|| "Answer".to_string());
                        asking.set(Some(TestAsk::Secret { title, prompt }));
                    }
                    ConnEvent::HostKey { fingerprint, reply } => {
                        replies.lock().unwrap().key = Some(reply);
                        asking.set(Some(TestAsk::HostKey { at: at.clone(), fingerprint }));
                    }
                    ConnEvent::Ready(_) | ConnEvent::Failed(_) => {}
                }
            }
        })
    });
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().probe(&d, tx)).await.unwrap_or_else(|e| Err(e.to_string()));
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            asking.set(None);
            note.set(match r {
                Ok(said) => Note::Done(said),
                Err(e) => Note::Failed(e),
            });
        })
    });
}
