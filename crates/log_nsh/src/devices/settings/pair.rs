//! Device Settings: ADB pairing (code and QR).

use crate::devices::settings::By;
use crate::devices::settings::beside;
use crate::devices::settings::section_help;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::AdbHost;
use nsh_base::theme;
use super::form::draft;
use super::form::edit;
use super::super::browser::Note;

/// Where Switch to Wi-Fi says that pairing is the encrypted way (a phone with Android 11 or newer).
pub const SWITCH_ENCRYPTED: &str = "This phone can pair instead (Pair with code or QR code above): that channel is encrypted.";

/// What a pairing that worked says. When the connect address was found it fills Address and Port
/// (and Enter by hand shows them); when not, the note says why if adb's mDNS is off.
pub(super) fn paired_note(w: Ws, name: &str, by: Signal<By>, hand: Signal<bool>, paired: log_core::device::Paired) -> Note {
    match paired.connect {
        Some((host, port)) => {
            let at = format!("{host}:{port}");
            edit(w, name, move |d| {
                d.adb_serial.clear();
                d.adb_any = None;
                d.host = host;
                d.port = port;
            });
            by.set(By::Wifi);
            hand.set(true);
            Note::Done(format!("{}. Address and Port are filled from what adb found: {at}", paired.said))
        }
        None if paired.mdns_off => Note::Done(format!("{}. {}", paired.said, log_core::adb::status::MDNS_OFF_WORDS)),
        None => Note::Done(format!("{}. adb did not find its connect address: enter the Address and the Port that Wireless debugging shows.", paired.said)),
    }
}

