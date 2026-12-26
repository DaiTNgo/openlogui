//! A trim of the Live Window (its oldest lines leave) while the app is used, with more new lines in
//! the same batch than the list looks around for a row (`flood-interactions`; headless, over a
//! `FakeRemote`): Follow stays on, the line read stays, a gutter drag and a line's menu go on, the
//! Focus neither goes empty nor moves, and what is copied is what was selected last. And the Follow
//! button is the same one from batch to batch.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use log_nsh::mcp::view_testing as vt;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP: &str = "/var/log/api/app.log";
const WRK: &str = "/var/log/api/worker.log";
/// The Live Window: past 4 096 rows, where the list no longer compares every row.
const WINDOW: usize = 5000;
/// The number of the first line of two files, so that the one behind starts past 0.
const LEAD: usize = 100_000;

struct Stream {
    app: Headless,
    fake: Arc<FakeRemote>,
    sent: usize,
    /// Two files by time: the odd lines are in the second, which is this many lines behind.
    lag: Option<usize>,
    _root: Temp,
}

struct Temp(std::path::PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn line(i: usize) -> String {
    let level = if i.is_multiple_of(10) { "ERROR" } else { "INFO" };
    format!("2026-12-08 {:02}:{:02}:{:02}.{:03} {level} api request {i} done and answered to the client that asked for it\n", 10 + i / 3_600_000, i / 60_000 % 60, i / 1000 % 60, i % 1000)
}

fn number(t: &str) -> Option<usize> {
    t.split_once("request ")?.1.split(' ').next()?.parse().ok()
}

impl Stream {
    fn start(name: &str) -> Self {
        Self::start_with(name, None)
    }

    /// `lag`: see the field.
    fn start_with(name: &str, lag: Option<usize>) -> Self {
        let root = std::env::temp_dir().join(format!("log_nsh_live_trim_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cfg")).unwrap();
        // SAFETY: set before the engine starts; tests take turns (`serial`).
        unsafe {
            std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
            std::env::set_var(log_core::row_order::ENV_LIVE_ORDER, if lag.is_some() { "time" } else { "received" });
        }
        let mut servers = ServerStore::default();
        servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
        servers.save_to(&root.join("cfg/servers.json")).unwrap();
        let mut store = Store::load();
        let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
        p2.default_logs = "/var/log/api/".into();
        store.put("prod-2", &p2).unwrap();
        std::fs::write(root.join("cfg/settings.tsv"), format!("liveWindow\t{WINDOW}\nfullRead\t{}\n", WINDOW * 4)).unwrap();
        let fake = FakeRemote::new();
        let sent = if lag.is_some() { WINDOW * 2 } else { WINDOW };
        let [app_text, wrk_text] = Self::texts(0..sent, lag);
        fake.put(APP, &app_text);
        if lag.is_some() {
            fake.put(WRK, &wrk_text);
        }
        device::set_remote(fake.clone() as Arc<dyn device::Remote>);
        log_nsh::set_open_path(None);
        let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
        config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
        config.viewport = Size { width: Points(1500.0), height: Points(900.0) };
        config.environment.window = config.viewport;
        let mut s = Stream { app: Headless::start(config).unwrap(), fake, sent, lag, _root: Temp(root) };
        s.wait(600);
        s.app.press_key("mod+o").unwrap();
        s.wait(200);
        s.app.type_text("id:pk-input", "prod-2").unwrap();
        s.until("listed", |s| s.app.screen().texts().contains(&if lag.is_some() { "app.log, worker.log" } else { "app.log" }));
        s.app.press("id:pk-follow").unwrap();
        s.until("the newest line", |s| s.main().last().is_some_and(|r| r.1 == s.newest()));
        s.wait(500);
        s
    }

    fn wait(&mut self, ms: u64) {
        self.app.wait(Duration::from_millis(ms)).unwrap();
    }

    fn until(&mut self, what: &str, f: impl Fn(&Stream) -> bool) {
        for _ in 0..200 {
            if f(self) {
                return;
            }
            self.app.next_change(Duration::from_millis(30)).unwrap();
        }
        panic!("never: {what}\n{:?}", self.app.screen().texts());
    }

    fn shows(&self, id: &str) -> bool {
        self.app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
    }

    /// The whole rows in sight of the list `list` whose cells are `cell`N: (N, the request, its top).
    fn rows(&self, list: &str, cell: &str) -> Vec<(usize, usize, f32)> {
        let Some(b) = self.app.screen().layout(&format!("id:{list}")).ok().flatten().map(|l| l.bounds) else { return Vec::new() };
        let (top, end) = (b.origin.y.0, b.origin.y.0 + b.size.height.0);
        let mut v: Vec<_> = self
            .app
            .screen()
            .layout_nodes()
            .into_iter()
            .filter(|n| !n.hidden && n.bounds.origin.y.0 >= top && n.bounds.origin.y.0 + n.bounds.size.height.0 <= end)
            .filter_map(|n| Some((n.test_id.as_deref()?.strip_prefix(cell)?.parse::<usize>().ok()?, n.bounds.origin.y.0)))
            .filter_map(|(n, y)| Some((n, number(self.app.screen().match_texts(&format!("id:{cell}{n}")).ok()?.first()?)?, y)))
            .collect();
        v.sort_by(|a, b| a.2.total_cmp(&b.2));
        v
    }

    fn main(&self) -> Vec<(usize, usize, f32)> {
        self.rows("grid", "msg-")
    }

    fn focus(&self) -> Vec<(usize, usize, f32)> {
        self.rows("fp-list", "fp-msg-")
    }

    fn held(&self) -> usize {
        let t = self.app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name).unwrap_or_default();
        t.split(" line").next().unwrap_or("").rsplit("of ").next().unwrap_or("").chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
    }

    /// What the two files get of lines `of`.
    fn texts(of: std::ops::Range<usize>, lag: Option<usize>) -> [String; 2] {
        let mut out = [String::new(), String::new()];
        for i in of {
            match lag {
                Some(lag) if i % 2 == 1 => out[1].push_str(&line(i + LEAD - lag)),
                Some(_) => out[0].push_str(&line(i + LEAD)),
                None => out[0].push_str(&line(i)),
            }
        }
        out
    }

    /// The number of the newest line.
    fn newest(&self) -> usize {
        if self.lag.is_some() { (self.sent - 1) / 2 * 2 + LEAD } else { self.sent - 1 }
    }

    /// The lines held with the Live Windows full.
    fn full(&self) -> usize {
        if self.lag.is_some() { WINDOW * 2 } else { WINDOW }
    }

    fn grow(&mut self, lines: usize) {
        let [app, wrk] = Self::texts(self.sent..self.sent + lines, self.lag);
        self.fake.grow(APP, &app);
        if self.lag.is_some() {
            self.fake.grow(WRK, &wrk);
        }
        self.sent += lines;
    }

    /// 600 new lines and the oldest 600 gone, in one batch; `each` is asked at every change meanwhile.
    fn trim(&mut self, each: impl FnMut(&Stream)) {
        self.trim_with(if self.lag.is_some() { 1200 } else { 600 }, each);
    }

    /// `lines` new lines that fill the Live Window past its limit, in one batch.
    fn trim_with(&mut self, lines: usize, mut each: impl FnMut(&Stream)) {
        self.grow(lines);
        let t = Instant::now();
        let mut done = None;
        while done.is_none_or(|d: Instant| d.elapsed() < Duration::from_millis(700)) {
            assert!(t.elapsed() < Duration::from_secs(10), "no trim: {} lines", self.held());
            self.app.next_change(Duration::from_millis(20)).unwrap();
            each(self);
            // The status bar counts the build's rows, or the lines selected: then the caller looks at the rows' numbers.
            let selected = self.held() < 100;
            if done.is_none() && (t.elapsed() > Duration::from_millis(300) && self.held() == self.full() || selected && t.elapsed() > Duration::from_millis(900)) {
                done = Some(Instant::now());
            }
        }
    }

    fn up(&mut self, list: &str, rows: f32) {
        self.app.wheel(&format!("id:{list}"), point(Points(0.0), Points(-log_nsh::view::ROW_H * rows))).unwrap();
        self.wait(300);
    }

    /// Runs `f` on a runtime of its own while the app keeps going (as the MCP Server's handlers run).
    fn off_ui<R: Send + 'static>(&mut self, f: impl Future<Output = R> + Send + 'static) -> R {
        let t = std::thread::spawn(move || tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(f));
        while !t.is_finished() {
            self.wait(20);
        }
        t.join().unwrap()
    }

    /// The View `target` as `get_state` gives it.
    fn view(&mut self, target: &str) -> Value {
        let args = json!({ "target": target });
        self.off_ui(vt::get_state(args)).unwrap()["view"].clone()
    }

    /// [`Stream::view`] of the user's tab once `done`.
    fn view_when(&mut self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let mut last = Value::Null;
        for _ in 0..80 {
            last = self.view("user");
            if done(&last) {
                return last;
            }
            self.wait(50);
        }
        panic!("never: {what}: {last}");
    }

    fn copied(&mut self) -> Vec<Option<usize>> {
        self.app.set_clipboard(None);
        self.app.press_key("mod+c").unwrap();
        self.wait(150);
        self.app.screen().clipboard().unwrap_or_default().lines().map(number).collect()
    }
}

