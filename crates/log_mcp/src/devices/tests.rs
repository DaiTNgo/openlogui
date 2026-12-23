//! On `FakeRemote` and, for the gate inside log_core, on the real clients with
//! a gate that refuses before anything is reached. The config folder is a
//! temporary one, never the user's.

use super::*;
use crate::logs::{Log, Logs};
use crate::query::{self, Page, Pick};
use log_core::device::FakeRemote;
use std::sync::{Mutex, MutexGuard, OnceLock};

const LOG: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.000 ERROR [DB] query failed\n\
2026-12-08 10:00:02.000 INFO [API] request\n";

struct Setup {
    fake: Arc<FakeRemote>,
    devices: Devices,
    _one_at_a_time: MutexGuard<'static, ()>,
}

fn switches(server: bool, control: bool, devices: bool) {
    let mut p = Prefs::default();
    for (key, on) in [(prefs::MCP_SERVER, server), (prefs::MCP_CONTROL, control), (prefs::MCP_DEVICES, devices)] {
        p.set(key, on.to_string());
    }
    p.save();
}

fn device(name: &str, host: &str) -> Device {
    let mut d = Device::new(name, Kind::Ssh);
    d.host = host.into();
    d.user = "deploy".into();
    d.agents = true;
    d
}

fn save(d: &Device) {
    let mut store = Store::load();
    let old = if store.devices().iter().any(|x| x.name == d.name) { d.name.as_str() } else { "" };
    store.put(old, d).unwrap();
    store.save().unwrap();
}

/// Every switch on, and the Device `lab` allowed.
fn setup() -> Setup {
    static LOCK: Mutex<()> = Mutex::new(());
    static CONFIG: OnceLock<tempfile::TempDir> = OnceLock::new();
    let lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = CONFIG.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: once, before any test of this module reads the config folder.
        unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", dir.path()) };
        dir
    });
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        let _ = std::fs::remove_file(entry.path());
    }
    switches(true, true, true);
    save(&device("lab", "10.0.0.5"));
    let fake = FakeRemote::new();
    fake.put("/var/log/app.log", LOG);
    let devices = Devices::with_remote(fake.clone());
    Setup { fake, devices, _one_at_a_time: lock }
}

fn ask(device: &str, paths: &[&str]) -> DeviceAsk {
    DeviceAsk { device: device.into(), paths: paths.iter().map(|p| p.to_string()).collect(), ..DeviceAsk::default() }
}

fn open(s: &Setup, ask: &DeviceAsk) -> Result<Opened, String> {
    s.devices.open(ask, &AtomicBool::new(false))
}

fn refused(s: &Setup, ask: &DeviceAsk) -> String {
    open(s, ask).err().expect("refused")
}

fn read(logs: &Logs, id: u64) -> Result<String, String> {
    query::rows(&*logs.get(id)?, &Pick::default(), &Page::default(), false, &AtomicBool::new(false))
}

/// The log's text once it holds `what`.
fn until(logs: &Logs, id: u64, what: &str) -> String {
    let start = Instant::now();
    loop {
        let text = read(logs, id).unwrap();
        if text.contains(what) {
            return text;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what}: {text}");
        std::thread::sleep(STEP);
    }
}

fn added(logs: &Logs, opened: Opened) -> u64 {
    logs.add_gated(Log::followed(opened.follower), opened.gate).unwrap()
}

#[test]
fn a_file_is_read_followed_and_says_older_lines_were_not() {
    let s = setup();
    let opened = open(&s, &ask("lab", &["/var/log/app.log"])).unwrap();
    assert!(opened.said.contains("3 rows from lab") && opened.said.contains("older lines"), "{}", opened.said);
    let logs = Logs::default();
    let id = added(&logs, opened);
    assert!(read(&logs, id).unwrap().contains("older lines"));
    s.fake.grow("/var/log/app.log", "2026-12-08 10:00:03.000 INFO [API] later\n");
    until(&logs, id, "later");
}

#[test]
fn a_glob_and_a_list_give_the_newest_first() {
    let s = setup();
    s.fake.put("/var/log/b.log", "2026-12-08 10:00:05.000 INFO [B] second file\n");
    s.fake.put("/var/log/notes.txt", "no\n");
    let opened = open(&s, &ask("lab", &["/var/log/*.log"])).unwrap();
    assert!(opened.said.contains("app.log") && opened.said.contains("b.log") && !opened.said.contains("notes"), "{}", opened.said);
    let listed = s.devices.list(Some("lab"), Some("/var/log"), Some(2), &AtomicBool::new(false)).unwrap();
    assert!(listed.starts_with("3 entries") && listed.contains("1 more"), "{listed}");
    let all = s.devices.list(None, None, None, &AtomicBool::new(false)).unwrap();
    assert!(all.contains("lab\tSSH"), "{all}");
    assert!(!all.contains("10.0.0.5") && !all.contains("deploy"), "name and kind only: {all}");
}

