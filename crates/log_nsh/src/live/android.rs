//! "Android devices" in the Open picker (openspec adb-logcat, decision 9):
//! the devices adb sees, live, each with its App and "Follow logcat". One
//! press reuses the saved ADB Device of that serial or saves one named
//! after the model, connects it (its steps on the row, waiting for Allow),
//! and follows its Logcat into the picker's target.

use nsh_icon_lucide::Lucide;
use crate::devices::logcat_advanced::{self as adv_ui, AdvState, Reads};
use log_core::device::{AdbHost, Device, Follow, Kind, LogcatSpec, Store};
use crate::devices::Conn;
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use log_core::adb::advanced::LogcatAdvanced;
use log_core::adb::{DeviceState, Found};
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::collections::{HashMap, HashSet};

/// The Android part of the picker.
#[derive(Clone, Copy)]
pub struct AndroidState {
    /// What adb sees (None: not asked yet; Err: no server and no program).
    pub found: Signal<Option<Result<Vec<Found>, String>>>,
    /// The App typed on each row (several, separated by commas), by serial.
    pub apps: Signal<HashMap<String, String>>,
    /// The Advanced options typed on each row, and whether its Advanced… part
    /// is unfolded, by serial (what a row starts with: its Device's defaults).
    pub advanced: Signal<HashMap<String, (LogcatAdvanced, bool)>>,
    /// The serials whose row has the kernel buffer ticked (off by default).
    pub kernel: Signal<std::collections::HashSet<String>>,
    /// A Logcat waiting for its Device to connect: (Device, Logcat, into).
    pub waiting: Signal<Option<(String, LogcatSpec, Option<u64>)>>,
    /// The picker's discovery runs (one at a time).
    tracking: Signal<bool>,
    /// What each other adb server (one an ADB Device goes through: an SSH Device's, one at an
    /// address) sees, by the server's name (`lab-box`, `10.0.0.9:5037`).
    pub others: Signal<HashMap<String, Result<Vec<Found>, String>>>,
    /// The other servers being followed now.
    tracking_others: Signal<HashSet<String>>,
}

impl AndroidState {
    pub fn new() -> Self {
        AndroidState { found: signal(None), apps: signal(HashMap::new()), advanced: signal(HashMap::new()), kernel: signal(Default::default()), waiting: signal(None), tracking: signal(false), others: signal(HashMap::new()), tracking_others: signal(HashSet::new()) }
    }
}

impl Default for AndroidState {
    fn default() -> Self {
        Self::new()
    }
}

/// The saved ADB Device of `serial`: the same serial, or a Wi-Fi device
/// adb names by mDNS (`adb-<serial>-xxxx._adb-tls-connect._tcp`).
#[cfg(test)]
pub fn saved_of<'a>(devices: &'a [Device], serial: &str) -> Option<&'a Device> {
    saved_on(devices, serial, &AdbHost::Local)
}

/// [`saved_of`] among the ADB Devices that go through the adb server `on`: a serial is a device
/// of one server.
pub fn saved_on<'a>(devices: &'a [Device], serial: &str, on: &AdbHost) -> Option<&'a Device> {
    devices.iter().filter(|d| d.kind == Kind::Adb && d.adb_server == *on).find(|d| {
        let s = d.adb_serial.trim();
        !s.is_empty() && (s == serial || serial.starts_with(&format!("adb-{s}-")))
    })
}