#[test]
fn follow_stays_on_over_trims() {
    let _serial = crate::serial();
    let mut s = Stream::start("follow");
    assert!(s.shows("live-following"));
    // Many lines leave and few come in the same batch (a steady stream), then as many as leave.
    for (before, with) in [(450, 100), (480, 40), (0, 600), (0, 1500)] {
        if before > 0 {
            s.grow(before);
            s.until("held past the Live Window", |s| s.held() == WINDOW + before);
            s.wait(300);
        }
        s.trim_with(with, |s| assert!(s.shows("live-following") && !s.shows("live-follow"), "Follow went off by itself: +{before} +{with}"));
        let last = s.sent - 1;
        s.until("the newest line shows", |s| s.main().last().is_some_and(|r| r.1 == last));
        assert!(s.shows("live-following"));
    }
}

#[test]
fn the_line_read_and_a_gutter_drag_stay_over_a_trim() {
    let _serial = crate::serial();
    let mut s = Stream::start("read");
    s.up("grid", 60.0);
    let (_, top, y) = s.main()[0];
    s.trim(|s| assert_eq!(s.main().first().map(|r| (r.1, r.2)), Some((top, y)), "the line at the top moved"));
    assert!(s.shows("live-follow"), "Follow came back by itself");
    // A drag held over the next trim selects the lines it was drawn over.
    let v = s.main();
    let want: Vec<_> = v[4..=9].iter().map(|r| Some(r.1)).collect();
    s.app.drag_and_hold(&format!("id:gutter-{}", v[4].0), point(Points(0.0), Points(v[9].2 - v[4].2)), Default::default()).unwrap();
    s.trim(|_| {});
    let now = s.main().into_iter().find(|r| Some(r.1) == want[0]).expect("still in view");
    assert_eq!((now.0, now.2), (v[4].0 - 600, v[4].2), "a trim, and the line did not move");
    s.app.drop_held().unwrap();
    s.wait(200);
    assert_eq!(s.copied(), want);
}