#[test]
fn a_logcat_is_read_and_its_arguments_are_checked() {
    let s = setup();
    let mut phone = Device::new("pixel", Kind::Adb);
    phone.adb_serial = "R58N".into();
    phone.agents = true;
    save(&phone);
    s.fake.put("logcat", "12-08 10:00:00.000  100  100 I Tag: hello\n");
    let mut a = ask("pixel", &[]);
    a.logcat = true;
    let logs = Logs::default();
    let id = added(&logs, open(&s, &a).unwrap());
    until(&logs, id, "hello");
    a.buffers = vec!["main; reboot".into()];
    assert!(refused(&s, &a).contains("unknown buffer"));
    a.buffers = Vec::new();
    a.packages = vec!["com.a$(reboot)".into()];
    assert!(refused(&s, &a).contains("not a package name"));
}

#[test]
fn a_lost_connection_is_said() {
    let s = setup();
    let logs = Logs::default();
    let id = added(&logs, open(&s, &ask("lab", &["/var/log/app.log"])).unwrap());
    let before = logs.get(id).unwrap().view().unwrap().notes.len();
    s.fake.lose("/var/log/app.log");
    let start = Instant::now();
    while logs.get(id).unwrap().view().unwrap().notes.len() <= before {
        assert!(start.elapsed() < Duration::from_secs(10), "no note of the lost connection");
        std::thread::sleep(STEP);
    }
}

#[test]
fn each_switch_and_the_box_is_needed_and_named() {
    let s = setup();
    let a = ask("lab", &["/var/log/app.log"]);
    for (server, control, devices, said) in [(true, false, false, "Allow control"), (true, true, false, "Allow devices")] {
        switches(server, control, devices);
        assert!(refused(&s, &a).contains(said));
        assert!(s.devices.list(None, None, None, &AtomicBool::new(false)).unwrap_err().contains(said));
    }
    switches(true, true, true);
    let mut d = device("lab", "10.0.0.5");
    d.agents = false;
    save(&d);
    assert!(refused(&s, &a).contains("Agents may use this Device"));
    assert!(!s.devices.list(None, None, None, &AtomicBool::new(false)).unwrap().contains("lab\t"));
    assert_eq!(s.fake.following(), 0);
}

#[test]
fn a_permission_taken_away_stops_the_log_and_the_next_call() {
    let s = setup();
    let logs = Logs::default();
    let id = added(&logs, open(&s, &ask("lab", &["/var/log/app.log"])).unwrap());
    read(&logs, id).unwrap();
    switches(true, true, false);
    assert!(read(&logs, id).unwrap_err().contains("Allow devices"));
    let start = Instant::now();
    while s.fake.following() > 0 {
        assert!(start.elapsed() < Duration::from_secs(10), "still followed");
        std::thread::sleep(STEP);
    }
    assert!(refused(&s, &ask("lab", &["/var/log/app.log"])).contains("Allow devices"));
}

#[test]
fn nothing_that_would_ask_is_answered() {
    let s = setup();
    save(&device("new-key", "newkey.lab"));
    save(&device("password", "pw.lab"));
    save(&device("code", "ask.lab"));
    let path = ["/var/log/app.log"];
    let said = refused(&s, &ask("new-key", &path));
    assert!(said.contains("host key") && said.contains("once in the app"), "{said}");
    for name in ["password", "code"] {
        let said = refused(&s, &ask(name, &path));
        assert!(said.contains("would ask"), "{said}");
    }
    assert_eq!(s.fake.following(), 0);
}

#[test]
fn a_proxy_command_is_never_run_also_through_a_jump_server() {
    let s = setup();
    let mut d = device("gate", "10.0.0.9");
    d.command = Some("ssh -W %h:%p bastion".into());
    save(&d);
    let mut behind = device("behind", "10.0.0.10");
    behind.jump = Some("gate".into());
    save(&behind);
    for name in ["gate", "behind"] {
        let said = refused(&s, &ask(name, &["/var/log/app.log"]));
        assert!(said.contains("Proxy command"), "{said}");
    }
}

/// What the clients in log_core ask before they connect by themselves.
#[test]
fn the_real_clients_ask_the_gate_before_they_connect() {
    let s = setup();
    let mut phone = Device::new("pixel", Kind::Adb);
    phone.adb_serial = "R58N".into();
    save(&phone);
    let mut command = device("gate", "10.0.0.9");
    command.command = Some("false".into());
    save(&command);
    let said = |name: &str, gate: Gate| {
        let d = Store::load().devices().into_iter().find(|d| d.name == name).unwrap();
        let conn = Devices { fixed: None }.conn(d, &gate);
        conn.connect(&AtomicBool::new(false)).unwrap_err()
    };
    for name in ["lab", "pixel"] {
        let said = said(name, Gate::new(|| Err("switched off".into())));
        assert!(said.contains("switched off"), "{said}");
    }
    let said = said("gate", Gate::new(|| Ok(())));
    assert!(said.contains("runs a command"), "{said}");
    drop(s);
}