/// Starts following what adb sees while the picker is open, and follows
/// a waiting Logcat once its Device is connected.
pub fn install(w: Ws) {
    let a = w.live.android;
    effect(move || {
        if !w.pk.open().get() || a.tracking.get_untracked() {
            return;
        }
        let Some(mut rx) = log_core::device::remote().discover(&log_core::device::AdbHost::Local) else { return };
        a.tracking.set(true);
        spawn(async move {
            while let Some(list) = rx.recv().await {
                if !w.pk.open().get_untracked() {
                    break;
                }
                a.found.set(Some(list));
            }
            a.tracking.set(false);
        });
    });
    // The other adb servers a saved ADB Device goes through, while the picker is open: an SSH
    // Device's only while it is connected (the picker never connects it), an address's always.
    effect(move || {
        if !w.pk.open().get() {
            return;
        }
        for on in other_servers(w) {
            let Some(key) = on.name() else { continue };
            if a.tracking_others.with_untracked(|t| t.contains(&key)) {
                continue;
            }
            let Some(mut rx) = log_core::device::remote().discover(&on) else { continue };
            a.tracking_others.update(|t| {
                t.insert(key.clone());
            });
            spawn(async move {
                while let Some(list) = rx.recv().await {
                    if !w.pk.open().get_untracked() {
                        break;
                    }
                    let (k, list) = (key.clone(), list);
                    a.others.update(move |m| {
                        m.insert(k, list);
                    });
                }
                a.tracking_others.update(|t| {
                    t.remove(&key);
                });
            });
        }
    });
    // The Device of a waiting Logcat connected: follow it; it failed: stop waiting.
    effect(move || {
        let Some((device, spec, into)) = a.waiting.get() else { return };
        let conn = w.dev.rt().with(|m| m.get(&device).map(|r| r.conn)).unwrap_or_default();
        match conn {
            Conn::On => {
                a.waiting.set(None);
                crate::live::follow(w, &device, vec![Follow::Logcat(spec)], into, None);
                crate::files::picker::actions::close_picker(w);
            }
            Conn::Off if !w.dev.rt_with(&device, |rt| rt.error.is_empty()) => a.waiting.set(None),
            _ => {}
        }
    });
}

/// The adb servers other than This Computer's that a saved ADB Device goes through, each once,
/// that the picker may ask: an SSH Device's while it is connected, an address's always.
fn other_servers(w: Ws) -> Vec<AdbHost> {
    let mut out: Vec<AdbHost> = Vec::new();
    for d in w.dev.list().get().into_iter().filter(|d| d.kind == Kind::Adb) {
        let ok = match &d.adb_server {
            AdbHost::Local => false,
            AdbHost::Ssh { device } => w.dev.rt().with(|m| m.get(device).map(|r| r.conn)) == Some(Conn::On),
            AdbHost::Address { .. } => true,
        };
        if ok && !out.contains(&d.adb_server) {
            out.push(d.adb_server.clone());
        }
    }
    out
}

/// "Follow logcat" on the row of `f` of the server `on`: the saved Device of that server (or a
/// new one going through it), connected, then its Logcat with the row's App.
pub fn follow_logcat(w: Ws, f: &Found, on: &AdbHost) {
    let devices = w.dev.list().get_untracked();
    let name = match saved_on(&devices, &f.serial, on) {
        Some(d) => d.name.clone(),
        None => match save_new(f, on) {
            Ok(n) => {
                w.dev.reload();
                n
            }
            Err(e) => return w.say(format!("Could not save the device: {e}")),
        },
    };
    let Some(d) = w.dev.get(&name) else { return };
    let app = w.live.android.apps.with_untracked(|m| m.get(&f.serial).cloned()).unwrap_or_else(|| d.app().to_string());
    // The row's Advanced options, else the Device's: with apps, a layout that has no pid is not followed.
    let advanced = w.live.android.advanced.with_untracked(|m| m.get(&f.serial).map(|(a, _)| a.clone())).unwrap_or_else(|| d.logcat_advanced.clone());
    let packages = log_core::device::adb::parse_packages(&app);
    if let Some(why) = adv_ui::blocked_by(&advanced, "", &packages) {
        return w.say(format!("Not followed: {why}"));
    }
    let kernel = w.live.android.kernel.with_untracked(|k| k.contains(&f.serial));
    let spec = LogcatSpec { buffers: with_kernel(&d.logcat_buffers, kernel), packages, advanced };
    let into = w.pk.into().get_untracked().filter(|id| crate::live::spaces(w).iter().any(|(i, _)| i == id));
    if w.dev.rt_of(&name).conn == Conn::On {
        crate::live::follow(w, &name, vec![Follow::Logcat(spec)], into, None);
        crate::files::picker::actions::close_picker(w);
        return;
    }
    w.live.android.waiting.set(Some((name.clone(), spec, into)));
    crate::devices::connect_quiet(w, &name);
}

