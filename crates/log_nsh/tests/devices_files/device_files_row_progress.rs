//! Transfer Rows: a Transfer shown on the rows of Device Files. An upload adds a row at once, a
//! download marks its source, × cancels, a failure offers Retry, and no row changes its height.
//! Headless (`nsh-testing`), over a `FakeRemote`.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::prelude::AccessibilityRole;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 6 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..120 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", app.screen().texts());
}

fn height(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds.size.height.0
}

fn uri(p: &Path) -> String {
    format!("file://{}", p.display())
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/srv/app/".into();
    store.put("prod-2", &p2).unwrap();
}

#[test]
fn a_transfer_shows_on_its_row_in_files() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_row_progress_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    seed(&root);
    std::fs::create_dir_all(root.join("downloads")).unwrap();
    let fake = FakeRemote::new();
    fake.put("/srv/app/app.log", "a\n");
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "listed", |a| shows(a, "id:dev-file-app.log"));
    let rows = height(&app, "dev-file-app.log");
    let local = root.join("local");
    std::fs::create_dir_all(&local).unwrap();
    let file = |name: &str| {
        let p = local.join(name);
        std::fs::write(&p, vec![1u8; 100]).unwrap();
        uri(&p)
    };

    // ---- An upload has its row at once; × cancels it and the row goes.
    fake.set_upload_ms(1500);
    app.drop_files("id:dev-drop-target", vec![file("new.bin")]).unwrap();
    until(&mut app, "its row", |a| shows(a, "id:dev-row-bar-new.bin"));
    assert_eq!(height(&app, "dev-xrow-new.bin"), rows);
    let bar = app.screen().accessibility(Some("id:dev-row-bar-new.bin")).unwrap().expect("the bar");
    assert_eq!(bar.role, Some(AccessibilityRole::Progressbar));
    assert!(bar.label.as_deref().is_some_and(|l| l.starts_with("Uploading new.bin, ") && l.ends_with(" percent")), "{:?}", bar.label);
    app.press("id:dev-row-cancel-new.bin").unwrap();
    until(&mut app, "cancelled", |a| !shows(a, "id:dev-xrow-new.bin"));
    assert!(!fake.has("/srv/app/new.bin"));

    // ---- Done: the row is the file's own, with a check for a moment, at the same height.
    fake.set_upload_ms(400);
    app.drop_files("id:dev-drop-target", vec![file("ok.bin")]).unwrap();
    until(&mut app, "done", |a| shows(a, "id:dev-file-ok.bin") && shows(a, "id:dev-row-done-ok.bin"));
    assert!(!shows(&app, "id:dev-row-bar-ok.bin") && !shows(&app, "id:dev-xrow-ok.bin"));
    assert_eq!(height(&app, "dev-file-ok.bin"), rows);
    until(&mut app, "the check goes", |a| !shows(a, "id:dev-row-done-ok.bin"));

    // ---- A download marks its source row.
    app.press("id:dev-more-ok.bin").unwrap();
    app.press("id:dev-m-download").unwrap();
    until(&mut app, "downloaded", |a| shows(a, "id:dev-row-done-ok.bin"));
    assert_eq!(height(&app, "dev-file-ok.bin"), rows);

    // ---- A failure: a warning and Retry on the row; Retry copies it.
    fake.cut_uploads(true);
    app.drop_files("id:dev-drop-target", vec![file("bad.bin")]).unwrap();
    until(&mut app, "failed", |a| shows(a, "id:dev-row-error-bad.bin") && shows(a, "id:dev-row-retry-bad.bin"));
    assert_eq!(height(&app, "dev-xrow-bad.bin"), rows);
    fake.cut_uploads(false);
    app.press("id:dev-row-retry-bad.bin").unwrap();
    until(&mut app, "retried", |_| fake.has("/srv/app/bad.bin"));

    // ---- More than 20 files in one upload: one row for them.
    fake.set_upload_ms(800);
    let many: Vec<String> = (1..=21).map(|i| file(&format!("m{i}.bin"))).collect();
    app.drop_files("id:dev-drop-target", many).unwrap();
    until(&mut app, "one row", |a| shows(a, "id:dev-xrow-batch"));
    assert!(!shows(&app, "id:dev-xrow-m1.bin"));
    assert_eq!(height(&app, "dev-xrow-batch"), rows);
    app.press("id:dev-row-cancel-batch").unwrap();
    until(&mut app, "all cancelled", |a| !shows(a, "id:dev-xrow-batch"));

    let _ = std::fs::remove_dir_all(&root);
}