#[test]
fn a_lines_menu_stays_open_over_a_trim() {
    let _serial = crate::serial();
    let mut s = Stream::start("menu");
    s.up("grid", 60.0);
    let (row, request, _) = s.main()[8];
    s.app.right_click(&format!("id:msg-{row}")).unwrap();
    s.wait(200);
    s.trim(|s| assert!(s.app.menu().is_some(), "the menu closed by itself"));
    s.app.set_clipboard(None);
    s.app.choose_menu_item("Copy line  ⌘C").unwrap();
    s.wait(200);
    assert_eq!(number(s.app.screen().clipboard().unwrap_or_default()), Some(request));
}

#[test]
fn the_follow_button_is_the_same_one_over_batches() {
    let _serial = crate::serial();
    let mut s = Stream::start("button");
    s.up("grid", 60.0);
    let node = |s: &Stream| s.app.screen().layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some("live-follow")).map(|n| n.id);
    let button = node(&s);
    assert!(button.is_some());
    s.grow(20);
    s.until("counted", |s| s.app.screen().texts().contains(&"Follow ↓ 20 new"));
    s.grow(20);
    s.until("counted on", |s| s.app.screen().texts().contains(&"Follow ↓ 40 new"));
    assert_eq!(node(&s), button, "made again by a batch");
    // A batch lands while it is down.
    s.app.drag_and_hold("id:live-follow", point(Points(0.0), Points(0.0)), Default::default()).unwrap();
    s.grow(20);
    s.until("counted under the pointer", |s| s.app.screen().texts().contains(&"Follow ↓ 60 new"));
    s.app.drop_held().unwrap();
    s.until("following", |s| s.shows("live-following"));
}

