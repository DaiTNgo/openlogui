//! Device Settings: Connect with, Address and the Browser section.

use crate::devices::settings::field;
use crate::devices::settings::field_hint;
use crate::devices::settings::section;
use crate::devices::settings::segments_of;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use super::form::draft;
use super::form::edit;
use super::form::port_of;
use super::super::browser::Note;
use super::super::browser;

/// The SSH and Telnet Port field: room for a port's five digits.
const PORT_W: f32 = 80.0; // token-ok: a port number's own width

/// Connect with: SSH, ADB, Serial, Telnet, Browser. A type not built is greyed, not
/// pickable (Add Device makes an SSH one), unless it is the saved Device's
/// own: that one keeps it (devices-review 04).
pub(super) fn connect_with(v: View, w: Ws, n: &str, d: &Device) -> View {
    let saved = w.dev.get(n).map(|s| s.kind);
    let kinds = Kind::ALL
        .iter()
        .map(|&k| {
            let n = n.to_string();
            let go = (k.built() || saved == Some(k)).then(|| Box::new(move || edit(w, &n, |d| d.set_kind(k))) as Box<dyn Fn()>);
            (k.label().to_string(), d.kind == k, format!("set-kind-{}", k.word()), go)
        })
        .collect();
    // One slim row, not a section: it has no heading and no index entry.
    let row = view().flex_row().flex_wrap().items_center().gap_2p5().pt_2().child(ui("Connect with").text_xs().text_color(theme().muted_foreground)).child(view().child(segments_of(kinds)));
    v.child(row).child(text(d.kind.help()).font_family(sans()).text_xs().text_color(theme().hint()).pt_1())
}

/// Name: the Device's label, on its own row under Connect with. Empty, Add names it after its address.
pub(super) fn name_row(v: View, w: Ws, n: &str) -> View {
    v.child(view().flex_row().pt_2p5().child(field(w, n, "Name", "set-name", false, |d| d.name.clone(), |d, s| d.name = s.to_string())))
}

/// Address (or the serial port, or the Browser's port); an ADB Device's is in `adb_section`, under the devices adb sees.
pub(super) fn address(v: View, w: Ws, n: &str, d: &Device) -> View {
    match d.kind {
        Kind::Ssh | Kind::Telnet => {
            let v = v
                .child(section("Address"))
                .child(view().flex_row().child(field_hint(w, n, if d.kind == Kind::Ssh { "Host *" } else { "Host" }, "set-host", true, "10.0.0.5 or host.example.com", |d| d.host.clone(), |d, s| d.host = s.to_string())));
            let v = match d.kind {
                Kind::Ssh => match crate::devices::ssh_fill::host_suggestions(w, n) {
                    Some(suggestions) => v.child(suggestions),
                    None => v,
                },
                _ => v,
            };
            v.child(
                view()
                    .flex_row()
                    .gap_2p5()
                    .pt_2()
                    .child(field(w, n, if d.kind == Kind::Ssh { "User *" } else { "User" }, "set-user", true, |d| d.user.clone(), |d, s| d.user = s.to_string()))
                    // Narrow, and not marked: it always has a value (the form still refuses 0).
                    .child(view().flex_row().flex_none().w(px(PORT_W)).child(field(w, n, "Port", "set-port", true, |d| d.port.to_string(), |d, s| d.port = port_of(s)))),
            )
        }
        Kind::Adb => v,
        Kind::Serial => v
            .child(section("Port"))
            .child(view().flex_row().child(field(w, n, "Port", "set-serial-port", true, |d| d.serial_port.clone(), |d, s| d.serial_port = s.to_string())))
            .child(view().flex_row().gap_2p5().pt_2().child(field(w, n, "Baud rate", "set-baud", true, |d| d.baud.to_string(), |d, s| d.baud = s.trim().parse().unwrap_or(0))).child(view().flex_1())),
        // Its program, "Open a browser" and Test follow in `browser_section`.
        Kind::Browser => v
            .child(section("Remote debugging port"))
            .child(
                view()
                    .flex_row()
                    .gap_2p5()
                    .child(field_hint(w, n, "Host", "set-host", true, "127.0.0.1", |d| d.host.clone(), |d, s| d.host = s.to_string()))
                    .child(field(w, n, "Port *", "set-port", true, |d| d.port.to_string(), |d, s| d.port = port_of(s))),
            )
            .child(open_port_warning(w, n)),
    }
}

