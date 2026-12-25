//! What goes into the Device Shell (headless, `nsh-testing`, over a `FakeRemote` whose Shell the
//! test plays: it prints what the test says and notes what it is sent). Coming back to the tab types
//! nothing, a new Shell shows nothing of the old one, and a paste whose lines would run at once
//! asks first.

use log_core::device::{self, ConnEvent, Connection, Device, Exec, ExecOut, FakeRemote, Files, Foreground, Pipe, Remote, Shell, ShellEnd, ShellIn, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// What a Shell the test plays does next.
enum Play {
    Print(Vec<u8>),
    End(ShellEnd),
}

/// A [`FakeRemote`] with Shells the test plays, the first one numbered 0.
pub(crate) struct Played {
    pub(crate) fake: Arc<FakeRemote>,
    outs: Mutex<Vec<mpsc::UnboundedSender<Play>>>,
    /// What each Shell was sent, as text.
    got: Arc<Mutex<Vec<String>>>,
    /// How many connections were tried.
    pub(crate) connects: AtomicUsize,
    /// No Shell starts, though the Device is connected.
    pub(crate) no_shell: AtomicBool,
    /// Connecting asks a code first, and asks the terminal two things with it.
    pub(crate) asks: AtomicBool,
    answers: Arc<Mutex<Vec<String>>>,
}

impl Played {
    pub(crate) fn print(&self, shell: usize, text: &str) {
        // One that is gone (a New Shell took its place) prints to nobody.
        let _ = self.outs.lock().unwrap()[shell].send(Play::Print(text.as_bytes().to_vec()));
    }

    /// Ends a Shell: `exit`, or a lost connection.
    pub(crate) fn end(&self, shell: usize, why: ShellEnd) {
        let _ = self.outs.lock().unwrap()[shell].send(Play::End(why));
    }

    pub(crate) fn exit(&self, shell: usize) {
        self.end(shell, ShellEnd::Exited { status: Some(0), signal: None });
    }

    pub(crate) fn got(&self, shell: usize) -> String {
        self.got.lock().unwrap()[shell].clone()
    }

    pub(crate) fn shells(&self) -> usize {
        self.outs.lock().unwrap().len()
    }

    pub(crate) fn connects(&self) -> usize {
        self.connects.load(Ordering::SeqCst)
    }
}

impl Remote for Played {
    fn commands(&self, _d: &Device) -> Option<&dyn Exec> {
        Some(self)
    }
    fn files(&self, d: &Device) -> Option<&dyn Files> {
        self.fake.files(d)
    }
    fn connection(&self, _d: &Device) -> Option<&dyn Connection> {
        Some(self)
    }
    fn follows(&self, _d: &Device) -> Option<&dyn device::Follows> {
        None
    }
    fn forwards(&self, _d: &Device) -> Option<&dyn device::Forwards> {
        None
    }
    fn android(&self, _d: &Device) -> Option<&dyn device::Android> {
        None
    }
    fn adb_servers(&self) -> Option<&dyn device::AdbServers> {
        None
    }
}

impl Connection for Played {
    fn connect(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) {
        self.connects.fetch_add(1, Ordering::SeqCst);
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
    fn latency(&self, d: &Device) -> Option<u64> {
        self.fake.latency(d)
    }
    fn lost_signal(&self, d: &Device) -> Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>> {
        self.fake.lost_signal(d)
    }
    fn probe(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) -> Result<String, String> {
        self.fake.probe(d, events)
    }
    fn remember_secret(&self, name: &str, secret: &str) -> Result<(), String> {
        self.fake.remember_secret(name, secret)
    }
}

impl Exec for Played {
    fn shell(&self, d: &Device, cols: u32, rows: u32) -> Result<Shell, String> {
        if self.no_shell.load(Ordering::SeqCst) {
            return Err("No terminal left.".into());
        }
        // The fake's own Shell with both ends replaced: its echo is not wanted here.
        let mut shell = self.fake.shell(d, cols, rows)?;
        let (print, mut plays) = mpsc::unbounded_channel();
        let (input, mut sent) = mpsc::unbounded_channel();
        let (printed, output) = device::output();
        let (end, ended) = oneshot::channel();
        shell.output = output;
        shell.input = input;
        shell.ended = ended;
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
            while let Some(play) = plays.blocking_recv() {
                match play {
                    Play::Print(b) => {
                        rt.block_on(printed.send(&b));
                    }
                    Play::End(why) => {
                        drop(printed);
                        let _ = end.send(why);
                        return;
                    }
                }
            }
        });
        let got = self.got.clone();
        let at = {
            let mut got = got.lock().unwrap();
            got.push(String::new());
            got.len() - 1
        };
        self.outs.lock().unwrap().push(print);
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
    fn shell_foreground(&self, d: &Device, pid: u32) -> Option<Foreground> {
        self.fake.shell_foreground(d, pid)
    }
    /// Only its Shell.
    fn exec(&self, d: &Device, _command: &str, _stop: &AtomicBool, _out: &mut dyn FnMut(ExecOut)) -> Result<Option<u32>, String> {
        Err(format!("{} cannot run commands", d.name))
    }
    fn pipe(&self, d: &Device, _command: &str) -> Result<Pipe, String> {
        Err(format!("{} cannot run commands", d.name))
    }
}

pub(crate) fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

pub(crate) fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

pub(crate) fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

pub(crate) fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 3 s for `f`.
pub(crate) fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The app with SSH Devices, prod-2, other and one that asks questions (coded), and prod-2
/// connecting in its tab.
pub(crate) fn start(root: &Path, asks: bool) -> (Headless, Arc<Played>) {
    start_on(root, asks, Os::MacOs)
}

/// [`start`] on `os`.
fn start_on(root: &Path, asks: bool, os: Os) -> (Headless, Arc<Played>) {
    // SAFETY: under `serial()`, before the engine starts.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent.clone())).unwrap();
    servers.save(Server::new("other", "10.20.4.13", "deploy", agent)).unwrap();
    servers.save(Server::new("coded", "10.20.4.14", "deploy", AuthMethod::KeyboardInteractive)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();

    let fake = FakeRemote::new();
    fake.put("/var/log/api/app.log", "2026-12-08 10:00:01.000 INFO api one\n");
    let played = Arc::new(Played { fake, outs: Mutex::default(), got: Arc::default(), connects: AtomicUsize::new(0), no_shell: AtomicBool::new(false), asks: AtomicBool::new(asks), answers: Arc::default() });
    device::set_remote(played.clone() as Arc<dyn Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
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
pub(crate) fn start_shell(root: &Path) -> (Headless, Arc<Played>) {
    start_shell_on(root, Os::MacOs)
}

/// [`start_shell`] on `os`.
pub(crate) fn start_shell_on(root: &Path, os: Os) -> (Headless, Arc<Played>) {
    let (mut app, played) = start_on(root, false, os);
    until(&mut app, "a Shell", |_| played.shells() == 1);
    played.print(0, "ready$ ");
    until(&mut app, "the prompt", |a| has_part(a, "ready$"));
    // The Terminal has its size, and what it was fed is drawn.
    settle(&mut app, 300);
    (app, played)
}

/// Device Settings and back: the Terminal is made again.
pub(crate) fn settings_and_back(app: &mut Headless) {
    let choose = |app: &mut Headless| {
        app.press("id:dev-state").unwrap();
        until(app, "the menu of the state", |a| shows(a, "id:dev-m-settings"));
        app.press("id:dev-m-settings").unwrap();
    };
    choose(app);
    until(app, "Settings", |a| shows(a, "id:dev-settings") && !shows(a, "id:dev-state-menu"));
    choose(app);
    until(app, "the Shell again", |a| shows(a, "id:dev-shell") && !shows(a, "id:dev-settings"));
    settle(app, 300);
}

/// Pastes `text` in the Shell, as from the clipboard.
pub(crate) fn paste(app: &mut Headless, text: &str) {
    let mut p = nsh_core::PasteEvent::default();
    p.text = text.to_string();
    app.paste("id:dev-shell", &p).unwrap();
    // The dialog, if there is one, is up and has put its focus.
    settle(app, 200);
}

pub(crate) fn new_shell(app: &mut Headless, played: &Played) {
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
    played.print(0, "old and late\r\n");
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
    played.exit(0);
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