#[test]
fn page_up_leaves_the_end_and_end_follows_again_over_trims() {
    let _serial = crate::serial();
    let mut s = Stream::start("keys");
    s.app.press_key("end").unwrap();
    s.wait(300);
    assert!(s.shows("live-following"));
    // One line up is enough, though the last row is still in sight.
    s.app.press_key("up").unwrap();
    s.wait(300);
    assert!(s.shows("live-follow") && !s.shows("live-following"), "↑ left Follow on");
    s.app.press_key("end").unwrap();
    s.wait(300);
    s.app.press_key("pageup").unwrap();
    s.wait(300);
    assert!(s.shows("live-follow"), "Page Up left Follow on");
    let (_, top, y) = s.main()[0];
    s.trim(|s| assert_eq!(s.main().first().map(|r| (r.1, r.2)), Some((top, y)), "the line at the top moved"));
    assert!(s.shows("live-follow"), "Follow came back by itself");
    s.app.press_key("end").unwrap();
    s.wait(300);
    s.trim(|s| assert!(s.shows("live-following"), "End did not keep Follow on"));
    let last = s.sent - 1;
    s.until("the newest line shows", |s| s.main().last().is_some_and(|r| r.1 == last));
}

/// The Focus of `set`: never empty and never other lines over a trim, at its end and scrolled up.
fn focus_over_trims(name: &str, lag: Option<usize>, set: impl Fn(&mut Stream)) {
    let mut s = Stream::start_with(name, lag);
    set(&mut s);
    s.until("the Focus lists its lines", |s| s.focus().len() > 3 && s.focus().iter().all(|r| r.1 % 10 == 0));
    s.trim(|s| {
        let v = s.focus();
        assert!(!v.is_empty() && v.iter().all(|r| r.1 % 10 == 0), "at its end: {v:?}");
    });
    s.up("fp-list", 20.0);
    let (_, top, y) = s.focus()[0];
    s.trim(|s| assert_eq!(s.focus().first().map(|r| (r.1, r.2)), Some((top, y)), "scrolled up"));
}

#[test]
fn the_focus_of_a_filter_stays_over_trims() {
    let _serial = crate::serial();
    focus_over_trims("filter", None, |s| {
        if !s.shows("fcol-level") {
            s.app.press("id:panel-filter").unwrap();
        }
        s.until("the Filter panel", |s| s.shows("fcol-level"));
        s.app.press("id:fcol-level").unwrap();
        s.until("its values", |s| s.shows("fval-level-error"));
        s.app.press("id:fval-level-error").unwrap();
    });
}

#[test]
fn the_focus_of_a_search_stays_over_trims() {
    let _serial = crate::serial();
    focus_over_trims("search", None, |s| s.app.type_text("id:search", "ERROR").unwrap());
}

#[test]
fn copy_gives_the_lines_selected_after_a_trim_not_text_selected_before_it() {
    let _serial = crate::serial();
    let mut s = Stream::start("copy");
    s.up("grid", 60.0);
    let (row, request, _) = s.main()[6];
    s.app.drag(&format!("id:msg-{row}"), point(Points(-1000.0), Points(0.0)), Default::default()).unwrap();
    assert_eq!(s.copied(), vec![Some(request)], "the text selected");
    // Many lines leave and few come: the cell stays, its line has another number.
    s.grow(450);
    s.wait(600);
    s.trim_with(100, |_| {});
    let v = s.main();
    let want: Vec<_> = v[4..=9].iter().map(|r| Some(r.1)).collect();
    s.app.drag(&format!("id:gutter-{}", v[4].0), point(Points(0.0), Points(v[9].2 - v[4].2)), Default::default()).unwrap();
    s.wait(200);
    assert_eq!(s.copied(), want);
}

/// Lines behind of the second file by time: its new lines come in among the older ones.
const BEHIND: usize = 2000;

