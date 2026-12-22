//! Device Settings: ADB devices, Enter by hand, Wi-Fi switch.

use crate::devices::settings::SWITCH_ENCRYPTED;
use crate::devices::settings::adb_fix_words;
use crate::devices::settings::beside;
use crate::devices::settings::devices_title;
use crate::devices::settings::field;
use crate::devices::settings::logcat_defaults;
use crate::devices::settings::pair_section;
use crate::devices::settings::section;
use crate::devices::settings::section_help;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use nsh_core::AccessibilityState;
use nsh_icon_lucide::Lucide;
use super::fields::segments;
use super::form::draft;
use super::form::edit;
use super::form::form_shown;
use super::form::port_of;
use super::super::browser::Note;
use super::test_row;

// ----- ADB: the devices adb sees, Enter by hand, pairing, the Logcat's defaults ----------

/// How an ADB Device is entered by hand: its serial (USB) or its address and port (Wi-Fi), never both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum By {
    Usb,
    Wifi,
    AnyUsb,
    AnyEmulator,
}

/// "Any USB device" / "Any emulator": no serial and no address; a name still the one a new Device
/// gets is left empty, so that Add names it `any-usb` / `any-emulator` ([`Device::default_name`]).
pub(super) fn set_any(d: &mut Device, any: log_core::adb::Any) {
    d.adb_serial.clear();
    d.host.clear();
    d.adb_any = Some(any);
    if d.port == 0 {
        d.port = Device::new("", Kind::Adb).port;
    }
}

/// What a Device points at, for the line under the list: its serial, else its address and port;
/// None while it has neither.
pub(super) fn adb_points_at(d: &Device) -> Option<String> {
    let (serial, host) = (d.adb_serial.trim(), d.host.trim());
    if let Some(any) = d.adb_any {
        Some(any.label().to_string())
    } else if !host.is_empty() && !serial.is_empty() {
        // Switched to Wi-Fi: the address is how it is reached, the serial checks it is the same phone.
        Some(format!("Address {host}:{} (serial {serial})", d.port))
    } else if !serial.is_empty() {
        Some(format!("Serial {serial}"))
    } else if !host.is_empty() {
        Some(format!("Address {host}:{}", d.port))
    } else {
        None
    }
}

/// Which of the two a Device is entered by: its serial wins (it is what connecting uses first);
/// None while it has neither.
pub(super) fn adb_entered_by(d: &Device) -> Option<By> {
    match d.adb_any {
        Some(log_core::adb::Any::Usb) => Some(By::AnyUsb),
        Some(log_core::adb::Any::Emulator) => Some(By::AnyEmulator),
        // An address, with or without the serial kept after Switch to Wi-Fi, is how it is reached.
        None if !d.host.trim().is_empty() => Some(By::Wifi),
        None if !d.adb_serial.trim().is_empty() => Some(By::Usb),
        None => None,
    }
}

/// Under Address and Port: what port 5555 means (the one `adb tcpip` opens).
pub const TCPIP_NOTE: &str = "Port 5555 is the one `adb tcpip` opens. That channel is not encrypted; Android 11 and newer can pair instead.";

/// Whether Device Settings says [`TCPIP_NOTE`] for this port.
pub fn tcpip_note_shown(d: &Device) -> bool {
    d.adb_any.is_none() && !d.host.trim().is_empty() && d.port == log_core::adb::tcpip::TCPIP_PORT
}

