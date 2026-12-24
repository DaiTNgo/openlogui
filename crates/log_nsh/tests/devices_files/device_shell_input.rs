//! What goes into the Device Shell (headless, `nsh-testing`, over a `FakeRemote` whose Shell the
//! test plays: it prints what the test says and notes what it is sent). Coming back to the tab types
//! nothing, and a new Shell shows nothing of the old one.

use log_core::device::{self, ConnEvent, Device, FakeRemote, FileEntry, Remote, Shell, ShellIn, Store, Wrote};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// A [`FakeRemote`] with Shells the test plays, the first one numbered 0.
struct Played {
    fake: Arc<FakeRemote>,
    /// What each Shell prints to; None: it ended.
    outs: Mutex<Vec<Option<mpsc::UnboundedSender<Vec<u8>>>>>,
    /// What each Shell was sent, as text.
    got: Arc<Mutex<Vec<String>>>,
    /// Connecting asks a code first, and asks the terminal two things with it.
    asks: AtomicBool,
    answers: Arc<Mutex<Vec<String>>>,
}

impl Played {
    fn print(&self, shell: usize, text: &str) {
        self.outs.lock().unwrap()[shell].as_ref().expect("the Shell runs").send(text.as_bytes().to_vec()).expect("something reads the Shell");
    }

    fn got(&self, shell: usize) -> String {
        self.got.lock().unwrap()[shell].clone()
    }

    fn shells(&self) -> usize {
        self.outs.lock().unwrap().len()
    }
}

