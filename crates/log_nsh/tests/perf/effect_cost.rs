//! What the effects and listeners of `.scratch/effect-listeners` (tickets 01 to 04) cost on the UI
//! thread at each Live batch: headless (`nsh-testing`, over a `FakeRemote`), one Log Space of
//! `PROBE_LINES` (1000000) lines that grows by 100 lines at a time, alone or with 19 others.
//!
//! For each phase it prints, per batch, how often each piece ran and how long one run took
//! (`diagnostics::probe::take_spans`). The Inspector's time is that of making its views: laying
//! them out and drawing them comes on top.
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh` (ticket 05's is
//! `terminal_commands`' `script_key_cost`):
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture effect_cost
//! ```

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_nsh::diagnostics::probe::take_spans;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP: &str = "/var/log/api/app.log";
const BATCH: usize = 100;
const BATCHES: usize = 10;

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, secs: u64, f: impl Fn(&Headless) -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f(app) {
            return;
        }
        settle(app, 20);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// Whether the status bar says `n` lines, or a line "of `n`".
fn counts(app: &Headless, n: usize) -> bool {
    let digits = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<String>();
    let want = n.to_string();
    texts(app).iter().any(|t| t.strip_suffix(" lines").is_some_and(|d| digits(d) == want) || t.split_once(" of ").is_some_and(|(_, d)| digits(d) == want))
}

fn line(i: usize) -> String {
    let (s, ms) = (i / 100, i % 100 * 10);
    let level = if i.is_multiple_of(50) { "ERROR" } else { "INFO" };
    format!("2026-12-08 {:02}:{:02}:{:02}.{ms:03} {level} api request {i} took 12ms path=/api/v1/orders\n", 10 + s / 3600, s / 60 % 60, s % 60)
}

fn follow(app: &mut Headless, path: &str) {
    app.press_key("mod+o").unwrap();
    settle(app, 200);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{path}")).unwrap();
    let name = path.rsplit('/').next().unwrap().to_string();
    until(app, "the typed file", 10, |a| texts(a).contains(&name) && texts(a).iter().any(|t| t == "the newest lines"));
    app.press("id:pk-follow").unwrap();
}

/// What ran since the last call, a line for each name; `per`: batches it covers.
fn report(phase: &str, per: usize) {
    let mut by: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (name, took) in take_spans() {
        by.entry(name).or_default().push(took.as_secs_f64() * 1000.0);
    }
    for (name, mut v) in by {
        v.sort_by(f64::total_cmp);
        let sum: f64 = v.iter().sum();
        println!("{phase:<34} {name:<24} {:>5.1} runs/batch  median {:>8.3} ms  worst {:>8.3} ms  {:>8.3} ms/batch", v.len() as f64 / per as f64, v[v.len() / 2], v[v.len() - 1], sum / per as f64);
    }
}

struct Run {
    app: Headless,
    fake: Arc<FakeRemote>,
    /// Lines held by the Log Space, and the number the next one has.
    held: usize,
    next: usize,
}

impl Run {
    fn grow(&mut self, text: &str) {
        self.fake.grow(APP, text);
        self.held += text.lines().count();
        let want = self.held;
        until(&mut self.app, "the batch shown", 60, |a| counts(a, want));
    }

    fn batch(&mut self) {
        let text: String = (self.next..self.next + BATCH).map(line).collect();
        self.next += BATCH;
        self.grow(&text);
        settle(&mut self.app, 400);
    }

    /// The Inspector shows, whatever a Search opened in its place.
    fn inspector(&mut self) {
        if !shows(&self.app, "inspector-text") {
            self.app.press("id:bv-tab-insp").unwrap();
            settle(&mut self.app, 600);
        }
        assert!(shows(&self.app, "inspector-text"), "{:?}", texts(&self.app));
    }

    fn phase(&mut self, name: &str) {
        self.batch();
        settle(&mut self.app, 1200);
        take_spans();
        for _ in 0..BATCHES {
            self.batch();
        }
        report(name, BATCHES);
    }

