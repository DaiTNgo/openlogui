//! Names from the user have no bound (responsive-and-hints 04; headless, `nsh-testing`): with names of
//! 120 characters, at 720 and 1280 pt wide, the picker's sentence, Device Settings and the command
//! page keep their controls inside the window and apart. Its own test binary: the config folder and
//! the fake are per process.

use log_core::adb::DeviceState;
use log_core::device::{self, FakeRemote};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const WIDTHS: [f32; 2] = [720.0, 1280.0];
const HEIGHT: f32 = 900.0;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The left and right edge of `id` on screen.
fn span(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0)
}

/// Every id ends inside the window.
fn inside(app: &Headless, ids: &[&str], width: f32) {
    for id in ids {
        let (left, right) = span(app, id);
        assert!(left >= 0.0 && right <= width + 0.5, "{id} at {width}: {left}..{right}");
    }
}

fn resize(app: &mut Headless, width: f32) {
    app.set_viewport(Size { width: Points(width), height: Points(HEIGHT) }).unwrap();
    settle(app, 300);
}

#[test]
fn names_of_120_characters_keep_the_controls_in_the_window() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_long_names_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    let name = "n".repeat(120);
    let host = format!("{}.example.com", "h".repeat(108));
    let file = root.join(format!("{}.log", "f".repeat(116)));
    std::fs::create_dir_all(cfg.join("command-sets")).unwrap();
    std::fs::write(&file, "2026-12-08 09:00:00.000 INFO one\n").unwrap();
    // A Set of a long name, used in the Project the test runs in.
    let project = std::env::current_dir().unwrap();
    std::fs::write(cfg.join("command-sets").join(format!("{name}.toml")), format!("projects = [\"{}\"]\n\n[[command]]\nname = \"disk\"\nrun = \"df -h\"\n", project.display())).unwrap();
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new(&name, &host, "deploy", agent)).unwrap();
    servers.save_to(&cfg.join("servers.json")).unwrap();
    // SAFETY: under `serial()`, before the engine starts.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg);
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N", &name, DeviceState::Device)]));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(WIDTHS[1]), height: Points(HEIGHT) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);

    // ---- The picker's sentence: "Open <file> in <Log Space>".
    app.press("id:open-files").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pk-input", &file.display().to_string()).unwrap();
    settle(&mut app, 300);
    for width in WIDTHS {
        resize(&mut app, width);
        inside(&app, &["pk-lhow", "pk-into", "pk-open"], width);
        assert!(span(&app, "pk-into").1 <= span(&app, "pk-open").0 + 0.5, "the target ends before Open at {width}");
    }
    app.press_at("id:picker-backdrop", point(Points(10.0), Points(10.0))).unwrap();
    settle(&mut app, 200);

    // ---- Device Settings: the route line, the Agents line, the foot and the Remove question.
    resize(&mut app, WIDTHS[1]);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press(&format!("id:dev-{name}")).unwrap();
    until(&mut app, "its Settings", |a| shows(a, "id:dev-settings"));
    app.press("id:set-delete").unwrap();
    settle(&mut app, 200);
    for width in WIDTHS {
        resize(&mut app, width);
        inside(&app, &["set-route", "set-agents-line", "dev-delete-go", "dev-delete-cancel", "set-save", "set-test-result"], width);
        assert!(span(&app, "set-test-result").1 <= span(&app, "set-save").0 + 0.5, "the Test's words end before Save at {width}");
    }
    app.press("id:dev-delete-cancel").unwrap();
    settle(&mut app, 200);

    // ---- ADB: a found device's row, its model 120 characters.
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the found device", |a| shows(a, "id:set-adb-found-R58N"));
    for width in WIDTHS {
        resize(&mut app, width);
        inside(&app, &["set-adb-found-R58N", "set-save"], width);
    }

    // ---- The command page: a Set of a long name leaves Edit | Result, Run and More in the window.
    resize(&mut app, WIDTHS[1]);
    app.press("id:dock-commands").unwrap();
    until(&mut app, "the command", |a| shows(a, "id:cmds-row-disk"));
    app.press("id:cmds-row-disk").unwrap();
    until(&mut app, "its page", |a| shows(a, "id:page-command"));
    for width in WIDTHS {
        resize(&mut app, width);
        inside(&app, &["cmd-saved", "cmd-view", "cmd-try", "cmd-more"], width);
    }
    let _ = std::fs::remove_dir_all(&root);
}
