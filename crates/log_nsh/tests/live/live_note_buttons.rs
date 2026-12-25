//! Notes that name a next step have the button that does it (ADR-0054; headless, `nsh-testing`): the Full Read Limit
//! ("Open in full…"), Files per Live Glob ("Change the limit") and an Archive picked to be followed ("Open it").

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    shows(app, &format!("label:{t}"))
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 5 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The note `said` shows with the button `label`, which is pressed.
fn press_note(app: &mut Headless, said: &str, label: &str) {
    until(app, said, |a| has_part(a, said) && shows(a, "id:toast-action"));
    assert!(texts(app).iter().any(|t| t == label), "{label}: {:?}", texts(app));
    app.press("id:toast-action").unwrap();
    settle(app, 200);
}

fn lines(n: usize) -> String {
    (0..n).map(|i| format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60, i % 60)).collect()
}

/// The app over a `FakeRemote` with the Device prod-2, and the folder of the run.
fn start(name: &str, settings: &str) -> (Headless, Arc<FakeRemote>, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        std::env::set_var("LOG_NSH_LOAD_MORE_STEP", "10");
        // Globs look for new files every second.
        std::env::set_var("LOG_NSH_GLOB_SCAN", "1");
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    store.put("prod-2", &p2).unwrap();
    std::fs::write(root.join("cfg/settings.tsv"), settings).unwrap();
    let fake = FakeRemote::new();
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    (app, fake, root)
}

fn follow(app: &mut Headless, q: &str, listed: impl Fn(&Headless) -> bool) {
    app.press_key("mod+o").unwrap();
    settle(app, 150);
    app.type_text("id:pk-input", q).unwrap();
    until(app, "listed", listed);
    app.press("id:pk-follow").unwrap();
}

#[test]
fn the_full_read_limit_offers_to_open_the_file_in_full() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("note_full", "liveWindow\t20\nfullRead\t35\n");
    const APP: &str = "/var/log/api/app.log";
    fake.put(APP, &lines(50));
    follow(&mut app, &format!("prod-2:{APP}"), |a| shows(a, "id:pk-rfile-app.log"));
    until(&mut app, "the Live Window", |a| bar_says(a, "20 lines"));
    app.press("id:live-load-more").unwrap();
    until(&mut app, "10 more", |a| bar_says(a, "30 lines"));
    app.press("id:live-load-more").unwrap();
    until(&mut app, "as many as the limit", |a| bar_says(a, "35 lines"));

    // The strip has no Load more now; the Command is still there.
    app.press_key("mod+k").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pal-input", "Load more").unwrap();
    settle(&mut app, 200);
    app.press("id:pal-live-load_more").unwrap();
    press_note(&mut app, "holds the Full Read Limit", "Open in full…");
    until(&mut app, "the whole file, a copy", |a| bar_says(a, "50 lines"));
    assert_eq!(fake.downloads.lock().unwrap().clone(), vec![APP.to_string()]);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn files_that_wait_for_a_live_glob_lead_to_its_setting() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("note_glob", "globFiles\t2\n");
    for i in 1..=3 {
        fake.put(&format!("/var/log/glob/app-{i}.log"), &lines(i));
    }
    follow(&mut app, "prod-2:/var/log/glob/*.log", |a| has_part(a, "*.log — 2 files now"));
    press_note(&mut app, "1 more file of", "Change the limit");
    until(&mut app, "its row in Settings", |a| shows(a, "id:row-globFiles"));
    assert_eq!(app.screen().input_text("id:set-globFiles-input"), Ok(Some("2")));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// `name.tar.gz` in `dir`, holding `name.log` of `n` lines (and none of the `._` files macOS adds).
fn archive(dir: &Path, name: &str, n: usize) -> PathBuf {
    let stage = dir.join("stage");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(stage.join(format!("{name}.log")), lines(n)).unwrap();
    let to = dir.join(format!("{name}.tar.gz"));
    let ok = std::process::Command::new("tar").env("COPYFILE_DISABLE", "1").current_dir(&stage).arg("-czf").arg(&to).arg(format!("{name}.log")).status().is_ok_and(|s| s.success());
    assert!(ok, "tar(1) makes {}", to.display());
    to
}

#[test]
fn an_archive_picked_to_be_followed_opens_from_the_note() {
    let _serial = crate::serial();
    let (mut app, _fake, root) = start("note_archive", "");
    let picked = archive(&root, "build", 7);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.press("id:pk-start-follow").unwrap();
    settle(&mut app, 100);
    app.on_open_dialog(vec![picked]).unwrap();
    app.press("id:pk-browse").unwrap();
    press_note(&mut app, "An archive opens in a Static Log Space only", "Open it");
    until(&mut app, "its file is read", |a| bar_says(a, "7 lines"));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