/// `buffers` (none: the defaults) with the kernel buffer on or off, in the usual order;
/// the defaults stay empty.
pub fn with_kernel(buffers: &[String], kernel: bool) -> Vec<String> {
    let mut all: Vec<String> = if buffers.is_empty() { log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect() } else { buffers.to_vec() };
    all.retain(|b| b != "kernel");
    if kernel {
        all.push("kernel".to_string());
    }
    let ordered: Vec<String> = crate::devices::adb_app::BUFFERS.iter().filter(|b| all.iter().any(|x| x == *b)).map(|s| s.to_string()).collect();
    if ordered.iter().map(String::as_str).eq(log_core::device::adb::DEFAULT_BUFFERS) { Vec::new() } else { ordered }
}

/// "Open last boot's log": the Logcat `spec` of `device` read once from the
/// last boot (`logcat -L -d`, decision 16), a source of its own in the Log Space
/// `into` (or a new one); never kept, never run again.
pub fn open_last_boot(w: Ws, device: &str, spec: LogcatSpec, into: Option<u64>) {
    crate::live::follow_with(w, device, vec![(Follow::LastBoot(spec), None)], into, None, false);
}

/// A new ADB Device for `f`: named after its model (`pixel-7`, `pixel-7 2`
/// when taken), its serial, the Logcat's defaults. Its name.
fn save_new(f: &Found, on: &AdbHost) -> Result<String, String> {
    let mut store = Store::load();
    let base = log_core::adb::devices::device_name_from_model(&f.display_model());
    let name = store.free_name(if base.is_empty() { "android" } else { &base });
    let mut d = Device::new(&name, Kind::Adb);
    d.adb_serial = f.serial.clone();
    d.adb_server = on.clone();
    store.put(&name, &d)?;
    crate::commands::android::device_saved(Kind::Adb);
    Ok(name)
}

/// The picker's "Android devices" parts: This Computer's, shown when its adb answers or an ADB
/// Device going through it is saved, then one for each other adb server that an ADB Device goes
/// through and that answers ("Android devices on lab-box", "Android devices at 10.0.0.9:5037").
pub fn part(w: Ws) -> View {
    let mut v = view().child(part_of(w, &AdbHost::Local));
    let others = w.live.android.others.get();
    for on in other_servers(w) {
        let Some(key) = on.name() else { continue };
        // Listed only while it answers.
        if matches!(others.get(&key), Some(Ok(_))) {
            v = v.child(part_of(w, &on));
        }
    }
    v
}

/// What a part is titled: "Android devices", "Android devices on lab-box".
pub fn part_title(on: &AdbHost) -> String {
    match on.on_words() {
        Some(words) => format!("Android devices {words}"),
        None => "Android devices".to_string(),
    }
}

/// One server's part.
fn part_of(w: Ws, on: &AdbHost) -> View {
    let a = w.live.android;
    let found: Option<Result<Vec<Found>, String>> = match on.name() {
        None => a.found.get(),
        Some(key) => a.others.with(|m| m.get(&key).cloned()),
    };
    let saved: Vec<Device> = w.dev.list().get().into_iter().filter(|d| d.kind == Kind::Adb && d.adb_server == *on).collect();
    let list = match &found {
        Some(Ok(l)) => l.clone(),
        _ => Vec::new(),
    };
    let title = part_title(on);
    let tid = match on.name() {
        None => "pk-android".to_string(),
        Some(key) => format!("pk-android-{key}"),
    };
    if !matches!(found, Some(Ok(_))) && saved.is_empty() {
        // No server and nothing saved: the part says why only once adb was looked for.
        return match found {
            Some(Err(e)) => view().child(crate::live::open_picker::head(title)).child(line(e, theme().hint(), "pk-android-none")),
            _ => view(),
        };
    }
    let mut v = view().test_id(&tid).child(crate::live::open_picker::head(title));
    if let Some(Err(e)) = &found {
        v = v.child(line(e.clone(), theme().hint(), "pk-android-none"));
    } else if list.is_empty() {
        v = v.child(line("adb sees no device. Plug one in with USB debugging on, or pair one over Wi-Fi.".into(), theme().hint(), "pk-android-empty"));
    }
    for f in list {
        v = v.child(row(w, f, &saved, on));
    }
    // Saved Devices adb does not see now: greyed.
    let seen: Vec<String> = match &found {
        Some(Ok(l)) => l.iter().map(|f| f.serial.clone()).collect(),
        _ => Vec::new(),
    };
    for d in saved.iter().filter(|d| !seen.iter().any(|s| saved_of_any(std::slice::from_ref(*d), s).is_some())) {
        v = v.child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3p5()
                .h(px(size::FIELD_H))
                .opacity(alpha::DIM)
                .test_id(&format!("pk-android-saved-{}", d.name))
                .child(icon(crate::devices::dock::kind_icon(Kind::Adb), size::ICON).text_color(theme().hint()))
                .child(mono(d.name.clone()).text_xs().text_color(theme().foreground))
                .child(ui("not plugged in").text_xs().text_color(theme().faint())),
        );
    }
    v
}

