//! `open` with `follow` and `wait`, against the real binary over stdio.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next: u64,
    /// The folder it may read.
    root: PathBuf,
    _root: TempDir,
    /// Its config folder, so the user's own Log Formats are not read.
    _config: TempDir,
}

impl Server {
    fn start() -> Server {
        let root = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_log_mcp"))
            .arg("--root")
            .arg(root.path())
            .env("LOG_NSH_CONFIG_DIR", config.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let path = root.path().to_path_buf();
        let mut s = Server { child, stdin, stdout, next: 0, root: path, _root: root, _config: config };
        s.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }));
        s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        s
    }

    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Sends a request and gives its id.
    fn ask(&mut self, method: &str, params: Value) -> u64 {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.ask(method, params);
        loop {
            let mut line = String::new();
            assert!(self.stdout.read_line(&mut line).unwrap() > 0, "the server closed stdout");
            let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("not protocol: {line:?}: {e}"));
            if v["id"] == json!(id) {
                assert!(v.get("error").is_none(), "{v}");
                return v["result"].clone();
            }
        }
    }

    /// A tool's text and whether it is an error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let r = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        (r["content"][0]["text"].as_str().unwrap().to_string(), r["isError"].as_bool().unwrap_or(false))
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        let (text, error) = self.call(tool, arguments);
        assert!(!error, "{tool}: {text}");
        text
    }

    fn err(&mut self, tool: &str, arguments: Value) -> String {
        let (text, error) = self.call(tool, arguments);
        assert!(error, "{tool} should fail: {text}");
        text
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Follows the files and gives the log's id and cursor.
    fn follow(&mut self, paths: &[&PathBuf]) -> (u64, String) {
        let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        let text = self.ok("open", json!({ "paths": paths, "follow": true }));
        let id = text.strip_prefix("log ").and_then(|t| t.split(':').next()).unwrap().parse().unwrap();
        (id, cursor(&text))
    }

    /// `wait` with 5 s: the answer and the next cursor.
    fn wait(&mut self, log: u64, from: &str) -> (String, String) {
        let text = self.ok("wait", json!({ "log": log, "cursor": from, "timeout_s": 5 }));
        let next = cursor(&text);
        (text, next)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn cursor(text: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix("cursor: ")).unwrap_or_else(|| panic!("no cursor: {text}")).to_string()
}

fn append(path: &PathBuf, text: &str) {
    std::fs::OpenOptions::new().append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
}

fn line(second: u32, message: &str) -> String {
    format!("2026-12-08 10:00:{second:02}.000 INFO [API] {message}\n")
}

/// Waits until `wanted` came, over as many calls as it takes; all the answers.
fn until(s: &mut Server, log: u64, mut from: String, wanted: &str) -> (String, String) {
    let mut all = String::new();
    for _ in 0..5 {
        let (text, next) = s.wait(log, &from);
        all.push_str(&text);
        all.push('\n');
        from = next;
        if text.contains(wanted) {
            return (all, from);
        }
    }
    panic!("{wanted} never came: {all}");
}

#[test]
fn a_line_that_comes_during_the_wait() {
    let mut s = Server::start();
    let path = s.file("svc.log", &line(0, "old one"));
    let (log, from) = s.follow(&[&path]);
    let held = s.ok("read", json!({ "log": log }));
    assert!(held.contains("old one"), "{held}");

    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            append(&path, &line(1, "fresh one"));
        })
    };
    let (text, next) = s.wait(log, &from);
    writer.join().unwrap();
    assert!(text.contains("fresh one") && !text.contains("old one"), "{text}");
    // Read on: nothing twice, and no match is an answer, not an error.
    let none = s.ok("wait", json!({ "log": log, "cursor": next, "timeout_s": 1 }));
    assert!(none.starts_with("no new matching line") && !none.contains("fresh one"), "{none}");
}

#[test]
fn lines_written_between_two_calls_and_a_last_line_without_a_break() {
    let mut s = Server::start();
    // The last line is not whole at open: it is given once, when it is.
    let path = s.file("svc.log", &format!("{}2026-12-08 10:00:01.000 INFO [API] half", line(0, "old one")));
    let (log, from) = s.follow(&[&path]);
    let none = s.ok("wait", json!({ "log": log, "cursor": from, "timeout_s": 1 }));
    assert!(none.starts_with("no new matching line"), "{none}");
    append(&path, " and the rest\n");
    append(&path, &line(2, "after it"));
    let (all, next) = until(&mut s, log, cursor(&none), "after it");
    assert!(all.contains("half and the rest") && !all.contains("old one"), "{all}");
    let none = s.ok("wait", json!({ "log": log, "cursor": next, "timeout_s": 1 }));
    assert!(none.starts_with("no new matching line"), "{none}");
}

