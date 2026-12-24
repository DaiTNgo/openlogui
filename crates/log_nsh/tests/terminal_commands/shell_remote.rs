//! What the tests of the Terminal's own shell share: [`ShellRemote`], a
//! `FakeRemote` that notes what each of those shells is sent, and the steps
//! they take in the app (follow a file of prod-2, open its Terminal, type a line).

use log_core::device::{self, ConnEvent, Device, ExecOut, FakeRemote, FileEntry, FileStat, Follow, Pipe, Remote, ResumeFrom, Shell, ShellIn, Store, Wrote};
use log_core::live::SourceHandle;
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// A ⌃C, as [`ShellRemote::sent`] gives it.
pub const CTRL_C: &str = "\u{3}";
/// `ShellIn::Close`, as [`ShellRemote::sent`] gives it.
pub const CLOSE: &str = "<close>";
pub const RESTARTED: &str = "Shell restarted on prod-2; variables and aliases were lost";

/// A `FakeRemote` whose pipes are watched.
pub struct ShellRemote {
    pub fake: Arc<FakeRemote>,
    /// The session is up: a pipe refused is not a lost connection.
    pub signed_in: AtomicBool,
    /// Every pipe fails with these words (`{}`: the Device's name).
    pub refuses: Mutex<Option<String>>,
    /// How many times a shell was asked for.
    asked: AtomicUsize,
    /// What each shell was sent, oldest shell first.
    sent: Mutex<Vec<Arc<Mutex<Vec<String>>>>>,
}

impl ShellRemote {
    pub fn new() -> Arc<Self> {
        Arc::new(ShellRemote { fake: FakeRemote::new(), signed_in: AtomicBool::new(false), refuses: Mutex::default(), asked: AtomicUsize::new(0), sent: Mutex::default() })
    }

    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// What the `i`th shell was sent so far ([`CTRL_C`], [`CLOSE`], or the text).
    pub fn sent(&self, i: usize) -> Vec<String> {
        self.sent.lock().unwrap().get(i).map(|s| s.lock().unwrap().clone()).unwrap_or_default()
    }

    /// Whether the Device was given the command `cmd` (in a shell or on its own).
    pub fn ran(&self, cmd: &str) -> bool {
        self.fake.ran.lock().unwrap().iter().any(|r| r == cmd)
    }
}

impl Remote for ShellRemote {
    fn pipe(&self, d: &Device, command: &str) -> Result<Pipe, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if let Some(words) = self.refuses.lock().unwrap().as_ref() {
            return Err(words.replace("{}", &d.name));
        }
        let Pipe { output, input } = self.fake.pipe(d, command)?;
        let (tx, mut rx) = mpsc::unbounded_channel::<ShellIn>();
        let sent = Arc::new(Mutex::new(Vec::new()));
        self.sent.lock().unwrap().push(sent.clone());
        std::thread::spawn(move || {
            while let Some(m) = rx.blocking_recv() {
                let what = match &m {
                    ShellIn::Data(b) => String::from_utf8_lossy(b).into_owned(),
                    ShellIn::Resize(c, r) => format!("<resize {c}x{r}>"),
                    ShellIn::Close => CLOSE.to_string(),
                };
                sent.lock().unwrap().push(what);
                let _ = input.send(m);
            }
        });
        Ok(Pipe { output, input: tx })
    }
    fn live_settings(&self, d: &Device) -> Option<Device> {
        if self.signed_in.load(Ordering::SeqCst) { Some(d.clone()) } else { self.fake.live_settings(d) }
    }
    fn connect(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) {
        self.fake.connect(d, events)
    }
    fn disconnect(&self, d: &Device) {
        self.fake.disconnect(d)
    }
    fn list(&self, d: &Device, dir: &str) -> Result<Vec<FileEntry>, String> {
        self.fake.list(d, dir)
    }
    fn home_dir(&self, d: &Device) -> Result<String, String> {
        self.fake.home_dir(d)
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
        self.fake.shell(d, cols, rows)
    }
    fn shell_cwd(&self, d: &Device, pid: u32) -> Option<String> {
        self.fake.shell_cwd(d, pid)
    }
    fn exec(&self, d: &Device, command: &str, stop: &AtomicBool, out: &mut dyn FnMut(ExecOut)) -> Result<Option<u32>, String> {
        self.fake.exec(d, command, stop, out)
    }
    fn follow(&self, d: &Device, what: &Follow, window: usize) -> Result<SourceHandle, String> {
        self.fake.follow(d, what, window)
    }
    fn follow_from(&self, d: &Device, what: &Follow, window: usize, start: Option<&str>, resume: Option<ResumeFrom>) -> Result<SourceHandle, String> {
        self.fake.follow_from(d, what, window, start, resume)
    }
    fn stat_many(&self, d: &Device, paths: &[String]) -> Result<Vec<Option<FileStat>>, String> {
        self.fake.stat_many(d, paths)
    }
}