#[test]
fn by_time_follow_stays_on_and_shows_the_newest_line() {
    let _serial = crate::serial();
    let mut s = Stream::start_with("time_follow", Some(BEHIND));
    for (before, with) in [(900, 200), (960, 80), (0, 1200), (0, 3000)] {
        if before > 0 {
            s.grow(before);
            s.until("held past the Live Window", |s| s.held() == s.full() + before);
            s.wait(300);
        }
        s.trim_with(with, |s| assert!(s.shows("live-following"), "Follow went off by itself: +{before} +{with}"));
        s.until("the newest line shows", |s| s.main().last().is_some_and(|r| r.1 == s.newest()));
    }
}

#[test]
fn by_time_the_line_read_stays_while_lines_come_in_above_it() {
    let _serial = crate::serial();
    let mut s = Stream::start_with("time_read", Some(BEHIND));
    // Below where the lines come in; among them; above them.
    for up in [60.0, 700.0, 3000.0] {
        if s.shows("live-follow") {
            s.app.press("id:live-follow").unwrap();
            s.until("following", |s| s.shows("live-following"));
            s.wait(300);
        }
        s.up("grid", up);
        let (_, top, y) = s.main()[0];
        let stays = |s: &Stream| assert_eq!(s.main().first().map(|r| (r.1, r.2)), Some((top, y)), "{up} rows up: the line at the top moved");
        s.trim(stays);
        // No line leaves: they only come in.
        s.grow(800);
        for _ in 0..40 {
            s.app.next_change(Duration::from_millis(20)).unwrap();
            stays(&s);
        }
        assert_eq!(s.held(), s.full() + 800);
        s.trim_with(400, stays);
        assert!(s.shows("live-follow"), "Follow came back by itself");
    }
}

#[test]
fn by_time_the_focus_stays_over_trims() {
    let _serial = crate::serial();
    focus_over_trims("time_focus", Some(BEHIND), |s| s.app.type_text("id:search", "ERROR").unwrap());
}

#[test]
fn by_time_the_focus_stays_while_lines_come_in_above_it() {
    let _serial = crate::serial();
    let mut s = Stream::start_with("time_focus_in", Some(BEHIND));
    s.app.type_text("id:search", "ERROR").unwrap();
    s.until("the Focus lists its lines", |s| s.focus().len() > 3 && s.focus().iter().all(|r| r.1 % 10 == 0));
    s.up("fp-list", 20.0);
    let (_, top, y) = s.focus()[0];
    s.grow(800);
    for _ in 0..40 {
        s.app.next_change(Duration::from_millis(20)).unwrap();
        assert_eq!(s.focus().first().map(|r| (r.1, r.2)), Some((top, y)));
    }
    assert_eq!(s.held(), s.full() + 800);
}

/// `get_state` says of a Live tab what its status bar and Sources do (mcp-parity 02).
#[test]
fn an_agent_reads_follow_new_and_waiting_lines() {
    let _serial = crate::serial();
    vt::enable();
    let mut s = Stream::start("agent");
    let v = s.view_when("following", |v| v["follow"] == true);
    assert_eq!((&v["live"]["files"][0]["held"], &v["live"]["files"][0]["waiting"]), (&v["rows"], &json!(0)), "{v}");
    s.up("grid", 60.0);
    s.grow(20);
    let v = s.view_when("20 new lines below", |v| v["live"]["unseen"] == 20);
    assert_eq!(v["follow"], false, "{v}");
    // An Agent Tab in the background does not scroll: no Follow, no new lines of its own.
    let space = s.off_ui(vt::shown_space()).unwrap();
    let (group, _) = s.off_ui(vt::open_group(None)).unwrap();
    let tab = s.off_ui(vt::open_group_tab(group, space)).unwrap();
    let v = s.view(&tab.to_string());
    assert!(v["paused"] == false && v["follow"].is_null() && v["live"].get("unseen").is_none(), "{v}");
    // Paused: the lines that wait, by file too.
    s.off_ui(vt::run_command(None, "live.pause", Value::Null)).unwrap();
    s.grow(7);
    let v = s.view_when("7 lines wait", |v| v["live"]["waiting"] == 7);
    assert_eq!(v["live"]["files"][0]["waiting"], 7, "{v}");
    assert!(v["live"]["paused_since"].is_string(), "{v}");
}