#[test]
fn only_matching_lines_end_a_wait() {
    let mut s = Server::start();
    let path = s.file("svc.log", "");
    let (log, from) = s.follow(&[&path]);
    let errors = json!({ "level": { "show": ["ERROR"] } });
    // Nothing held yet has a level: waiting for one is not wrong.
    let none = s.ok("wait", json!({ "log": log, "cursor": from, "where": errors, "timeout_s": 1 }));
    assert!(none.starts_with("no new matching line"), "{none}");
    append(&path, &line(0, "quiet"));
    append(&path, "2026-12-08 10:00:01.000 ERROR [API] loud\n");
    let got = s.ok("wait", json!({ "log": log, "cursor": cursor(&none), "where": errors, "timeout_s": 5 }));
    assert!(got.contains("loud") && !got.contains("quiet"), "{got}");
    // A stack trace line that comes after its Parent Line was given.
    append(&path, "    at db.Pool.run\n");
    let late = s.ok("wait", json!({ "log": log, "cursor": cursor(&got), "query": "Pool.run", "timeout_s": 5 }));
    assert!(late.contains("db.Pool.run"), "{late}");
    let bad = s.err("wait", json!({ "log": log, "cursor": cursor(&late), "regex": true, "query": "(" }));
    assert!(bad.contains("query"), "{bad}");
}

#[test]
fn a_burst_over_the_limit_comes_in_turns() {
    let mut s = Server::start();
    let path = s.file("svc.log", "");
    let (log, mut from) = s.follow(&[&path]);
    append(&path, &(0..5).map(|i| line(i, &format!("burst {i}"))).collect::<String>());
    let mut all = Vec::new();
    for _ in 0..3 {
        let text = s.ok("wait", json!({ "log": log, "cursor": from, "limit": 2, "timeout_s": 5 }));
        from = cursor(&text);
        all.push(text);
    }
    assert!(all[0].contains("3 more are there"), "{all:?}");
    let all = all.join("\n");
    for i in 0..5 {
        assert_eq!(all.matches(&format!("burst {i}")).count(), 1, "{all}");
    }
}

#[test]
fn a_rotation_is_said_and_no_line_comes_twice() {
    let mut s = Server::start();
    let path = s.file("svc.log", "");
    let (log, from) = s.follow(&[&path]);
    append(&path, &line(0, "before it"));
    let (first, from) = s.wait(log, &from);
    assert!(first.contains("before it"), "{first}");
    std::fs::rename(&path, s.root.join("svc.log.1")).unwrap();
    s.file("svc.log", &line(1, "after it"));
    let (all, _) = until(&mut s, log, from, "after it");
    assert!(all.contains("rotated") || all.contains("deleted"), "{all}");
    assert!(!all.contains("before it\n") && !all.contains("\tbefore it"), "{all}");
    assert_eq!(all.matches("\tafter it").count(), 1, "{all}");
}

#[test]
fn two_files_are_followed_as_one_log() {
    let mut s = Server::start();
    let a = s.file("a.log", "");
    let b = s.file("b.log", "");
    let (log, from) = s.follow(&[&a, &b]);
    append(&a, &line(0, "of a"));
    let (first, from) = s.wait(log, &from);
    assert!(first.contains("of a"), "{first}");
    append(&b, &line(1, "of b"));
    let (second, _) = s.wait(log, &from);
    assert!(second.contains("of b") && !second.contains("of a"), "{second}");
}

#[test]
fn a_cursor_of_another_log_is_refused() {
    let mut s = Server::start();
    let path = s.file("svc.log", &line(0, "x"));
    let (one, from) = s.follow(&[&path]);
    let (two, _) = s.follow(&[&path]);
    for cursor in [from.as_str(), "nonsense"] {
        let no = s.err("wait", json!({ "log": two, "cursor": cursor, "timeout_s": 1 }));
        assert!(no.contains("not of this log"), "{no}");
    }
    let plain = s.ok("open", json!({ "paths": [path.display().to_string()] }));
    assert!(plain.starts_with("log 3:"), "{plain}");
    let no = s.err("wait", json!({ "log": 3, "cursor": from }));
    assert!(no.contains("not followed"), "{no}");
    s.ok("close", json!({ "log": one }));
    s.err("wait", json!({ "log": one, "cursor": from }));
}

#[test]
fn a_cancelled_wait_leaves_nothing_running() {
    let mut s = Server::start();
    let path = s.file("svc.log", "");
    let (log, from) = s.follow(&[&path]);
    let id = s.ask("tools/call", json!({ "name": "wait", "arguments": { "log": log, "cursor": from, "timeout_s": 50 } }));
    std::thread::sleep(Duration::from_millis(200));
    s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id } }));
    append(&path, &line(0, "still here"));
    let (text, _) = s.wait(log, &from);
    assert!(text.contains("still here"), "{text}");
    // A wait left on a blocking thread would hold the process up.
    let started = Instant::now();
    drop(s.stdin.take());
    while s.child.try_wait().unwrap().is_none() {
        assert!(started.elapsed() < Duration::from_secs(10), "the server did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
}
