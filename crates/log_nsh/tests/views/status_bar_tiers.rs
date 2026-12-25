//! The status bars give way by their own width, in tiers (headless, `nsh-testing`; ADR-0050,
//! status-bar-responsive 08): the Log Space bar (Static and Live) and the Device bar. Each tier is
//! checked at its narrowest width: which items show, that each is whole, inside the bar and clear of
//! the others. It also closes rows 2, 5 and 6 of `ui-tokens-layout-shift/14`: a tick of a Live count,
//! of an error count and a Line Selection move nothing that keeps its place.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const HEIGHT: f32 = 800.0;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:03.000 WARN cache miss\n\
2026-12-08 10:00:05.000 ERROR billing charge failed\n\
2026-12-08 10:00:09.000 INFO api ready\n";

/// Each tier at its narrowest width, and one width under the last threshold.
const FULL: (f32, &str) = (900.0, "Full");
const MEDIUM: (f32, &str) = (720.0, "Medium");
const NARROW: (f32, &str) = (560.0, "Narrow");
const TIGHT: (f32, &str) = (480.0, "Tight");

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}: {:?}", texts(app));
}

/// The box of `id`: left, right, width. It is on screen and nothing around it cuts it.
fn whole(app: &Headless, id: &str) -> (f32, f32, f32) {
    let l = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown: {:?}", texts(app)));
    assert!(!l.hidden && !l.clipped, "{id} is cut or hidden: {:?}", l.bounds);
    let (x, w) = (l.bounds.origin.x.0, l.bounds.size.width.0);
    assert!(w > 0.0, "{id} has no width");
    (x, x + w, w)
}

/// The accessible name of `id`.
fn name(app: &Headless, id: &str) -> String {
    app.screen().accessibility(Some(&format!("id:{id}"))).unwrap().unwrap_or_else(|| panic!("{id} has no name")).name
}

/// Makes the window as wide as gives the bar `bar` the width `want`, and checks the tier it says.
fn set_bar(app: &mut Headless, bar: &str, window: &mut f32, (want, tier): (f32, &str)) {
    // Twice: the window's other parts may give way as it narrows.
    for _ in 0..2 {
        let now = whole(app, bar).2;
        *window += want - now;
        app.set_viewport(Size { width: Points(*window), height: Points(HEIGHT) }).unwrap();
        settle(app, 250);
    }
    // The bar's width comes from its parent, whatever its items do at this tier.
    let now = whole(app, bar).2;
    assert!((now - want).abs() < 0.5, "the bar is {now} wide, not {want}");
    let said = app.screen().accessibility(Some(&format!("id:{bar}"))).unwrap().unwrap().value;
    assert_eq!(said.as_deref(), Some(tier), "at {want}");
}

/// Every item of `shown` is whole, inside the bar and clear of the others; none of `gone` shows.
fn check(app: &Headless, bar: &str, at: &str, shown: &[&str], gone: &[&str]) {
    let (left, right, _) = whole(app, bar);
    let mut boxes: Vec<(f32, f32, &str)> = shown.iter().map(|id| (whole(app, id).0, whole(app, id).1, *id)).collect();
    boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (x, end, id) in &boxes {
        assert!(*x >= left - 0.5 && *end <= right + 0.5, "{at}: {id} ({x}..{end}) overflows the bar ({left}..{right})");
    }
    for pair in boxes.windows(2) {
        assert!(pair[0].1 <= pair[1].0 + 0.5, "{at}: {} ({:?}) lies over {}", pair[0].2, pair[0], pair[1].2);
    }
    for id in gone {
        assert!(!shows(app, id), "{at}: {id} should not show");
    }
}

fn start(root: &Path) -> (Headless, f32) {
    start_on(Os::MacOs, root)
}

fn start_on(os: Os, root: &Path) -> (Headless, f32) {
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1500.0), height: Points(HEIGHT) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1000);
    (app, 1500.0)
}