/// The warning under a Browser's host while it is not this computer: it
/// follows the Host field (a leaf, so a keystroke does not make the form
/// again). An open debugging port is full control of the browser.
pub(super) fn open_port_warning(w: Ws, n: &str) -> View {
    let n = n.to_string();
    view().child(dynamic(move || {
        let host = draft(w, &n).map(|d| d.host).unwrap_or_default();
        if browser::is_loopback_host(&host) {
            return view();
        }
        let shown = host.trim().to_string();
        view().pt_1p5().test_id("set-browser-warning").child(
            text(format!("{shown} is not this computer. An open debugging port gives full control of the browser: every page, and every site it is signed in to. The app only reads the console, but anything that can reach the port can do more. Use it only on a network and a machine you trust."))
                .font_family(sans())
                .text_xs()
                .text_color(theme().warn_text()),
        )
    }))
}

/// A button of Settings (or a few) with what it did on the same row, right of it: nothing yet,
/// under way, done, or why not. The note takes the rest of the row, so while it says nothing no
/// room is held for it.
pub(super) fn beside(buttons: View, note: Signal<Note>, id: &str) -> View {
    let slot = view().flex_1().min_w(px(0.0)).test_id(id).child(dynamic(move || {
        let n = note.get();
        view().child(text(n.text().to_string()).font_family(sans()).text_xs().text_color(n.color()))
    }));
    view().flex_row().items_center().gap_2p5().child(view().flex_none().child(buttons)).child(slot)
}

/// Browser: the program "Open a browser" starts, the button, a note on the
/// app's own profile, and Test. Open a browser and Test use what the form
/// holds now (the draft), saved or not, and run off the UI thread.
pub(super) fn browser_section(v: View, w: Ws, n: &str) -> View {
    let opened = signal(Note::None);
    let tested = signal(Note::None);
    let (a, b) = (n.to_string(), n.to_string());
    let open = crate::devices::tab::button("Open a browser", "set-browser-open", false, move || {
        let Some(d) = draft(w, &a) else { return };
        if d.port == 0 {
            return opened.set(Note::Failed("Set the port first".to_string()));
        }
        browser::open_a_browser(w, &a, d.browser_path, d.port, opened);
    });
    let test = crate::devices::tab::button("Test", "set-browser-test", false, move || {
        let Some(d) = draft(w, &b) else { return };
        if d.port == 0 {
            return tested.set(Note::Failed("Set the port first".to_string()));
        }
        browser::test_browser(w, browser::endpoint_of(&d), tested);
    });
    let found = log_core::device::browser_launch::found().map(|p| p.display().to_string()).unwrap_or_else(|| "Chrome or Edge not found".to_string());
    v.child(section("Browser program"))
        .child(field_hint(w, n, "Path", "set-browser-path", true, &found, |d| d.browser_path.clone(), |d, s| d.browser_path = s.to_string()))
        .child(section("Open a browser"))
        .child(beside(view().flex_row().child(open), opened, "set-browser-open-result"))
        .child(profile_about())
        .child(section("Test"))
        .child(beside(view().flex_row().child(test), tested, "set-browser-test-result"))
}

/// "About the profile" under Open a browser: shut until asked for, it says what the browser Open a
/// browser starts is (a profile of its own, apart from the app, on this computer's port only) and
/// why a browser started by hand needs its own `--user-data-dir`.
pub(super) fn profile_about() -> impl IntoElement {
    let open = signal(false);
    dynamic(move || {
        let shown = open.get();
        let toggle = view().flex_row().pt_1p5().child(text_btn(if shown { "Hide" } else { "About the profile" }, "set-browser-profile-toggle", move || open.set(!open.get_untracked())));
        let mut v = view().child(toggle);
        if shown {
            v = v.child(
                text("The browser has a profile of this app’s own, kept between runs: sign in to a site once and it stays signed in. It listens on 127.0.0.1 only and runs apart from this app, so quitting the app leaves it open; one already answering on the port is used as it is. Chrome 136 and later ignore the debugging port on your default profile, so a browser you start yourself needs its own --user-data-dir.")
                    .font_family(sans())
                    .text_xs()
                    .text_color(theme().hint())
                    .pt_1p5()
                    .test_id("set-browser-profile-note"),
            );
        }
        v
    })
}
