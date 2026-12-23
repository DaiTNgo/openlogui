//! Device Settings: ADB devices, Enter by hand, Wi-Fi switch.

use crate::devices::settings::SWITCH_ENCRYPTED;
use super::adb_server::adb_fix;
use crate::devices::settings::beside;
use crate::devices::settings::devices_title;
use crate::devices::settings::draft_field;
use crate::devices::settings::pair_section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use crate::kit::overlay::tip_wrapped;
use nsh_core::EllipsizeMode;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use super::form::draft;
use super::form::edit;
use super::form::form_shown;
use super::form::port_of;
use super::form::section_anchored;
use super::super::form_index::ADB_DEVICE;
use super::super::browser::Note;

// ----- ADB: the devices adb sees, Enter by hand, pairing, Switch to Wi-Fi ----------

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

/// A row of the device list: a check when the form points at it, then its name. `what` is what
/// pressing it uses, for its accessibility label.
fn device_row(id: impl AsRef<str>, what: &str, name: String, on: bool, press: impl Fn() + 'static) -> View {
    let mark = view().w(px(size::ICON)).h(px(size::ICON)).flex_none();
    let mark = if on { mark.child(icon(Lucide::Check, size::ICON).text_color(theme().primary)) } else { mark };
    list_row(id)
        .selected(on)
        .rounded()
        .face()
        .label(format!("Use {what}"))
        .on_press(press)
        .child(mark)
        .child(ui(name.clone()).flex_shrink(1.0).min_w(px(0.0)).truncate().text_color(if on { theme().primary } else { theme().foreground }).tooltip(tip_wrapped(name)))
}

/// What a found device's row says after its name: the serial, how it is reached and its state. Cut in
/// its middle, so the state at its end stays; whole on hover.
fn found_detail(t: String) -> Text {
    mono(t.clone()).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_overflow(EllipsizeMode::Middle).text_xs().text_color(theme().faint()).tooltip(tip_wrapped(t))
}