/// The ADB form: the devices adb sees (the row the form points at is marked), what the form
/// points at, Enter by hand (a serial or an address and port), Pair with code…, Test, and the
/// Logcat: the buffers read when none are chosen (at least one) and the default apps (the
/// Device Variable `package`: one app, or several separated by commas).
pub(super) fn adb_section(v: View, w: Ws, n: &str) -> View {
    use log_core::adb::Found;
    let found: Signal<Option<Result<Vec<Found>, String>>> = signal(None);
    let watch: std::rc::Rc<dyn Fn()> = {
        let name = n.to_string();
        std::rc::Rc::new(move || {
            found.set(None);
            let on = draft(w, &name).map(|d| d.adb_server).unwrap_or_default();
            if let Some(mut rx) = log_core::device::remote().discover(&on) {
                let name = name.clone();
                w.root.run(|| {
                    spawn(async move {
                        while let Some(list) = rx.recv().await {
                            // Settings closed: the list is no longer wanted (the tracker ends with it).
                            if !form_shown(w, &name) {
                                return;
                            }
                            // The body was made again (its list is a new one): this tracker ends with the old.
                            if !found.try_set(Some(list)) {
                                return;
                            }
                        }
                    })
                });
            }
        })
    };
    watch();
    let name = n.to_string();
    let picked = computed(move || draft(w, &name).map(|d| d.adb_serial.trim().to_string()).unwrap_or_default());
    let name = n.to_string();
    let hint = |t: String| text(t).font_family(sans()).text_xs().text_color(theme().hint());
    let list = dynamic(move || {
        let picked = picked.get();
        let mut col = view().gap_0p5().test_id("set-adb-found");
        match found.get() {
            None => col = col.child(hint("Looking for devices…".to_string())),
            Some(Err(e)) => {
                let again = watch.clone();
                col = col
                    .child(text(e).font_family(sans()).text_xs().text_color(theme().destructive).test_id("set-adb-found-error"))
                    .child(hint(adb_fix_words(&draft(w, &name).map(|d| d.adb_server).unwrap_or_default())).test_id("set-adb-found-fix"))
                    .child(view().flex_row().pt_1p5().child(crate::devices::tab::button("Try again", "set-adb-retry", false, move || again())));
            }
            Some(Ok(l)) if l.is_empty() => col = col.child(hint("adb sees no device. Plug one in with USB debugging on (Settings › Developer options), or pair one over Wi-Fi below.".to_string())),
            Some(Ok(l)) => {
                for f in l {
                    let n = name.clone();
                    let (serial, model) = (f.serial.clone(), f.display_model());
                    let on = !picked.is_empty() && picked == serial;
                    let mark = view().w(px(size::ICON)).h(px(size::ICON)).flex_none();
                    let mark = if on { mark.child(icon(Lucide::Check, size::ICON).text_color(theme().primary)) } else { mark };
                    col = col.child(
                        row_btn()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(soft_ground(on))
                            .label(format!("Use {model} ({serial})"))
                            .accessibility_state(AccessibilityState { selected: on, ..AccessibilityState::default() })
                            .test_id(&format!("set-adb-found-{serial}"))
                            .on_press(move || {
                                let (serial, model) = (serial.clone(), model.clone());
                                edit(w, &n, move |d| {
                                    d.adb_serial = serial;
                                    d.host.clear();
                                    d.adb_any = None;
                                    // A Device not named yet takes the model's name.
                                    if d.name.trim().is_empty() {
                                        d.name = log_core::adb::devices::device_name_from_model(&model);
                                    }
                                })
                            })
                            .child(mark)
                            .child(ui(f.display_model()).text_color(if on { theme().primary } else { theme().foreground }))
                            .child(mono(format!("{} · {} · {}", f.serial, f.reach.label(), f.state.words())).text_xs().text_color(theme().faint())),
                    );
                }
            }
        }
        col
    });

    let draft_now = draft(w, n);
    let by = signal(draft_now.as_ref().and_then(adb_entered_by).unwrap_or(By::Usb));
    let open = signal(draft_now.as_ref().is_some_and(|d| adb_entered_by(d).is_some()));
    {
        // Another way to the same fields (a press on a row, Revert, Pair with code…) moves the switch with them.
        let name = n.to_string();
        effect(move || {
            let Some(now) = draft(w, &name).as_ref().and_then(adb_entered_by) else { return };
            if by.get_untracked() != now {
                by.set(now);
            }
        });
    }
    let summary = {
        let name = n.to_string();
        dynamic(move || {
            let asked = w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == name && e.field == Some("set-adb-serial")));
            let (words, color) = match draft(w, &name).as_ref().and_then(adb_points_at) {
                Some(at) => (format!("This Device connects to: {at}"), theme().fg_2()),
                None => ("Nothing picked yet. Pick a device above, or enter it by hand.".to_string(), if asked { theme().destructive } else { theme().hint() }),
            };
            view().pt_1p5().test_id("set-adb-summary").child(text(words).font_family(sans()).text_xs().text_color(color))
        })
    };
    let by_hand = {
        let name = n.to_string();
        dynamic(move || {
            let (shown, now) = (open.get(), by.get());
            // The fields read the draft: only a switch or a reveal makes this again, not a keystroke.
            untracked(|| {
                let toggle = view().flex_row().pt_1p5().child(text_btn(if shown { "Hide" } else { "Enter by hand" }, "set-adb-by-hand", move || open.set(!open.get_untracked())));
                if !shown {
                    return view().child(toggle);
                }
                let (usb, wifi) = (name.clone(), name.clone());
                let port = Device::new("", Kind::Adb).port;
                let (any_usb, any_emu) = (name.clone(), name.clone());
                let choose = segments(vec![
                    (
                        "USB serial".to_string(),
                        now == By::Usb,
                        "set-adb-by-usb".to_string(),
                        Box::new(move || {
                            edit(w, &usb, |d| {
                                d.host.clear();
                                d.adb_any = None;
                                if d.port == 0 {
                                    d.port = port;
                                }
                            });
                            by.set(By::Usb);
                        }) as Box<dyn Fn()>,
                    ),
                    (
                        "Wi-Fi address".to_string(),
                        now == By::Wifi,
                        "set-adb-by-wifi".to_string(),
                        Box::new(move || {
                            edit(w, &wifi, |d| {
                                d.adb_serial.clear();
                                d.adb_any = None;
                                if d.port == 0 {
                                    d.port = port;
                                }
                            });
                            by.set(By::Wifi);
                        }) as Box<dyn Fn()>,
                    ),
                    (
                        "Any USB device".to_string(),
                        now == By::AnyUsb,
                        "set-adb-by-any-usb".to_string(),
                        Box::new(move || {
                            edit(w, &any_usb, |d| set_any(d, log_core::adb::Any::Usb));
                            by.set(By::AnyUsb);
                        }) as Box<dyn Fn()>,
                    ),
                    (
                        "Any emulator".to_string(),
                        now == By::AnyEmulator,
                        "set-adb-by-any-emulator".to_string(),
                        Box::new(move || {
                            edit(w, &any_emu, |d| set_any(d, log_core::adb::Any::Emulator));
                            by.set(By::AnyEmulator);
                        }) as Box<dyn Fn()>,
                    ),
                ]);
                let fields = match now {
                    By::Usb => view().child(view().flex_row().child(field(w, &name, "Serial *", "set-adb-serial", true, |d| d.adb_serial.clone(), |d, s| d.adb_serial = s.to_string()))),
                    By::Wifi => view()
                        .child(
                            view()
                                .flex_row()
                                .gap_2p5()
                                .child(field(w, &name, "Address *", "set-host", true, |d| d.host.clone(), |d, s| d.host = s.to_string()))
                                .child(field(w, &name, "Port *", "set-port", true, |d| d.port.to_string(), |d, s| d.port = port_of(s))),
                        )
                        .child(hint("The port is the one Wireless debugging shows under its address, not the pairing port.".to_string()).pt_1p5())
                        .child(dynamic({
                            let name = name.clone();
                            move || match draft(w, &name) {
                                Some(d) if tcpip_note_shown(&d) => view().pt_1p5().test_id("set-adb-tcpip-note").child(hint(TCPIP_NOTE.to_string())),
                                _ => view(),
                            }
                        })),
                    // Nothing to type: the line under the list says which.
                    By::AnyUsb | By::AnyEmulator => view(),
                };
                view().gap_1p5().child(toggle).child(choose).child(fields)
            })
        })
    };
    let v = v
        .child(dynamic({
            let name = n.to_string();
            move || section(&devices_title(&draft(w, &name).map(|d| d.adb_server).unwrap_or_default()))
        }))
        .child(list)
        .child(summary)
        .child(by_hand);
    let v = pair_section(v, w, n, by, open);
    let v = wifi_switch_section(v, w, n, by, open);
    let v = test_row(v, w, n);
    logcat_defaults(v, w, n)
}