    /// A stack trace of `rows` rows comes at the end; its last row becomes the current line.
    fn select_block(&mut self, rows: usize) {
        if shows(&self.app, "live-follow") {
            self.app.press("id:live-follow").unwrap();
            settle(&mut self.app, 400);
        }
        let mut text = line(self.next);
        text.extend((1..rows).map(|k| format!("    at com.example.orders.Service.call(Service.java:{k})\n")));
        self.next += 1;
        self.grow(&text);
        let last = format!("msg-{}", self.held);
        until(&mut self.app, "the block's last row", 10, |a| shows(a, &last));
        self.app.press(&format!("id:{last}")).unwrap();
        settle(&mut self.app, 900);
        self.inspector();
        let first = format!("inspector-row-{}", self.held + 1 - rows);
        assert!(shows(&self.app, &first), "the whole block is in the Inspector");
        // Another line after it, so the block is whole.
        self.batch();
    }
}

fn run(spaces: usize) {
    let _serial = crate::serial();
    let total: usize = std::env::var("PROBE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let root: PathBuf = std::env::temp_dir().join(format!("log_nsh_effect_cost_{spaces}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
    std::fs::write(root.join("cfg/settings.tsv"), format!("liveWindow\t{}\nloadMore\t100\nfullRead\t{}\n", total * 2, total * 2)).unwrap();
    let fake = FakeRemote::new();
    fake.put(APP, &(0..total).map(line).collect::<String>());
    for i in 1..spaces {
        fake.put(&format!("/var/log/other/other-{i}.log"), &(0..50).map(line).collect::<String>());
    }
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    for i in 1..spaces {
        follow(&mut app, &format!("/var/log/other/other-{i}.log"));
        until(&mut app, "another Log Space", 20, |a| counts(a, 50));
        settle(&mut app, 200);
    }
    follow(&mut app, APP);
    until(&mut app, "the whole count", 600, |a| counts(a, total));
    settle(&mut app, 1500);
    let tag = |s: &str| format!("[{spaces} spaces] {s}");
    let mut r = Run { app, fake, held: total, next: total };

    r.phase(&tag("nothing on"));
    r.app.press_key("mod+i").unwrap();
    settle(&mut r.app, 300);
    r.select_block(300);
    r.phase(&tag("Inspector 300, no Search"));
    r.app.clear("id:search").unwrap();
    r.app.type_text("id:search", "orders").unwrap();
    settle(&mut r.app, 3000);
    r.inspector();
    r.phase(&tag("Inspector 300, Search"));
    if spaces == 1 {
        r.select_block(1);
        r.phase(&tag("Inspector 1, Search"));
        r.select_block(2000);
        r.phase(&tag("Inspector 2000, Search"));
    }

    // A rule pinned to the ruler, no Filter.
    r.app.press("id:panel-highlights").unwrap();
    until(&mut r.app, "hl-new", 5, |a| shows(a, "hl-new"));
    r.app.press("id:hl-new").unwrap();
    r.app.clear("id:hl-new-input").unwrap();
    r.app.type_text("id:hl-new-input", "LEVEL = ERROR").unwrap();
    settle(&mut r.app, 100);
    r.app.press("id:hl-add").unwrap();
    settle(&mut r.app, 3000);
    let pin = (1..=20).map(|i| format!("id:hl-pin-{i}")).find(|id| r.app.screen().count(id).unwrap_or(0) > 0).expect("a pin button");
    r.app.press(&pin).unwrap();
    settle(&mut r.app, 3000);
    r.phase(&tag("pinned rule, no Filter"));

    // The Scope panel, whose counts follow every batch.
    r.app.press("id:panel-scope").unwrap();
    settle(&mut r.app, 600);
    r.phase(&tag("Scope panel"));

    // What is written as a tab of the Bottom View is pressed, and as a Search is kept.
    take_spans();
    for k in 0..10 {
        r.app.press(if k % 2 == 0 { "id:bv-tab-fp" } else { "id:bv-tab-insp" }).unwrap();
        settle(&mut r.app, 700);
    }
    report(&tag("Bottom View tab (per press)"), 10);
    for k in 0..10 {
        r.app.clear("id:search").unwrap();
        r.app.type_text("id:search", &format!("request {k}")).unwrap();
        r.app.submit("id:search").unwrap();
        settle(&mut r.app, 1500);
    }
    report(&tag("Search kept (per Search)"), 10);
    drop(r);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn effect_cost_one_log_space() {
    run(1);
}

#[test]
#[ignore]
fn effect_cost_twenty_log_spaces() {
    run(20);
}