/// Pair with code…: the address and port of Wireless debugging's "Pair
/// device with pairing code", the code, and what pairing said. A program
/// of another version than the running server asks first. Once paired, the
/// device is looked up by mDNS and the form's Address and Port take its
/// connect endpoint (and Enter by hand shows them).
pub(super) fn pair_section(v: View, w: Ws, n: &str, by: Signal<By>, hand: Signal<bool>) -> View {
    // A server at an address: pairing is done on the machine that runs it.
    if matches!(draft(w, n).map(|d| d.adb_server), Some(AdbHost::Address { .. })) {
        return v.child(section_help("Pair with code", "Wireless debugging's pairing code.")).child(
            view()
                .pt_2()
                .child(
                    view().flex_row().child(
                        btn("Pair with code…", "set-adb-pair-open")
                            .size(BtnSize::Row)
                            .name(format!("Pair with code…, {}", log_core::device::adb::PAIR_AT_ADDRESS))
                            .enabled(|| false)
                            .on_press(|| {}),
                    ),
                )
                .child(note(log_core::device::adb::PAIR_AT_ADDRESS, NoteTone::Hint).pt_1().test_id("set-adb-pair-address-note")),
        );
    }
    let open = signal(false);
    let (addr, code) = (signal(String::new()), signal(String::new()));
    let pair_note = signal(Note::None);
    let ask: Signal<Option<String>> = signal(None);
    let go: std::rc::Rc<dyn Fn(bool)> = {
        let name = n.to_string();
        std::rc::Rc::new(move |sure: bool| {
            use log_core::device::PairError;
            let (a, c) = (addr.get_untracked().trim().to_string(), code.get_untracked().trim().to_string());
            if a.is_empty() || c.is_empty() {
                return pair_note.set(Note::Failed("Type the address and port, and the code".into()));
            }
            pair_note.set(Note::Working(format!("Pairing with {a}…")));
            ask.set(None);
            let name = name.clone();
            let on = draft(w, &name).map(|d| d.adb_server).unwrap_or_default();
            w.root.run(|| {
                spawn(async move {
                    let r = blocking(move || log_core::device::remote().pair(&on, &a, &c, sure)).await.unwrap_or_else(|e| Err(PairError::Failed(e.to_string())));
                    match r {
                        Ok(paired) => {
                            code.set(String::new());
                            pair_note.set(paired_note(w, &name, by, hand, paired));
                        }
                        Err(PairError::Ask(q)) => {
                            pair_note.set(Note::None);
                            ask.set(Some(q));
                        }
                        Err(PairError::Failed(e)) => pair_note.set(Note::Failed(e)),
                    }
                })
            });
        })
    };
    // Pair with QR code…: a code to scan, waited for off the UI thread; Close (or a result) ends the wait.
    let qr: Signal<Option<log_core::adb::pair::QrPairing>> = signal(None);
    let qr_note = signal(Note::None);
    let qr_ask: Signal<Option<String>> = signal(None);
    let qr_cancel: std::rc::Rc<std::cell::RefCell<std::sync::Arc<std::sync::atomic::AtomicBool>>> = Default::default();
    let start_qr: std::rc::Rc<dyn Fn(bool)> = {
        let (name, cancel) = (n.to_string(), qr_cancel.clone());
        std::rc::Rc::new(move |sure: bool| {
            use log_core::device::PairError;
            // A code still waiting stops being waited for.
            cancel.borrow().store(true, std::sync::atomic::Ordering::SeqCst);
            let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            *cancel.borrow_mut() = flag.clone();
            let mut bytes = [0u8; 16];
            if getrandom::fill(&mut bytes).is_err() {
                return qr_note.set(Note::Failed("Could not make a code".into()));
            }
            let pairing = log_core::adb::pair::QrPairing::from_random(&bytes);
            qr.set(Some(pairing.clone()));
            qr_ask.set(None);
            qr_note.set(Note::Working(format!("{}. {}", log_core::adb::pair::WAITING, log_core::adb::pair::HOW_TO_SCAN)));
            open.set(false);
            let name = name.clone();
            let on = draft(w, &name).map(|d| d.adb_server).unwrap_or_default();
            w.root.run(|| {
                spawn(async move {
                    let cancelled = flag.clone();
                    let r = blocking(move || log_core::device::remote().pair_qr(&on, &pairing, sure, &cancelled)).await.unwrap_or_else(|e| Err(PairError::Failed(e.to_string())));
                    // Closed (or a newer code started) while it waited: nothing to say.
                    if flag.load(std::sync::atomic::Ordering::SeqCst) {
                        return;
                    }
                    match r {
                        Ok(paired) => {
                            qr.set(None);
                            qr_note.set(paired_note(w, &name, by, hand, paired));
                        }
                        Err(PairError::Ask(q)) => {
                            qr.set(None);
                            qr_note.set(Note::None);
                            qr_ask.set(Some(q));
                        }
                        // The code is of no use now: Try again makes a new one.
                        Err(PairError::Failed(e)) => {
                            qr.set(None);
                            qr_note.set(Note::Failed(e));
                        }
                    }
                })
            });
        })
    };
    let qr_body = {
        let nq = n.to_string();
        let (again, anyway, cancel_close) = (start_qr.clone(), start_qr.clone(), qr_cancel.clone());
        dynamic(move || {
            let (again, anyway, cancel_close, nq) = (again.clone(), anyway.clone(), cancel_close.clone(), nq.clone());
            let note_now = qr_note.get();
            let failed = matches!(note_now, Note::Failed(_));
            let mut p = view().gap_1p5().pt_2().test_id("set-adb-qr");
            match qr.get() {
                Some(code) => {
                    p = p
                        .child(qr_view(&code.qr_text()).test_id("set-adb-qr-code"))
                        .child(note(log_core::adb::pair::HOW_TO_SCAN, NoteTone::Hint).text_color(theme().fg_2()).test_id("set-adb-qr-how"));
                    if matches!(draft(w, &nq).map(|d| d.adb_server), Some(AdbHost::Ssh { .. })) {
                        p = p.child(note(log_core::adb::pair::THROUGH_SSH, NoteTone::Hint));
                    }
                }
                None if !failed && qr_ask.get().is_none() && note_now == Note::None => return view(),
                None => {}
            }
            let buttons = view().flex_row().gap_2().child(if failed { btn("Try again", "set-adb-qr-again").primary(true).size(BtnSize::Row).on_press(move || again(false)) } else { view() }).child(btn("Close", "set-adb-qr-close").size(BtnSize::Row).on_press(
                move || {
                    cancel_close.borrow().store(true, std::sync::atomic::Ordering::SeqCst);
                    qr.set(None);
                    qr_ask.set(None);
                    qr_note.set(Note::None);
                },
            ));
            p = p.child(beside(buttons, qr_note, "set-adb-qr-note"));
            if let Some(q) = qr_ask.get() {
                p = p.child(
                    view()
                        .gap_1p5()
                        .test_id("set-adb-qr-ask")
                        .child(note(q, NoteTone::Warn))
                        .child(view().flex_row().gap_2().child(btn("Pair anyway", "set-adb-qr-anyway").size(BtnSize::Row).on_press(move || anyway(true))).child(btn("Cancel", "set-adb-qr-cancel").size(BtnSize::Row).on_press(move || qr_ask.set(None)))),
                );
            }
            p
        })
    };
    let open_qr = start_qr.clone();
    let body = dynamic(move || {
        let start_qr = open_qr.clone();
        if !open.get() {
            return view().pt_2().child(beside(
                view().flex_row().gap_2().child(btn("Pair with code…", "set-adb-pair-open").size(BtnSize::Row).on_press(move || open.set(true))).child(btn("Pair with QR code…", "set-adb-pair-qr-open").size(BtnSize::Row).on_press(move || start_qr(false))),
                pair_note,
                "set-adb-pair-note",
            ));
        }
        let input_of = |sig: Signal<String>, label: &str, place: &str, id: &str| {
            field()
                .flex_1()
                .label(label.to_string())
                .placeholder(place.to_string())
                .value(sig)
                .on_change(move |s: &str| sig.set(s.to_string()))
                .test_id(id)
        };
        let (pair, anyway) = (go.clone(), go.clone());
        let mut p = view()
            .gap_1p5()
            .pt_2()
            .test_id("set-adb-pair")
            .child(view().flex_row().gap_2p5().child(input_of(addr, "Address and port", "192.168.1.23:37000", "set-adb-pair-addr")).child(input_of(code, "Pairing code", "123456", "set-adb-pair-code")))
            .child(beside(
                view().flex_row().gap_2().child(btn("Pair", "set-adb-pair-go").primary(true).size(BtnSize::Row).on_press(move || pair(false))).child(btn("Close", "set-adb-pair-close").size(BtnSize::Row).on_press(move || open.set(false))),
                pair_note,
                "set-adb-pair-note",
            ));
        if let Some(q) = ask.get() {
            p = p.child(
                view()
                    .gap_1p5()
                    .test_id("set-adb-pair-ask")
                    .child(note(q, NoteTone::Warn))
                    .child(view().flex_row().gap_2().child(btn("Pair anyway", "set-adb-pair-anyway").size(BtnSize::Row).on_press(move || anyway(true))).child(btn("Cancel", "set-adb-pair-cancel").size(BtnSize::Row).on_press(move || ask.set(None)))),
            );
        }
        p
    });
    v.child(section_help("Pair with code", "For Wireless debugging (Android 11 and newer): on the phone, Wireless debugging › Pair device with pairing code, or scan a QR code with Pair device with QR code. Once paired, its Address and Port are filled in.")).child(body).child(qr_body)
}

/// A QR code drawn as squares: black on a white card with a quiet zone, so any scanner reads it
/// whatever the theme.
pub(super) fn qr_view(text: &str) -> View {
    let Ok(code) = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M) else {
        return view();
    };
    let width = code.width();
    let colors = code.to_colors();
    let module = px(QR_MODULE);
    let mut card = view().flex_col().p(px(QR_MODULE * 3.0)).bg(rgb(0xFFFFFF)).rounded_md().self_start().label("QR code to scan with the phone");  // token-ok: the QR code is black on white in every theme, so a phone can scan it
    for y in 0..width {
        let mut row = view().flex_row();
        for x in 0..width {
            let dark = colors[y * width + x] == qrcode::Color::Dark;
            row = row.child(view().w(module).h(module).flex_none().bg(rgb(if dark { 0x000000 } else { 0xFFFFFF })));  // token-ok: the QR code is black on white in every theme, so a phone can scan it
        }
        card = card.child(row);
    }
    card
}

/// The side of one module of the QR code, in px.
pub(super) const QR_MODULE: f32 = 5.0;
