//! `patterns`, and `pattern` in `read` and `search`, over the real binary.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use tempfile::TempDir;

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
    /// The folder it may read.
    root: TempDir,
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
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut s = Server { child, stdin, stdout, next: 0, root, _config: config };
        s.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }));
        s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        s
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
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
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const LOG: &str = "2026-12-08 10:00:00.000 INFO [DB] user alice logged in\n\
2026-12-08 10:00:01.000 INFO [DB] user bob logged in\n\
2026-12-08 10:00:02.000 ERROR [API] disk full on volume\n    at disk.Volume.write\n\
2026-12-08 10:00:03.000 INFO [DB] user carol logged in\n\
2026-12-08 10:05:00.000 WARN [API] cache is slow today\n";

/// A server with `LOG` open as log 1.
fn opened() -> Server {
    let mut s = Server::start();
    let path = s.root.path().join("svc.log");
    std::fs::write(&path, LOG).unwrap();
    let template = "%{TIMESTAMP:timestamp} %{LEVEL:level} [%{DATA:module}] %{GREEDY:message}";
    s.ok("open", json!({ "paths": [path.display().to_string()], "template": template }));
    s
}

/// The table's rows, each split into its cells.
fn table(answer: &str) -> Vec<Vec<&str>> {
    answer.lines().skip_while(|l| !l.starts_with("id\t")).skip(1).map(|l| l.split('\t').collect()).collect()
}

/// The id of the pattern whose text holds `text`.
fn id_of(answer: &str, text: &str) -> u64 {
    let row = table(answer).into_iter().find(|r| r[5].contains(text));
    row.unwrap_or_else(|| panic!("no pattern {text}: {answer}"))[0].parse().unwrap()
}

#[test]
fn patterns_are_counted_sorted_and_narrowed() {
    let mut s = opened();
    let all = s.ok("patterns", json!({ "log": 1 }));
    assert!(all.starts_with("3 patterns cover 5 rows; 3 shown"), "{all}");
    let rows = table(&all);
    assert_eq!((rows[0][1], rows[0][2], rows[0][5]), ("3", "INFO", "user ∅ logged in"), "{all}");
    assert!(rows[0][3].contains("10:00:00") && rows[0][4].contains("10:00:03"), "{all}");

    let worst = s.ok("patterns", json!({ "log": 1, "sort": "level", "limit": 1 }));
    assert!(worst.contains("2 more"), "{worst}");
    assert_eq!(table(&worst)[0][2], "ERROR", "{worst}");

    let found = s.ok("patterns", json!({ "log": 1, "find": "DISK" }));
    assert_eq!(table(&found).len(), 1, "{found}");

    for since in ["10:04", "-1m"] {
        let new = s.ok("patterns", json!({ "log": 1, "since": since }));
        assert_eq!(table(&new).len(), 1, "{new}");
        assert!(new.contains("cache is slow"), "{new}");
    }
    s.err("patterns", json!({ "log": 1, "since": "soon" }));
    s.err("patterns", json!({ "log": 1, "sort": "size" }));

    let db = s.ok("patterns", json!({ "log": 1, "where": { "module": { "show": ["DB"] } } }));
    assert!(db.starts_with("1 patterns cover 3 rows"), "{db}");
}

#[test]
fn read_and_search_give_the_lines_of_one_pattern() {
    let mut s = opened();
    let early = s.err("read", json!({ "log": 1, "pattern": 0 }));
    assert!(early.contains("call patterns"), "{early}");

    let all = s.ok("patterns", json!({ "log": 1 }));
    let (users, disk) = (id_of(&all, "logged in"), id_of(&all, "disk full"));
    let read = s.ok("read", json!({ "log": 1, "pattern": users }));
    assert!(read.contains("alice") && read.contains("carol"), "{read}");
    assert!(!read.contains("disk full") && !read.contains("cache"), "{read}");

    let found = s.ok("search", json!({ "log": 1, "query": "bob || disk", "pattern": users }));
    assert!(found.starts_with("1 matches"), "{found}");
    // A Continuation Line is of its Parent Line's pattern.
    let trace = s.ok("search", json!({ "log": 1, "query": "Volume.write", "pattern": disk }));
    assert!(trace.starts_with("1 matches"), "{trace}");
    let block = s.ok("read", json!({ "log": 1, "pattern": disk, "with_block": true }));
    assert!(block.contains("disk full") && block.contains("at disk.Volume.write"), "{block}");

    let unknown = s.err("read", json!({ "log": 1, "pattern": 99 }));
    assert!(unknown.contains("call patterns"), "{unknown}");
}