/// Switch to Wi-Fi of the saved, connected ADB Device `name`: each step is said in `note`, then the
/// result (or why not); `done` gets what it did, to save. Off the UI thread.
pub(in crate::devices) fn run_switch(w: Ws, name: &str, note: Signal<Note>, toast: bool, done: impl Fn(log_core::device::WifiSwitch) + 'static) {
    let Some(d) = w.dev.get(name) else { return };
    if matches!(note.get_untracked(), Note::Working(_)) {
        return;
    }
    let say = move |n: Note| {
        if toast {
            w.say(n.text().to_string());
        }
        note.set(n);
    };
    say(Note::Working(format!("Reading the Wi-Fi address of {name}")));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let finished = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = finished.clone();
    w.root.run(|| {
        spawn(async move {
            while let Some(step) = rx.recv().await {
                if !seen.get() {
                    say(Note::Working(step));
                }
            }
        })
    });
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().switch_to_wifi(&d, &|s| {
                let _ = tx.send(s);
            }))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            finished.set(true);
            match r {
                Ok(sw) => {
                    say(Note::Done(sw.said.clone()));
                    done(sw);
                }
                Err(e) => say(Note::Failed(e)),
            }
        })
    });
}

/// Whether the saved ADB Device `name` is connected over USB now: Switch to Wi-Fi is offered then.
pub(in crate::devices) fn connected_over_usb(w: Ws, name: &str) -> bool {
    let Some(d) = w.dev.get(name) else { return false };
    d.kind == Kind::Adb && w.dev.rt_with(name, |rt| rt.conn) == crate::devices::Conn::On && log_core::device::remote().adb_info(&d).is_some_and(|i| i.reach == "USB")
}