pub fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

pub fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

pub fn count(app: &Headless, t: &str) -> usize {
    texts(app).iter().filter(|x| *x == t).count()
}

pub fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

pub fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 6 s for `f`.
pub fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..120 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The app over `remote`, with prod-2 saved (an SSH Device) and `settings`
/// in `settings.tsv`; the test's folder, to remove at its end.
pub fn start_app(test: &str, settings: &str, remote: &Arc<ShellRemote>) -> (Headless, PathBuf) {
    start_app_with(test, settings, "", remote)
}

/// [`start_app`], with the user's own Commands (`commands.toml`).
pub fn start_app_with(test: &str, settings: &str, commands: &str, remote: &Arc<ShellRemote>) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_{test}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    // SAFETY: set before the engine starts; `serial` keeps the other tests out.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg);
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&cfg.join("servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
    std::fs::write(cfg.join("settings.tsv"), settings).unwrap();
    std::fs::write(cfg.join("commands.toml"), commands).unwrap();
    device::set_remote(remote.clone() as Arc<dyn Remote>);
    (launch(), root)
}

/// The app, with no Log Space open.
pub fn launch() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app
}

/// The Log Space ids of the tabs there are.
fn tabs(app: &Headless) -> Vec<u64> {
    (0..64).filter(|n| shows(app, &format!("id:tab-{n}"))).collect()
}

/// Follows the file `path` of prod-2 in a new Live Log Space: its id.
pub fn follow(app: &mut Headless, path: &str) -> u64 {
    follow_on(app, "prod-2", path)
}

pub fn follow_on(app: &mut Headless, device: &str, path: &str) -> u64 {
    let before = tabs(app);
    app.press_key("mod+o").unwrap();
    settle(app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("{device}:{path}")).unwrap();
    settle(app, 250);
    until(app, "the file listed", |a| has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(app, "a new Live Log Space", |a| tabs(a).iter().any(|t| !before.contains(t)) && has(a, &format!("Live · {device}")));
    settle(app, 200);
    tabs(app).into_iter().find(|t| !before.contains(t)).unwrap()
}

pub fn choose(app: &mut Headless, id: u64) {
    app.press(&format!("id:tab-{id}")).unwrap();
    settle(app, 200);
}

pub fn close(app: &mut Headless, id: u64) {
    app.press(&format!("id:close-tab-{id}")).unwrap();
    until(app, "the tab closed", |a| !shows(a, &format!("id:tab-{id}")));
}

/// Types `q` in the Terminal of the Log Space shown (opened when it is not) and presses Enter.
pub fn enter(app: &mut Headless, q: &str) {
    if !shows(app, "id:term-input") {
        app.press_key("ctrl+`").unwrap();
        until(app, "the Terminal", |a| shows(a, "id:term-input"));
    }
    app.clear("id:term-input").unwrap();
    app.type_text("id:term-input", q).unwrap();
    settle(app, 100);
    app.submit("id:term-input").unwrap();
    settle(app, 50);
}

/// [`enter`], then waits for `want` on screen and the prompt back.
pub fn run(app: &mut Headless, q: &str, want: &str) {
    enter(app, q);
    until(app, &format!("{q} says {want:?}"), |a| has(a, want) && !shows(a, "id:term-stop") && !has(a, "running…"));
}