impl Remote for Played {
    fn connect(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) {
        if !self.asks.load(Ordering::SeqCst) {
            return self.fake.connect(d, events);
        }
        let (fake, d, answers) = (self.fake.clone(), d.clone(), self.answers.clone());
        std::thread::spawn(move || {
            let (reply, answer) = oneshot::channel();
            let _ = events.send(ConnEvent::Ask { title: "\x1b[c\x1b[6nWelcome".into(), prompts: vec![("Verification code".into(), true)], reply });
            if let Ok(Some(v)) = answer.blocking_recv() {
                answers.lock().unwrap().extend(v);
                fake.connect(&d, events);
            }
        });
    }
    fn disconnect(&self, d: &Device) {
        self.fake.disconnect(d)
    }
    fn live_settings(&self, d: &Device) -> Option<Device> {
        self.fake.live_settings(d)
    }
    fn list(&self, d: &Device, dir: &str) -> Result<Vec<FileEntry>, String> {
        self.fake.list(d, dir)
    }
    fn mkdir(&self, d: &Device, path: &str) -> Result<(), String> {
        self.fake.mkdir(d, path)
    }
    fn delete(&self, d: &Device, path: &str, is_dir: bool) -> Result<(), String> {
        self.fake.delete(d, path, is_dir)
    }
    fn upload(&self, d: &Device, local: &Path, remote: &str, progress: &(dyn Fn(u64, u64) + Sync), stop: &AtomicBool) -> Result<Wrote, String> {
        self.fake.upload(d, local, remote, progress, stop)
    }
    fn read_file(&self, d: &Device, remote: &str, out: &mut dyn std::io::Write, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<(), String> {
        self.fake.read_file(d, remote, out, progress)
    }
    fn shell(&self, d: &Device, cols: u32, rows: u32) -> Result<Shell, String> {
        // The fake's own Shell with both ends replaced: its echo is not wanted here.
        let mut shell = self.fake.shell(d, cols, rows)?;
        let (print, output) = mpsc::unbounded_channel();
        let (input, mut sent) = mpsc::unbounded_channel();
        shell.output = output;
        shell.input = input;
        let got = self.got.clone();
        let at = {
            let mut got = got.lock().unwrap();
            got.push(String::new());
            got.len() - 1
        };
        self.outs.lock().unwrap().push(Some(print));
        std::thread::spawn(move || {
            while let Some(m) = sent.blocking_recv() {
                match m {
                    ShellIn::Data(b) => got.lock().unwrap()[at].push_str(&String::from_utf8_lossy(&b)),
                    ShellIn::Resize(..) => {}
                    ShellIn::Close => break,
                }
            }
        });
        Ok(shell)
    }
    fn shell_cwd(&self, d: &Device, pid: u32) -> Option<String> {
        self.fake.shell_cwd(d, pid)
    }
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 3 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The app with two SSH Devices, prod-2 and other, and prod-2 connecting in its tab.
fn start(root: &Path, asks: bool) -> (Headless, Arc<Played>) {
    // SAFETY: under `serial()`, before the engine starts.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent.clone())).unwrap();
    servers.save(Server::new("other", "10.20.4.13", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();

    let fake = FakeRemote::new();
    fake.put("/var/log/api/app.log", "2026-12-08 10:00:01.000 INFO api one\n");
    let played = Arc::new(Played { fake, outs: Mutex::default(), got: Arc::default(), asks: AtomicBool::new(asks), answers: Arc::default() });
    device::set_remote(played.clone() as Arc<dyn Remote>);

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
    (app, played)
}

/// [`start`], with the first Shell at its prompt.
fn start_shell(root: &Path) -> (Headless, Arc<Played>) {
    let (mut app, played) = start(root, false);
    until(&mut app, "a Shell", |_| played.shells() == 1);
    played.print(0, "ready$ ");
    until(&mut app, "the prompt", |a| has_part(a, "ready$"));
    // The Terminal has its size, and what it was fed is drawn.
    settle(&mut app, 300);
    (app, played)
}

/// Device Settings and back: the Terminal is made again.
fn settings_and_back(app: &mut Headless) {
    app.press("id:dev-gear").unwrap();
    until(app, "Settings", |a| shows(a, "id:dev-settings"));
    app.press("id:dev-gear").unwrap();
    until(app, "the Shell again", |a| shows(a, "id:dev-shell") && !shows(a, "id:dev-settings"));
    settle(app, 300);
}

fn new_shell(app: &mut Headless, played: &Played) {
    let before = played.shells();
    app.right_click("id:dev-shell").unwrap();
    until(app, "the menu", |a| shows(a, "id:dev-shell-new"));
    app.press("id:dev-shell-new").unwrap();
    until(app, "a new Shell", |_| played.shells() > before);
    settle(app, 100);
}

#[test]
fn coming_back_to_the_tab_types_no_answer() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());

    // ---- A program asks where the cursor is and what terminal this is: one answer each.
    played.print(0, "\x1b[6n\x1b[c");
    until(&mut app, "both answers", |_| played.got(0).contains('R') && played.got(0).contains("\x1b[?62;22c"));
    let answered = played.got(0);
    assert_eq!((answered.matches('R').count(), answered.matches("\x1b[?").count()), (1, 1), "{answered:?}");

    // ---- The Terminal is made again, by Settings and by another tab: the output is back, no answer is sent.
    settings_and_back(&mut app);
    assert!(has_part(&app, "ready$"), "the output is replayed: {:?}", texts(&app));
    assert_eq!(played.got(0), answered, "back from Settings");
    app.press("id:dev-other").unwrap();
    app.press("id:dev-other").unwrap();
    until(&mut app, "the other tab", |a| played.shells() == 2 && !has_part(a, "ready$"));
    app.press("id:tab-page-device-prod-2").unwrap();
    until(&mut app, "this tab again", |a| has_part(a, "ready$"));
    settle(&mut app, 300);
    assert_eq!(played.got(0), answered, "back from another tab");

    // ---- What is asked from now on is answered.
    played.print(0, "\x1b[6n");
    until(&mut app, "the new answer", |_| played.got(0).matches('R').count() == 2);
}

#[test]
fn a_sign_in_answer_holds_only_what_is_typed() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    // The Device's greeting asks the terminal two things.
    let (mut app, played) = start(root.path(), true);
    until(&mut app, "the question", |a| has_part(a, "Verification code:"));
    settle(&mut app, 300);
    settings_and_back(&mut app);
    assert!(has_part(&app, "Verification code:"), "still asked: {:?}", texts(&app));
    app.type_text("id:dev-shell", "42\n").unwrap();
    until(&mut app, "answered", |_| !played.answers.lock().unwrap().is_empty());
    assert_eq!(*played.answers.lock().unwrap(), ["42"]);
}

#[test]
fn a_new_shell_shows_nothing_of_the_old_one() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    new_shell(&mut app, &played);
    // The old one goes on printing for a moment.
    let _ = played.outs.lock().unwrap()[0].as_ref().map(|o| o.send(b"old and late\r\n".to_vec()));
    played.print(1, "second$ ");
    until(&mut app, "the new prompt", |a| has_part(a, "second$"));
    settle(&mut app, 200);
    assert!(!has_part(&app, "ready$") && !has_part(&app, "old and late"), "{:?}", texts(&app));
    settings_and_back(&mut app);
    assert!(has_part(&app, "second$") && !has_part(&app, "ready$") && !has_part(&app, "old and late"), "nor once replayed: {:?}", texts(&app));
}