/// "Switch to Wi-Fi": for a phone connected over USB, puts it on TCP port 5555 and moves the Device
/// to its Wi-Fi address, keeping the serial. The new address and port are in the form (not saved
/// until Save), as Pair with code's are.
pub(super) fn wifi_switch_section(v: View, w: Ws, n: &str, by: Signal<By>, hand: Signal<bool>) -> View {
    let note = signal(Note::None);
    let name = n.to_string();
    v.child(dynamic(move || {
        if !connected_over_usb(w, &name) {
            return view();
        }
        let (n2, n3) = (name.clone(), name.clone());
        let newer = log_core::device::remote()
            .adb_info(&w.dev.get(&name).unwrap_or_else(|| Device::new(&name, Kind::Adb)))
            .is_some_and(|i| i.android.split('.').next().and_then(|m| m.trim().parse::<u32>().ok()).is_some_and(|m| m >= 11));
        let mut col = view().gap_1p5().test_id("set-adb-wifi").child(section_help(
            "Switch to Wi-Fi",
            "Puts the phone on TCP port 5555 and moves this Device to its Wi-Fi address, so you can unplug the cable. Works on any Android version.",
        ));
        if newer {
            col = col.child(text(SWITCH_ENCRYPTED.to_string()).font_family(sans()).text_xs().text_color(theme().hint()).test_id("set-adb-wifi-encrypted"));
        }
        col.child(view().pt_1p5().child(beside(
            view().flex_row().child(crate::devices::tab::button("Switch to Wi-Fi", "set-adb-wifi-go", false, move || {
                let n4 = n3.clone();
                run_switch(w, &n2, note, false, move |sw| {
                    edit(w, &n4, move |d| {
                        d.adb_serial = sw.serial;
                        d.host = sw.host;
                        d.port = sw.port;
                        d.adb_any = None;
                    });
                    by.set(By::Wifi);
                    hand.set(true);
                })
            })),
            note,
            "set-adb-wifi-note",
        )))
    }))
}
