//! What goes into the Device Shell (headless, `nsh-testing`, over a `FakeRemote` whose Shell the
//! test plays: it prints what the test says and notes what it is sent). Coming back to the tab types
//! nothing, a new Shell shows nothing of the old one, and a paste whose lines would run at once
//! asks first.

use log_core::device::{self, ConnEvent, Device, FakeRemote, FileEntry, Remote, Shell, ShellEnd, ShellIn, Store, Wrote};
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
        let (print, mut printed) = mpsc::unbounded_channel::<Vec<u8>>();
        let (out, output) = device::output();
        let (end, ended) = oneshot::channel();
        let (input, mut sent) = mpsc::unbounded_channel();
        shell.output = output;
        shell.input = input;
        shell.ended = ended;
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
            while let Some(b) = printed.blocking_recv() {
                rt.block_on(out.send(&b));
            }
            drop(out);
            let _ = end.send(ShellEnd::Exited { status: Some(0), signal: None });
        });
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

/// Pastes `text` in the Shell, as from the clipboard.
fn paste(app: &mut Headless, text: &str) {
    let mut p = nsh_core::PasteEvent::default();
    p.text = text.to_string();
    app.paste("id:dev-shell", &p).unwrap();
    // The dialog, if there is one, is up and has put its focus.
    settle(app, 200);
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

#[test]
fn a_paste_that_would_run_at_once_asks_first() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());

    // ---- Two lines: Cancel and Esc send nothing.
    paste(&mut app, "one\ntwo");
    assert!(shows(&app, "id:dev-paste") && has_part(&app, "Paste 2 lines into prod-2?"), "{:?}", texts(&app));
    assert!(has_part(&app, "one") && has_part(&app, "two"), "the text shows: {:?}", texts(&app));
    assert_eq!(played.got(0), "", "nothing before the answer");
    app.press("id:dev-paste-cancel").unwrap();
    until(&mut app, "cancelled", |a| !shows(a, "id:dev-paste"));
    paste(&mut app, "one\ntwo");
    app.press_key("escape").unwrap();
    until(&mut app, "cancelled by Esc", |a| !shows(a, "id:dev-paste"));
    settle(&mut app, 100);
    assert_eq!(played.got(0), "");

    // ---- Paste sends what the Terminal says: line breaks as Enter's.
    paste(&mut app, "one\r\ntwo");
    app.press("id:dev-paste-go").unwrap();
    until(&mut app, "pasted", |a| !shows(a, "id:dev-paste") && played.got(0) == "one\rtwo");

    // ---- One line that ends with a break would run too; Paste has the focus, so Enter pastes.
    paste(&mut app, "ls\n");
    assert!(has_part(&app, "Paste 1 line into prod-2?"), "{:?}", texts(&app));
    app.press_key("enter").unwrap();
    until(&mut app, "pasted by Enter", |a| !shows(a, "id:dev-paste") && played.got(0) == "one\rtwols\r");
}

#[test]
fn what_does_not_run_at_once_is_not_asked() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());

    paste(&mut app, "ls -l");
    assert!(!shows(&app, "id:dev-paste"));
    until(&mut app, "one line", |_| played.got(0) == "ls -l");

    // ---- Enter, and an input method.
    app.type_text("id:dev-shell", "\n").unwrap();
    app.compose("id:dev-shell", "vie").unwrap();
    app.compose("id:dev-shell", "việt").unwrap();
    app.type_text("id:dev-shell", "việt\n").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:dev-paste"), "{:?}", texts(&app));
    assert!(played.got(0).contains('\r') && played.got(0).ends_with("việt\r"), "{:?}", played.got(0));

    // ---- The program asked for bracketed paste: it gets one piece, and runs none of it.
    played.print(0, "\x1b[?2004h");
    settle(&mut app, 200);
    paste(&mut app, "one\ntwo\n");
    assert!(!shows(&app, "id:dev-paste"));
    until(&mut app, "one piece", |_| played.got(0).ends_with("\x1b[200~one\rtwo\r\x1b[201~"));
}

#[test]
fn a_paste_never_reaches_another_shell() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());

    // ---- The Shell ends while the dialog asks: it goes.
    paste(&mut app, "one\ntwo");
    assert!(shows(&app, "id:dev-paste"));
    played.outs.lock().unwrap()[0] = None;
    until(&mut app, "the dialog gone", |a| !shows(a, "id:dev-paste") && has_part(a, "The shell ended"));

    // ---- With no Shell a paste is dropped, with no question.
    paste(&mut app, "three\nfour");
    assert!(!shows(&app, "id:dev-paste"));

    // ---- A new Shell gets none of it, and no question comes back.
    new_shell(&mut app, &played);
    settle(&mut app, 300);
    assert!(!shows(&app, "id:dev-paste"));
    assert_eq!((played.got(0), played.got(1)), (String::new(), String::new()));
}