/// [`saved_of`] for devices already chosen for one server (whatever their server field says).
fn saved_of_any<'a>(devices: &'a [Device], serial: &str) -> Option<&'a Device> {
    devices.iter().find(|d| {
        let s = d.adb_serial.trim();
        d.kind == Kind::Adb && !s.is_empty() && (s == serial || serial.starts_with(&format!("adb-{s}-")))
    })
}

fn line(t: String, color: AdaptiveColor, id: &str) -> View {
    view().px_3p5().py_1().test_id(id).child(text(t).font_family(sans()).text_xs().text_color(color))
}

/// The kernel buffer's tick on a row (off by default): its lines belong to no app.
fn kernel_tick(w: Ws, serial: &str) -> View {
    let a = w.live.android;
    let s = serial.to_string();
    let id = format!("pk-android-kernel-{serial}");
    let flip = press_of(move || {
        a.kernel.update(|k| {
            if !k.remove(&s) {
                k.insert(s.clone());
            }
        })
    });
    row_btn()
        .gap_1()
        .px_1p5()
        .py_1()
        .label("Read the kernel buffer")
        .tooltip(crate::kit::overlay::tip("Read the kernel buffer too: many phones keep none"))
        .test_id(&id)
        .on_press(run_of(&flip))
        .child(dynamic({
            let s = serial.to_string();
            move || checkbox_in_row(a.kernel.with(|k| k.contains(&s)), size::ICON, theme().primary, Lucide::Check, "Read the kernel buffer", &flip)
        }))
        .child(mono("kernel").text_xs().text_color(theme().fg_2()))
}