/// The device block of the ADB form, everything that says which device: the devices adb sees with
/// "Any USB device" and "Any emulator" as the last rows (what the form points at is marked), Pair
/// with code…, Switch to Wi-Fi, Enter by hand (a serial or an address and port) and the line that
/// says what the form points at.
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
    let draft_now = draft(w, n);
    // Which fields Enter by hand shows, and whether it is open: only what is on screen.
    let shown_by = |d: &Device| if adb_entered_by(d) == Some(By::Wifi) { By::Wifi } else { By::Usb };
    let by = signal(draft_now.as_ref().map(shown_by).unwrap_or(By::Usb));
    let open = signal(draft_now.as_ref().is_some_and(|d| matches!(adb_entered_by(d), Some(By::Usb | By::Wifi))));
    let name = n.to_string();
    let picked_any = computed(move || draft(w, &name).and_then(|d| d.adb_any));
    let name = n.to_string();
    let picked = computed(move || draft(w, &name).map(|d| d.adb_serial.trim().to_string()).unwrap_or_default());
    let name = n.to_string();
    let list = dynamic(move || {
        let (picked, picked_any) = (picked.get(), picked_any.get());
        let mut col = view().gap_0p5().test_id("set-adb-found");
        match found.get() {
            None => col = col.child(note("Looking for devices…", NoteTone::Hint)),
            Some(Err(e)) => {
                let again = watch.clone();
                col = col
                    .child(note(e, NoteTone::Error).test_id("set-adb-found-error"))
                    .child(adb_fix(w, &draft(w, &name).map(|d| d.adb_server).unwrap_or_default(), name != super::form::ADDING))
                    .child(view().flex_row().pt_1p5().child(btn("Try again", "set-adb-retry").on_press(move || again())));
            }
            Some(Ok(l)) if l.is_empty() => col = col.child(note("adb sees no device. Plug one in with USB debugging on (Settings › Developer options), or pair one over Wi-Fi below.", NoteTone::Hint)),
            Some(Ok(l)) => {
                for f in l {
                    let n = name.clone();
                    let (serial, model) = (f.serial.clone(), f.display_model());
                    let on = !picked.is_empty() && picked == serial;
                    let press = move || {
                        let (serial, model) = (serial.clone(), model.clone());
                        edit(w, &n, move |d| {
                            d.adb_serial = serial;
                            d.host.clear();
                            d.adb_any = None;
                            // A Device not named yet takes the model's name.
                            if d.name.trim().is_empty() {
                                d.name = log_core::adb::devices::device_name_from_model(&model);
                            }
                        });
                        by.set(By::Usb);
                    };
                    let what = format!("{} ({})", f.display_model(), f.serial);
                    col = col.child(
                        device_row(format!("set-adb-found-{}", f.serial), &what, f.display_model(), on, press)
                            .child(found_detail(format!("{} · {} · {}", f.serial, f.reach.label(), f.state.words()))),
                    );
                }
            }
        }
        // Whatever adb sees, these can be picked.
        for (any, id) in [(log_core::adb::Any::Usb, "set-adb-any-usb"), (log_core::adb::Any::Emulator, "set-adb-any-emulator")] {
            let n = name.clone();
            let on = picked_any == Some(any);
            col = col.child(device_row(id, any.label(), any.label().to_string(), on, move || edit(w, &n, move |d| set_any(d, any))));
        }
        col
    });

    {
        // Another way to the same fields (a press on a row, Revert, Pair with code…) moves the switch with them.
        // Only when the serial, address or "any" changed: the switch pressed by hand holds otherwise.
        let name = n.to_string();
        let points = |d: &Device| (d.adb_serial.clone(), d.host.clone(), d.adb_any);
        let last = std::cell::RefCell::new(draft_now.as_ref().map(points));
        effect(move || {
            let Some(d) = draft(w, &name) else { return };
            let now = Some(points(&d));
            if last.replace(now.clone()) == now || adb_entered_by(&d).is_none() {
                return;
            }
            if by.get_untracked() != shown_by(&d) {
                by.set(shown_by(&d));
            }
        });
    }
    let summary = {
        let name = n.to_string();
        dynamic(move || {
            let asked = w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == name && e.of("set-adb-serial").is_some()));
            let (words, tone) = match draft(w, &name).as_ref().and_then(adb_points_at) {
                Some(at) => (format!("This Device connects to: {at}"), NoteTone::Muted),
                None => ("Nothing picked yet. Pick a device above, or enter it by hand.".to_string(), if asked { NoteTone::Error } else { NoteTone::Hint }),
            };
            view().pt_1p5().test_id("set-adb-summary").child(note(words, tone))
        })
    };
    let by_hand = {
        let name = n.to_string();
        dynamic(move || {
            let (shown, now) = (open.get(), by.get());
            // The fields read the draft: only a switch or a reveal makes this again, not a keystroke.
            untracked(|| {
                let toggle = view().flex_row().pt_1p5().child(link_btn(if shown { "Hide" } else { "Enter by hand" }, "set-adb-by-hand").on_press(move || open.set(!open.get_untracked())));
                if !shown {
                    return view().child(toggle);
                }
                // The switch only says which fields are shown; typing in one is what changes the Device.
                let ways = vec![segment(By::Usb, "USB serial", "set-adb-by-usb"), segment(By::Wifi, "Wi-Fi address", "set-adb-by-wifi")];
                let choose = segments("Device by", ways).value(now).on_change(move |next| by.set(next)).self_start();
                let fields = match now {
                    By::Usb => view().child(view().flex_row().child(draft_field(w, &name, "Serial *", "set-adb-serial", true, |d| d.adb_serial.clone(), |d, s| {
                        d.adb_serial = s.to_string();
                        // A serial typed replaces the other ways.
                        if !s.trim().is_empty() {
                            d.host.clear();
                            d.adb_any = None;
                        }
                    }))),
                    By::Wifi => view()
                        .child(
                            view()
                                .flex_row()
                                .gap_2p5()
                                .child(draft_field(w, &name, "Address *", "set-host", true, |d| d.host.clone(), |d, s| {
                                    d.host = s.to_string();
                                    // An address typed replaces the other ways.
                                    if !s.trim().is_empty() {
                                        d.adb_serial.clear();
                                        d.adb_any = None;
                                    }
                                }))
                                .child(draft_field(w, &name, "Port *", "set-port", true, |d| d.port.to_string(), |d, s| d.port = port_of(s))),
                        )
                        .child(note("The port is the one Wireless debugging shows under its address, not the pairing port.", NoteTone::Hint).mt_1p5())
                        .child(dynamic({
                            let name = name.clone();
                            move || match draft(w, &name) {
                                Some(d) if tcpip_note_shown(&d) => view().pt_1p5().test_id("set-adb-tcpip-note").child(note(TCPIP_NOTE, NoteTone::Hint)),
                                _ => view(),
                            }
                        })),
                    // Not a way the switch shows: they are rows of the list.
                    By::AnyUsb | By::AnyEmulator => view(),
                };
                view().gap_1p5().child(toggle).child(choose).child(fields)
            })
        })
    };
    // Its title names the adb server, so the index knows it by a name of its own.
    let title = {
        let name = n.to_string();
        dynamic(move || section_head(devices_title(&draft(w, &name).map(|d| d.adb_server).unwrap_or_default()), None))
    };
    let v = v.child(section_anchored(ADB_DEVICE, title)).child(list);
    let v = pair_section(v, w, n, by, open);
    let v = wifi_switch_section(v, w, n, by, open);
    v.child(by_hand).child(summary)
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
    let switched = signal(Note::None);
    let name = n.to_string();
    v.child(dynamic(move || {
        if !connected_over_usb(w, &name) {
            return view();
        }
        let (n2, n3) = (name.clone(), name.clone());
        let newer = log_core::device::remote()
            .adb_info(&w.dev.get(&name).unwrap_or_else(|| Device::new(&name, Kind::Adb)))
            .is_some_and(|i| i.android.split('.').next().and_then(|m| m.trim().parse::<u32>().ok()).is_some_and(|m| m >= 11));
        let mut col = view().gap_1p5().pt_2p5().test_id("set-adb-wifi").child(note("Switch to Wi-Fi puts the phone on TCP port 5555 and moves this Device to its Wi-Fi address, so you can unplug the cable. Works on any Android version.", NoteTone::Hint));
        if newer {
            col = col.child(note(SWITCH_ENCRYPTED, NoteTone::Hint).test_id("set-adb-wifi-encrypted"));
        }
        col.child(view().pt_1p5().child(beside(
            view().flex_row().child(btn("Switch to Wi-Fi", "set-adb-wifi-go").on_press(move || {
                let n4 = n3.clone();
                run_switch(w, &n2, switched, false, move |sw| {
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
            switched,
            "set-adb-wifi-note",
        )))
    }))
}