fn folder(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("log_nsh_bar_tiers_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn type_in(app: &mut Headless, id: &str, text: &str) {
    app.clear(id).unwrap();
    app.type_text(id, text).unwrap();
    settle(app, 200);
}

/// A Filter that lets every line through (the bar says nothing of it), and the right dock hidden.
fn filtered_and_dock_hidden(app: &mut Headless) {
    if !shows(app, "time-from") {
        app.press_key("mod+alt+1").unwrap();
        settle(app, 200);
    }
    type_in(app, "id:time-from", "2026-12-08 00:00:00");
    app.press_key("mod+alt+b").unwrap();
    until(app, "the right dock hidden", |a| shows(a, "dock-right"));
}

fn select_two_lines(app: &mut Headless) {
    app.press("id:gutter-1").unwrap();
    app.hold_keys("shift", true).unwrap();
    app.press("id:gutter-2").unwrap();
    app.hold_keys("shift", false).unwrap();
    until(app, "two lines selected", |a| texts(a).iter().any(|t| t.starts_with("Δt") || t == "2" || t == "2 lines"));
}

/// A Static Log Space of one file.
fn static_space(tag: &str) -> (Headless, f32, PathBuf) {
    let root = folder(tag);
    let path = root.join("api.log");
    std::fs::write(&path, LOG).unwrap();
    log_nsh::set_open_path(Some(path));
    let (mut app, window) = start(&root);
    until(&mut app, "opened", |a| shows(a, "log-format"));
    (app, window, root)
}

/// A Live Log Space of a file of this Mac.
fn live_space(tag: &str) -> (Headless, f32, PathBuf) {
    live_space_on(Os::MacOs, tag)
}

fn live_space_on(os: Os, tag: &str) -> (Headless, f32, PathBuf) {
    let root = folder(tag);
    let path = root.join("here.log");
    std::fs::write(&path, LOG).unwrap();
    log_nsh::set_open_path(None);
    let (mut app, window) = start_on(os, &root);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    type_in(&mut app, "id:pk-input", &format!("{}/", root.display()));
    until(&mut app, "listed", |a| shows(a, "pk-file-here.log"));
    app.press("id:pk-file-here.log").unwrap();
    settle(&mut app, 100);
    app.press("id:pk-lhow").unwrap();
    settle(&mut app, 100);
    app.press("id:pk-lhow-follow").unwrap();
    settle(&mut app, 100);
    app.press("id:pk-open").unwrap();
    until(&mut app, "following", |a| shows(a, "live-following") && bar_says(a, "4 lines"));
    (app, window, root)
}

const LOG_KEPT: [&str; 7] = ["dock-spaces", "dock-devices", "dock-commands", "errors", "warnings", "bottom-view", "dock-right"];

/// One tier of the Log Space bar, `live` or not, with a Filter and a Line Selection.
fn log_bar_at(tier: (f32, &str), live: bool) {
    let _serial = crate::serial();
    let tag = format!("{}_{}", tier.1, if live { "live" } else { "static" });
    let (mut app, mut window, root) = if live { live_space(&tag) } else { static_space(&tag) };
    filtered_and_dock_hidden(&mut app);
    select_two_lines(&mut app);
    let state = if live { "live-state" } else { "static-state" };
    let full_names = [name(&app, state), name(&app, "log-format")];
    let following = live.then(|| name(&app, "live-following"));

    set_bar(&mut app, "statusbar", &mut window, tier);
    let at = tier.1;
    let mut shown: Vec<&str> = LOG_KEPT.to_vec();
    shown.extend([state, "info"]);
    let mut gone = vec!["filter-chip"];
    let full = tier.1 == "Full";
    let wide = full || tier.1 == "Medium";
    if full { &mut shown } else { &mut gone }.push("delta");
    if wide { &mut shown } else { &mut gone }.push("log-format");
    if live { &mut shown } else { &mut gone }.push("live-following");
    check(&app, "statusbar", at, &shown, &gone);

    // A compact item says what its full form says.
    assert_eq!(name(&app, state), full_names[0], "{at}");
    if let Some(f) = following {
        assert_eq!(name(&app, "live-following"), f, "{at}");
    }
    let info = if tier.1 == "Tight" { "2" } else { "2 lines" };
    assert_eq!(name(&app, "info"), "2 lines", "{at}: said in full at every tier");
    assert!(texts(&app).iter().any(|t| t == info), "{at}: \"lines\" goes only under Narrow: {:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn log_bar_full_static() {
    log_bar_at(FULL, false);
}

#[test]
fn log_bar_medium_static() {
    log_bar_at(MEDIUM, false);
}

#[test]
fn log_bar_narrow_static() {
    log_bar_at(NARROW, false);
}

#[test]
fn log_bar_tight_static() {
    log_bar_at(TIGHT, false);
}

#[test]
fn log_bar_full_live() {
    log_bar_at(FULL, true);
}

#[test]
fn log_bar_medium_live() {
    log_bar_at(MEDIUM, true);
}

#[test]
fn log_bar_narrow_live() {
    log_bar_at(NARROW, true);
}

#[test]
fn log_bar_tight_live() {
    log_bar_at(TIGHT, true);
}

/// A note with Undo shows its button whole, and the state makes room for it.
#[test]
fn log_bar_note_button_is_never_cut() {
    let _serial = crate::serial();
    let (mut app, mut window, root) = live_space("note");
    filtered_and_dock_hidden(&mut app);
    for tier in [NARROW, TIGHT] {
        set_bar(&mut app, "statusbar", &mut window, tier);
        // Clear the Time Range (a note with Undo), then set it again.
        app.press_key("mod+alt+1").unwrap();
        settle(&mut app, 200);
        app.press("id:time-clear").unwrap();
        settle(&mut app, 200);
        type_in(&mut app, "id:time-from", "2026-12-08 00:00:00");
        app.press_key("mod+alt+b").unwrap();
        until(&mut app, "the note", |a| shows(a, "undo") && shows(a, "dock-right"));
        set_bar(&mut app, "statusbar", &mut window, tier);
        let mut shown = LOG_KEPT.to_vec();
        shown.extend(["live-following", "toast"]);
        // Under Narrow the note's buttons, the counts and the right end take the room: the left
        // region is cut from its far end, the state with it (`status_frame`).
        if tier.1 != TIGHT.1 {
            shown.push("live-state");
        }
        check(&app, "statusbar", tier.1, &shown, &["delta", "log-format"]);
        whole(&app, "undo");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Rows 2 and 5 of ticket 14: a Live count, an error count and a Line Selection move nothing that
/// keeps its place.
#[test]
fn ticks_and_a_line_selection_move_nothing() {
    let _serial = crate::serial();
    let (mut app, mut window, root) = live_space("still");
    filtered_and_dock_hidden(&mut app);
    set_bar(&mut app, "statusbar", &mut window, FULL);
    let still = ["dock-spaces", "errors", "warnings", "live-state", "live-following", "log-format", "bottom-view", "dock-right"];
    let boxes = |app: &Headless| still.map(|id| (id, whole(app, id).0, whole(app, id).2));
    let before = boxes(&app);

    // Ten more lines, one of them an error: the line count gets a digit more, the error count ticks.
    let mut file = std::fs::OpenOptions::new().append(true).open(root.join("here.log")).unwrap();
    let more: String = (10..19).map(|s| format!("2026-12-08 10:00:{s}.000 INFO api more\n")).collect();
    write!(file, "{more}2026-12-08 10:00:30.000 ERROR billing gave up\n").unwrap();
    until(&mut app, "counted", |a| bar_says(a, "14 lines") && a.screen().count("id:errors >> text:2").unwrap_or(0) > 0);
    assert_eq!(boxes(&app), before, "a tick moved something");

    select_two_lines(&mut app);
    until(&mut app, "the Δt chip", |a| shows(a, "delta"));
    assert_eq!(boxes(&app), before, "a Line Selection moved something");
    let _ = std::fs::remove_dir_all(root);
}

/// A source unticked is said beside the state, whole at every tier: "1 source off", then "1 off" by the dot.
#[test]
fn a_source_off_is_said_at_every_tier() {
    let _serial = crate::serial();
    let (mut app, mut window, root) = live_space("source_off");
    filtered_and_dock_hidden(&mut app);
    app.press("id:live-state").unwrap();
    until(&mut app, "Sources", |a| shows(a, "live-source-here.log"));
    app.press("id:live-source-here.log").unwrap();
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| !shows(a, "live-sources-panel"));
    // The note with Undo goes after six seconds.
    settle(&mut app, 6000);
    until(&mut app, "the note went", |a| !shows(a, "undo"));
    let full_name = name(&app, "live-state");
    for (tier, said) in [(FULL, "1 source off"), (MEDIUM, "1 source off"), (NARROW, "1 off"), (TIGHT, "1 off")] {
        set_bar(&mut app, "statusbar", &mut window, tier);
        let mut shown = LOG_KEPT.to_vec();
        shown.push("live-state");
        check(&app, "statusbar", tier.1, &shown, &[]);
        assert!(texts(&app).iter().any(|t| t == said), "{}: {said}: {:?}", tier.1, texts(&app));
        assert_eq!(name(&app, "live-state"), full_name, "{}", tier.1);
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The Live state is one Tab stop, though a popover hangs from it: Enter opens Sources, Escape gives the focus back,
/// and the next stop is Watch. On Linux: the headless keyboard gives key presses to a focused view there.
#[test]
fn the_state_is_one_tab_stop() {
    let _serial = crate::serial();
    let (mut app, _, root) = live_space_on(Os::Linux, "keys");
    // Its tooltip shows while it has the keyboard focus.
    let on_state = |a: &Headless| texts(a).iter().any(|t| t.ends_with("Sources: the files this Log Space follows"));
    if !shows(&app, "time-from") {
        app.press_key("mod+alt+1").unwrap();
        settle(&mut app, 200);
    }
    type_in(&mut app, "id:time-from", "2026");
    for _ in 0..40 {
        if on_state(&app) {
            break;
        }
        app.press_key("shift+tab").unwrap();
        settle(&mut app, 120);
    }
    assert!(on_state(&app), "never focused: {:?}", texts(&app));
    app.press_key("enter").unwrap();
    until(&mut app, "Enter opens", |a| shows(a, "live-sources-panel"));
    app.press_key("escape").unwrap();
    until(&mut app, "Escape closes", |a| !shows(a, "live-sources-panel"));
    app.press_key("tab").unwrap();
    app.press_key("enter").unwrap();
    until(&mut app, "Watch is the next stop", |a| name(a, "live-watch").starts_with("Watch is on"));
    let _ = std::fs::remove_dir_all(root);
}

const DEVICE: &str = "production-api-gateway";

const DEVICE_LOG: &str = "/var/log/api/app.log";

/// A Device with a long name and address, whose files a `FakeRemote` holds.
fn seed_device(root: &Path) -> Arc<FakeRemote> {
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    let mut servers = ServerStore::default();
    servers.save(Server::new(DEVICE, "production-api-gateway-01.internal.example.com", "deployment-operator", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    // SAFETY: before `Store::load`; tests take turns (`serial`).
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut store = Store::load();
    let mut d = store.devices().into_iter().find(|d| d.name == DEVICE).unwrap();
    d.default_logs = "/var/log/api/".into();
    store.put(DEVICE, &d).unwrap();
    let fake = FakeRemote::new();
    fake.put(DEVICE_LOG, LOG);
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    fake
}

/// The Device tab of that Device, connected.
fn device_tab(tag: &str) -> (Headless, f32, PathBuf, Arc<FakeRemote>) {
    let root = folder(tag);
    let fake = seed_device(&root);
    let log = root.join("api.log");
    std::fs::write(&log, LOG).unwrap();
    log_nsh::set_open_path(Some(log));
    let (mut app, window) = start(&root);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press(&format!("id:dev-{DEVICE}")).unwrap();
    app.press(&format!("id:dev-{DEVICE}")).unwrap();
    until(&mut app, "connected", |a| texts(a).iter().any(|t| t == "Connected · 38 ms"));
    until(&mut app, "listed", |a| shows(a, "dev-file-app.log"));
    (app, window, root, fake)
}

/// Drops a file that takes long to upload, then hides the dock: the bar then has its transfers chip.
fn upload_and_hide_dock(app: &mut Headless, root: &Path, fake: &FakeRemote) {
    let local = root.join("big.bin");
    std::fs::write(&local, vec![1u8; 100]).unwrap();
    fake.set_upload_ms(60_000);
    app.drop_files("id:dev-drop-target", vec![format!("file://{}", local.display())]).unwrap();
    settle(app, 200);
    app.press("id:dev-hide-dock").unwrap();
    until(app, "the transfers chip", |a| shows(a, "dev-xchip") && shows(a, "dev-show-dock"));
}

const DEVICE_KEPT: [&str; 6] = ["dock-spaces", "dock-devices", "dock-commands", "dev-state", "dev-xchip", "dev-show-dock"];

fn device_bar_at(tier: (f32, &str)) {
    let _serial = crate::serial();
    let (mut app, mut window, root, fake) = device_tab(&format!("device_{}", tier.1));
    upload_and_hide_dock(&mut app, &root, &fake);
    let full_names = [name(&app, "dev-state"), name(&app, "dev-xchip")];
    set_bar(&mut app, "statusbar-device", &mut window, tier);
    let mut shown = DEVICE_KEPT.to_vec();
    let mut gone = vec![];
    // Under Medium the address goes, and a transfer keeps its icon and percentage only.
    let wide = matches!(tier.1, "Full" | "Medium");
    if wide { &mut shown } else { &mut gone }.push("dev-addr");
    assert_eq!(shows(&app, "dev-xnumbers"), wide, "{}: the bar and its numbers are inside dev-xchip", tier.1);
    check(&app, "statusbar-device", tier.1, &shown, &gone);
    assert_eq!([name(&app, "dev-state"), name(&app, "dev-xchip")], full_names, "{}", tier.1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn device_bar_full() {
    device_bar_at(FULL);
}

#[test]
fn device_bar_medium() {
    device_bar_at(MEDIUM);
}

#[test]
fn device_bar_narrow() {
    device_bar_at(NARROW);
}

#[test]
fn device_bar_tight() {
    device_bar_at(TIGHT);
}

#[test]
fn device_bar_note_button_is_never_cut() {
    let _serial = crate::serial();
    let (mut app, mut window, root, fake) = device_tab("device_note");
    upload_and_hide_dock(&mut app, &root, &fake);
    // Remove the Log Space of the opened file: a note with Undo. Then show the Device's tab again.
    app.press("id:dock-spaces").unwrap();
    settle(&mut app, 200);
    app.right_click("id:space-1").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Remove Log Space").unwrap();
    until(&mut app, "the note", |a| shows(a, "undo"));
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press(&format!("id:dev-{DEVICE}")).unwrap();
    until(&mut app, "the Device's bar with the note", |a| shows(a, "undo") && shows(a, "statusbar-device"));
    for tier in [NARROW, TIGHT] {
        set_bar(&mut app, "statusbar-device", &mut window, tier);
        check(&app, "statusbar-device", tier.1, &["dock-spaces", "dev-state", "toast", "dev-xchip"], &["dev-addr"]);
        whole(&app, "undo");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Row 6 of ticket 14: the state keeps no empty slot, and nothing after it moves as it says more.
/// A long reconnect text and a long address are cut with "…", not pushed over the right group.
#[test]
fn long_texts_are_cut_before_the_right_group() {
    let _serial = crate::serial();
    let (mut app, mut window, root, fake) = device_tab("long");
    upload_and_hide_dock(&mut app, &root, &fake);
    set_bar(&mut app, "statusbar-device", &mut window, MEDIUM);
    let chip = whole(&app, "dev-xchip");
    let addr = app.screen().layout("id:dev-addr").unwrap().unwrap().bounds;
    assert!(addr.origin.x.0 + addr.size.width.0 <= chip.0, "the address lies over the transfer: {addr:?} {chip:?}");
    check(&app, "statusbar-device", "Medium", &DEVICE_KEPT, &[]);
    let _ = std::fs::remove_dir_all(root);
}

/// A long reconnect text is cut with "…" inside the bar: it lies over nothing and pushes nothing.
#[test]
fn a_long_reconnect_text_is_cut() {
    let _serial = crate::serial();
    let root = folder("reconnect");
    let fake = seed_device(&root);
    log_nsh::set_open_path(None);
    let (mut app, mut window) = start(&root);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    type_in(&mut app, "id:pk-input", DEVICE);
    until(&mut app, "listed", |a| shows(a, "pk-rfile-app.log"));
    settle(&mut app, 300);
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| shows(a, "live-following"));
    app.press_key("mod+alt+b").unwrap();
    until(&mut app, "the right dock hidden", |a| shows(a, "dock-right"));
    fake.lose(DEVICE_LOG);
    until(&mut app, "reconnecting", |a| texts(a).iter().any(|t| t.starts_with("Reconnecting ")));
    set_bar(&mut app, "statusbar", &mut window, FULL);
    let natural = whole(&app, "live-state").2;
    set_bar(&mut app, "statusbar", &mut window, MEDIUM);
    let mut shown = LOG_KEPT.to_vec();
    shown.extend(["live-state", "log-format"]);
    check(&app, "statusbar", "Medium", &shown, &["delta"]);
    let cut = whole(&app, "live-state").2;
    assert!(cut < natural, "the text is not cut: {cut} of {natural}");
    let _ = std::fs::remove_dir_all(root);
}