/// One device adb sees: model, how it is reached, its state, the App, Follow logcat.
fn row(w: Ws, f: Found, saved: &[Device], on: &AdbHost) -> View {
    let on = on.clone();
    let a = w.live.android;
    let serial = f.serial.clone();
    let mine = saved_of_any(saved, &serial).map(|d| d.name.clone());
    let start = a.apps.with_untracked(|m| m.get(&serial).cloned()).or_else(|| mine.as_ref().and_then(|n| saved.iter().find(|d| &d.name == n)).map(|d| d.app().to_string())).unwrap_or_default();
    let app = signal(start);
    // The Advanced… part (folded): what the row typed, else its Device's defaults.
    let saved_dev = saved_of_any(saved, &serial);
    let (start_adv, open) = a.advanced.with_untracked(|m| m.get(&serial).cloned()).unwrap_or_else(|| (saved_dev.map(|d| d.logcat_advanced.clone()).unwrap_or_default(), false));
    let adv = AdvState::new();
    adv.load(&start_adv);
    adv.open.set(open);
    let s2 = serial.clone();
    let make_field = move || {
        let s2 = s2.clone();
        view().child(
            input()
            .w(px(220.0))  // token-ok: the width of the field
            .h(px(size::BTN_SM))
            .px_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme().border)
            .bg(theme().background)
            .font_family(crate::kit::mono_family())
            .text_xs()
            .placeholder("Every app")
            .label("App")
            .value(app)
            .on_change({
                let s2 = s2.clone();
                move |s: &str| {
                    app.set(s.to_string());
                    let (k, v) = (s2.clone(), s.to_string());
                    a.apps.update(|m| {
                        m.insert(k, v);
                    });
                }
            })
            .test_id(&format!("pk-android-app-{s2}")),
        )
    };
    // Greyed, never hidden, while the layout has no pid on its lines.
    let field = adv_ui::app_greyed(adv, &format!("pk-android-app-{serial}"), make_field);
    let ready = f.state == DeviceState::Device;
    // Follow logcat is off (dimmed, its tooltip says why) while an option is refused or apps have no pid to go by.
    let (f3, s3) = (f.clone(), serial.clone());
    let can_press = ready || matches!(f.state, DeviceState::Unauthorized);
    let follow = dynamic(move || {
        let why = adv.blocked(&log_core::device::adb::parse_packages(&app.get()));
        let (f4, press_why, id, on) = (f3.clone(), why.clone(), format!("pk-android-follow-{s3}"), on.clone());
        let mut v = view().opacity(if why.is_none() && can_press { 1.0 } else { alpha::DIM });
        if let Some(why) = why {
            v = v.label(why.clone()).tooltip(crate::kit::overlay::tip(why)).test_id(&format!("{id}-greyed"));
        }
        v.child(crate::devices::tab::button(
            "Follow logcat",
            &id,
            true,
            move || match &press_why {
                Some(why) => w.say(format!("Not followed: {why}")),
                None => follow_logcat(w, &f4, &on),
            },
        ))
    });
    // The part's own row, under the device's: Advanced… and its fields.
    let device_buffers = saved_dev.map(|d| d.logcat_buffers.clone()).unwrap_or_default();
    let buffers = LogcatSpec { buffers: with_kernel(&device_buffers, a.kernel.with_untracked(|k| k.contains(&serial))), ..Default::default() }.buffers_arg();
    let window = crate::live::limits(w).window.min(u32::MAX as usize) as u32;
    let reads = mine.as_ref().map(|n| Reads::of(w, n)).unwrap_or_default();
    let s4 = serial.clone();
    let advanced = view().px_3p5().pb_1().child(adv_ui::part(
        adv,
        &format!("pk-android-adv-{serial}"),
        reads,
        move |x: &LogcatAdvanced| adv_ui::runs_line(&buffers, window, x),
        move || {
            let k = s4.clone();
            a.advanced.update(|m| {
                m.insert(k, (adv.get_untracked(), adv.open.get_untracked()));
            });
        },
    ));
    let state = if ready { f.reach.label().to_string() } else { format!("{} · {}", f.reach.label(), f.state.words()) };
    // Its Device connecting for a Follow: the steps under the row.
    let steps = dynamic(move || {
        let waiting = a.waiting.get();
        let Some(n) = mine.clone().filter(|n| waiting.as_ref().is_some_and(|(d, _, _)| d == n)) else { return view() };
        let (steps, error) = w.dev.rt_with(&n, |rt| (rt.steps.clone(), rt.error.clone()));
        let mut col = view().px_3p5().pb_1().gap_0p5().test_id(&format!("pk-android-steps-{n}"));
        if let Some(last) = steps.last() {
            col = col.child(mono(last.clone()).text_xs().text_color(theme().hint()));
        }
        if !error.is_empty() {
            col = col.child(mono(error).text_xs().text_color(theme().destructive));
        }
        col
    });
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3p5()
                .h(px(size::FIELD_H))
                .test_id(&format!("pk-android-{serial}"))
                .child(icon(crate::devices::dock::kind_icon(Kind::Adb), size::ICON).text_color(theme().hint()))
                .child(ui(f.display_model()).text_xs().text_color(theme().foreground))
                .child(mono(state).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().faint()))
                .child(field)
                .child(kernel_tick(w, &serial))
                .child(follow),
        )
        .child(advanced)
        .child(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_found_again_by_serial_or_its_mdns_name() {
        let mut usb = Device::new("pixel-7", Kind::Adb);
        usb.adb_serial = "R58N12".into();
        let mut ssh = Device::new("box", Kind::Ssh);
        ssh.adb_serial = "R58N12".into();
        let list = vec![ssh, usb];
        assert_eq!(saved_of(&list, "R58N12").map(|d| d.name.as_str()), Some("pixel-7"));
        assert_eq!(saved_of(&list, "adb-R58N12-AbCd._adb-tls-connect._tcp").map(|d| d.name.as_str()), Some("pixel-7"));
        assert!(saved_of(&list, "emulator-5554").is_none());
    }
}
