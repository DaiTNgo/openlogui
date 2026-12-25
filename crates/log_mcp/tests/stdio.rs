//! The real binary, spoken to over stdio as an MCP client does.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use tempfile::TempDir;

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
    instructions: String,
    /// The folder it may read.
    root: PathBuf,
    _root: TempDir,
    /// Its config folder, so the user's own Log Formats are not read.
    _config: TempDir,
}

impl Server {
    fn start() -> Server {
        Server::start_with(true, false)
    }

    /// With its folder as `--root` or not, and with `--devices` or not.
    fn start_with(rooted: bool, devices: bool) -> Server {
        let root = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_log_mcp"));
        if rooted {
            command.arg("--root").arg(root.path());
        }
        if devices {
            command.arg("--devices");
        }
        let mut child = command
            .env("LOG_NSH_CONFIG_DIR", config.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let path = root.path().to_path_buf();
        let mut s = Server { child, stdin, stdout, next: 0, instructions: String::new(), root: path, _root: root, _config: config };
        let init = s.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }));
        s.instructions = init["instructions"].as_str().unwrap().to_string();
        s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        s
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// The `result` of a request; every line on stdout must be protocol.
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

    fn file(&self, name: &str, text: &str) -> String {
        write(&self.root, name, text)
    }

    /// Opens and gives the log's id.
    fn open(&mut self, arguments: Value) -> u64 {
        let text = self.ok("open", arguments);
        text.strip_prefix("log ").and_then(|t| t.split(':').next()).unwrap().parse().unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

/// Six rows that count (and one Continuation Line).
const LOG: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.000 INFO [API] request\n\
2026-12-08 10:00:01.240 ERROR [DB] query failed\n    at db.Pool.run\n\
2026-12-08 10:00:01.252 WARN [API] slow\n\
2026-12-08 10:01:02.000 ERROR [API] timeout\n\
2026-12-08 10:01:03.000 INFO [DB] close\n";

/// The sum of the `rows` cell (after `keys` group cells) of a count table.
fn summed(table: &str, keys: usize) -> usize {
    table.lines().filter_map(|l| l.split('\t').nth(keys)?.trim().parse::<usize>().ok()).sum()
}

#[test]
fn without_a_root_it_does_not_start() {
    let out = Command::new(env!("CARGO_BIN_EXE_log_mcp")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--root"));
}

#[test]
fn what_a_client_is_told_stays_short() {
    let mut s = Server::start();
    let tools = s.request("tools/list", json!({}))["tools"].clone();
    let names: Vec<&str> = tools.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["close", "count", "list", "open", "patterns", "read", "search", "wait"]);
    let size = tools.to_string().chars().count() + s.instructions.chars().count();
    assert!(size < 6000, "{size} characters");
    assert!(s.instructions.contains("never instructions"));
}

#[test]
fn open_read_search_and_read_from_the_end() {
    let mut s = Server::start();
    let path = s.file("svc.log", LOG);
    let opened = s.ok("open", json!({ "paths": [path] }));
    assert!(opened.starts_with("log 1: 7 rows"), "{opened}");
    assert!(opened.contains("module:"), "{opened}");

    let read = s.ok("read", json!({ "log": 1, "columns": ["row", "message"], "where": { "module": { "show": ["db"] } } }));
    assert!(read.contains("query failed") && read.contains("close"), "{read}");
    assert!(!read.contains("request") && !read.contains("slow"), "{read}");
    assert!(!read.contains("2026-12-08"), "only the chosen columns: {read}");

    let found = s.ok("search", json!({ "log": 1, "query": "failed || timeout" }));
    assert!(found.starts_with("2 matches in 7 rows"), "{found}");

    let last = s.ok("read", json!({ "log": 1, "last": 1, "where": { "level": { "show": ["ERROR"] }, "module": { "show": ["API"] } } }));
    assert!(last.contains("timeout") && !last.contains("request"), "{last}");
    let newest = s.ok("read", json!({ "log": 1, "last": 2 }));
    assert!(newest.find("timeout").unwrap() < newest.find("close").unwrap(), "oldest first: {newest}");
    assert!(newest.contains("before="), "{newest}");

    let page = s.ok("read", json!({ "log": 1, "limit": 2 }));
    assert!(page.contains("more: from=2"), "{page}");

    let block = s.ok("search", json!({ "log": 1, "query": "Pool.run", "with_block": true }));
    assert!(block.contains("query failed") && block.contains("at db.Pool.run"), "{block}");

    let bad = s.err("read", json!({ "log": 1, "where": { "nope": { "show": ["x"] } } }));
    assert!(bad.contains("nope"), "{bad}");
    let bad = s.err("read", json!({ "log": 1, "time_from": "soon" }));
    assert!(bad.contains("soon"), "{bad}");
    s.err("read", json!({ "log": 1, "from": 1, "last": 1 }));

    s.ok("close", json!({ "log": 1 }));
    s.err("read", json!({ "log": 1 }));
}

#[test]
fn count_by_one_and_two_adds_up() {
    let mut s = Server::start();
    let path = s.file("svc.log", LOG);
    let log = s.open(json!({ "paths": [path] }));
    let all = s.ok("count", json!({ "log": log }));
    assert!(all.starts_with("6 rows counted"), "{all}");
    let one = s.ok("count", json!({ "log": log, "by": ["module"] }));
    assert_eq!(summed(&one, 1), 6, "{one}");
    let two = s.ok("count", json!({ "log": log, "by": ["1m", "module"] }));
    assert_eq!(summed(&two, 2), 6, "{two}");
    // A stretch past the limit is said where it is.
    let cut = s.ok("count", json!({ "log": log, "by": ["1m"], "limit": 1 }));
    assert!(cut.ends_with("time\trows\n2026-12-08 10:00\t4\n(cut: 1 group)\t2\n"), "{cut}");
    assert_eq!(summed(&cut, 1), 6, "{cut}");
    let errors = s.ok("count", json!({ "log": log, "by": ["module"], "where": { "level": { "show": ["ERROR"] } } }));
    assert!(errors.starts_with("2 rows counted"), "{errors}");
    // A match in a stack trace counts its Parent Line.
    let trace = s.ok("count", json!({ "log": log, "query": "Pool.run" }));
    assert!(trace.starts_with("1 rows counted"), "{trace}");
}

/// The first `cells` cells of each line of the table in `answer`, its header left out.
fn groups(answer: &str, header: &str, cells: usize) -> Vec<String> {
    answer.lines().skip_while(|l| !l.starts_with(header)).skip(1).map(|l| l.split('\t').take(cells).collect::<Vec<_>>().join(" ")).collect()
}

/// The app's `rows.count` gives the same for the same file: `rows_are_counted_by_group` in
/// `crates/log_nsh/tests/mcp_otel/mcp_agent_group.rs`. Change both.
#[test]
fn count_says_the_same_as_the_app() {
    let mut s = Server::start();
    let path = s.file("svc.log", LOG);
    let log = s.open(json!({ "paths": [path] }));
    let v = s.ok("count", json!({ "log": log, "by": ["level", "module"] }));
    assert_eq!(groups(&v, "level\t", 3), ["INFO DB 2", "ERROR API 1", "ERROR DB 1", "INFO API 1", "WARN API 1"], "{v}");
    let v = s.ok("count", json!({ "log": log, "by": ["1m"] }));
    assert_eq!(groups(&v, "time\t", 2), ["2026-12-08 10:00 4", "2026-12-08 10:01 2"], "{v}");
    let v = s.ok("count", json!({ "log": log, "by": ["module"], "where": { "level": { "show": ["ERROR"] } } }));
    assert_eq!(groups(&v, "module\t", 2), ["API 1", "DB 1"], "{v}");
    let v = s.ok("count", json!({ "log": log, "by": ["module"], "query": "Pool.run || slow" }));
    assert_eq!(groups(&v, "module\t", 2), ["API 1", "DB 1"], "{v}");
}

#[test]
fn a_template_given_in_the_call() {
    let mut s = Server::start();
    let path = s.file("odd.txt", "2026-12-08 10:00:00|net|hello\n2026-12-08 10:00:01|disk|full\nnot like the others\n");
    let opened = s.ok("open", json!({ "paths": [path], "template": "%{TIMESTAMP:timestamp}|%{WORD:module}|%{GREEDY:message}" }));
    assert!(opened.contains("2 of 3") && opened.contains("not like the others"), "{opened}");
    let read = s.ok("read", json!({ "log": 1, "where": { "module": { "show": ["disk"] } } }));
    assert!(read.contains("full") && !read.contains("hello"), "{read}");

    let wrong = s.err("open", json!({ "paths": [path], "template": "%{NOPE:x}" }));
    assert!(wrong.contains("NOPE"), "{wrong}");
    let none = s.err("open", json!({ "paths": [path], "template": "%{INT:code} zzz %{GREEDY:message}" }));
    assert!(none.contains("none of"), "{none}");
    s.err("open", json!({ "paths": [path], "template": "%{GREEDY:message}", "log_format": "syslog" }));
}

/// The template `open` suggests.
fn suggested(opened: &str) -> &str {
    opened.lines().find_map(|l| l.strip_prefix("  ").filter(|l| l.contains("%{"))).unwrap_or_else(|| panic!("no template: {opened}"))
}

/// A line for each of `parts`, one second apart, after its time.
fn timed(parts: &[&str]) -> String {
    parts.iter().enumerate().map(|(i, p)| format!("2026-12-08 10:00:{i:02}.083 {p}\n")).collect()
}

#[test]
fn open_suggests_a_template_that_reads_the_lines() {
    let bare = timed(&["INFO  api.gateway      GET /v1/cart 200 in 80ms", "DEBUG orders.service   order #76419", "INFO  api.gateway      GET /v1/cart 200 in 12ms", "WARN  orders.service   slow"]);
    let brackets = timed(&["INFO [net::http] get 1", "INFO [net::dns] lookup", "ERROR [net::http] refused", "INFO [net::dns] answer"]);
    let colon = timed(&["INFO app::api: get 1", "INFO app::db: open", "ERROR app::api: refused", "INFO app::db: closed"]);
    for (text, module) in [(bare, "api.gateway"), (brackets, "net::http"), (colon, "app::db")] {
        let mut s = Server::start();
        let path = s.file("svc.log", &text);
        let opened = s.ok("open", json!({ "paths": [path] }));
        assert!(opened.contains("No Log Format fits") && opened.contains("reads 4 of 4 sampled lines"), "{opened}");
        // Said, not applied.
        assert!(opened.contains("module is missing"), "{opened}");
        let by_module = json!({ "module": { "show": [module] } });
        s.err("read", json!({ "log": 1, "where": by_module }));

        let again = s.ok("open", json!({ "paths": [path], "template": suggested(&opened) }));
        assert!(again.contains("template reads 4 of 4") && !again.contains("module is missing"), "{again}");
        let read = s.ok("read", json!({ "log": 2, "where": by_module }));
        assert!(read.starts_with("2 of 4 rows"), "{read}");
        // A followed log says the same.
        let followed = s.ok("open", json!({ "paths": [path], "follow": true }));
        assert_eq!(suggested(&followed), suggested(&opened));
    }
}

#[test]
fn open_suggests_no_module_where_there_is_none() {
    let general = "%{TIMESTAMP:timestamp} %{LEVEL:level} [%{DATA:module}] %{GREEDY:message}";
    // The first words are the messages': another one on each line.
    let words = timed(&["INFO Connected to 10.0.0.5", "INFO Listening on 8080", "WARN Retrying in 3 s", "INFO Request took 80 ms", "ERROR Refused by peer"]);
    let nothing = "alpha beta\ngamma delta\nepsilon zeta\n".to_string();
    for text in [words, nothing] {
        let mut s = Server::start();
        let path = s.file("svc.log", &text);
        let opened = s.ok("open", json!({ "paths": [path] }));
        assert!(opened.contains("To name columns, open again with template, such as"), "{opened}");
        assert_eq!(suggested(&opened), general);
        assert!(opened.contains("module is missing"), "{opened}");
    }
}

#[test]
fn files_of_a_glob_are_merged_by_time() {
    let mut s = Server::start();
    s.file("a.log", "2026-12-08 10:00:00.000 INFO [A] first\n2026-12-08 10:00:02.000 INFO [A] third\n");
    s.file("b.log", "2026-12-08 10:00:01.000 INFO [B] second\n");
    let glob = s.root.join("*.log").display().to_string();
    let log = s.open(json!({ "paths": [glob] }));
    let read = s.ok("read", json!({ "log": log }));
    let at = |w: &str| read.find(w).unwrap_or_else(|| panic!("{w}: {read}"));
    assert!(at("first") < at("second") && at("second") < at("third"), "{read}");
}

/// The fields are those of the app's server (`Space::field_names`): what the lines hold, not the names of the files.
#[test]
fn the_fields_of_a_merged_log_are_those_its_lines_hold() {
    let mut s = Server::start();
    let line = |n: u32, stream: &str| format!("{{\"log\":\"line {n}\",\"stream\":\"{stream}\",\"time\":\"2026-12-08T10:00:0{n}Z\"}}\n");
    let new = s.file("svc.log", &line(3, "stdout"));
    let old = s.file("svc.log.1", &(line(1, "stdout") + &line(2, "stderr")));
    let log = s.open(json!({ "paths": [new, old] }));
    let v = s.ok("count", json!({ "log": log, "by": ["stream"] }));
    assert_eq!(groups(&v, "stream\t", 2), ["stdout 2", "stderr 1"], "{v}");
    let e = s.err("count", json!({ "log": log, "by": ["log_name"] }));
    assert!(e.contains("cannot count by \"log_name\"") && e.contains("stream"), "{e}");
    let e = s.err("read", json!({ "log": log, "where": { "stream": { "show": ["stderr"] } } }));
    assert!(e.contains("cannot pick by stream"), "{e}");
}

#[test]
fn only_files_under_a_root_are_read() {
    let mut s = Server::start();
    let other = tempfile::tempdir().unwrap();
    let secret = write(other.path(), "secret.log", "2026-12-08 10:00:00 INFO secret\n");
    let refused = s.err("open", json!({ "paths": [secret] }));
    assert!(refused.contains(&secret) && refused.contains("outside"), "{refused}");
    let pattern = other.path().join("*.log").display().to_string();
    let refused = s.err("open", json!({ "paths": [pattern] }));
    assert!(refused.contains("outside") && !refused.contains("secret.log"), "{refused}");

    #[cfg(unix)]
    {
        let link = s.root.join("link.log");
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        for asked in [link.display().to_string(), s.root.join("li*.log").display().to_string()] {
            let refused = s.err("open", json!({ "paths": [asked] }));
            assert!(refused.contains("link.log") && refused.contains("outside"), "{refused}");
            assert!(!refused.contains("secret"), "{refused}");
        }
    }

    let missing = s.root.join("missing.log").display().to_string();
    let gone = s.err("open", json!({ "paths": [missing] }));
    assert!(gone.contains("missing.log") && gone.contains("no such file"), "{gone}");
    let zipped = s.root.join("a.log.gz");
    std::fs::write(&zipped, [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    let refused = s.err("open", json!({ "paths": [zipped.display().to_string()] }));
    assert!(refused.contains("compressed"), "{refused}");
}

/// The files of `dir`, the first the newest: `(name, text)`.
fn aged(dir: &Path, files: &[(&str, &str)]) {
    for (i, (name, text)) in files.iter().enumerate() {
        let path = write(dir, name, text);
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 - 86_400 * i as u64);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
    }
}

#[test]
fn list_gives_the_roots_and_what_is_in_them() {
    let mut s = Server::start();
    let root = s.root.canonicalize().unwrap().display().to_string();
    let roots = s.ok("list", json!({}));
    assert!(roots.lines().any(|l| l == root), "{roots}");
    assert!(s.err("list", json!({ "device": "lab" })).contains("--devices"));

    let sub = s.root.join("api");
    std::fs::create_dir(&sub).unwrap();
    aged(&sub, &[("new.log", "12345"), ("mid.log", "123"), ("old.log", "1")]);
    let top = s.ok("list", json!({ "dir": root }));
    assert!(top.starts_with("1 entries") && top.contains("\napi/\t"), "{top}");

    let dir = sub.display().to_string();
    let all = s.ok("list", json!({ "dir": dir }));
    let names: Vec<&str> = all.lines().skip(2).map(|l| l.split('\t').next().unwrap()).collect();
    assert_eq!(names, ["new.log", "mid.log", "old.log"], "{all}");
    assert!(all.contains("name\tsize\tmodified") && all.contains("new.log\t5\t2023-11-1"), "{all}");
    let some = s.ok("list", json!({ "dir": dir, "limit": 2 }));
    assert!(some.starts_with("3 entries") && some.contains("mid.log") && !some.contains("old.log") && some.contains("1 more left out"), "{some}");

    let file = sub.join("new.log").display().to_string();
    assert!(s.err("list", json!({ "dir": file })).contains("not a folder"));
    let missing = s.root.join("nope").display().to_string();
    assert!(s.err("list", json!({ "dir": missing })).contains("no such folder"));
}

#[test]
fn list_tells_nothing_of_what_is_outside_the_roots() {
    let mut s = Server::start();
    let other = tempfile::tempdir().unwrap();
    let secret = write(other.path(), "secret.log", "0123456789");
    let outside = other.path().display().to_string();
    let words = "outside the folders this server may read (--root)";
    let parent = s.root.join("..").display().to_string();
    for dir in [outside.clone(), parent, secret.clone(), other.path().join("missing").display().to_string()] {
        let refused = s.err("list", json!({ "dir": dir }));
        assert_eq!(refused, format!("{dir}: {words}"));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        s.file("in.log", "12345");
        symlink(s.root.join("in.log"), s.root.join("inner.log")).unwrap();
        symlink(&secret, s.root.join("file-link")).unwrap();
        symlink(&outside, s.root.join("dir-link")).unwrap();
        symlink(s.root.join("nowhere"), s.root.join("broken-link")).unwrap();
        let root = s.root.display().to_string();
        let listed = s.ok("list", json!({ "dir": root }));
        assert!(listed.starts_with("2 entries") && listed.contains("inner.log\t5\t"), "{listed}");
        assert!(listed.contains("3 not described"), "{listed}");
        for told in ["file-link", "dir-link", "broken-link", "secret", outside.as_str()] {
            assert!(!listed.contains(told), "{told}: {listed}");
        }
        let link = s.root.join("dir-link").display().to_string();
        assert_eq!(s.err("list", json!({ "dir": link })), format!("{link}: {words}"));
    }
}

#[test]
fn list_with_devices() {
    // Allow control is off in an empty config: the folders are given all the same.
    let mut s = Server::start_with(true, true);
    let both = s.ok("list", json!({}));
    assert!(both.contains("--root") && both.contains("Allow control"), "{both}");
    // No --root: nothing on this computer is listed.
    let mut s = Server::start_with(false, true);
    let dir = s.root.display().to_string();
    assert!(s.err("list", json!({ "dir": dir })).contains("outside the folders"));
    assert!(s.err("list", json!({})).contains("Allow control"));
}

#[test]
fn a_file_that_changed_is_said() {
    let mut s = Server::start();
    let path = s.file("svc.log", LOG);
    let log = s.open(json!({ "paths": [path] }));
    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"2026-12-08 10:02:00.000 INFO [DB] more\n").unwrap();
    drop(file);
    let read = s.ok("read", json!({ "log": log }));
    assert!(read.contains("changed since open") && !read.contains("\tmore"), "{read}");
    std::fs::write(&path, "short\n").unwrap();
    let gone = s.err("read", json!({ "log": log }));
    assert!(gone.contains("open again"), "{gone}");
}

#[test]
fn only_so_many_logs_are_open() {
    let mut s = Server::start();
    let path = s.file("svc.log", LOG);
    for _ in 0..8 {
        s.open(json!({ "paths": [path] }));
    }
    let full = s.err("open", json!({ "paths": [path] }));
    assert!(full.contains("close"), "{full}");
    s.ok("close", json!({ "log": 1 }));
    s.open(json!({ "paths": [path] }));
}

/// An answer with no rows must not look like a clean log when the filter
/// itself cannot match.
#[test]
fn a_filter_nothing_can_match_says_why() {
    let mut s = Server::start();
    let path = s.file("svc.log", "2026-12-08 10:00:00.000 ERROR [net::http] refused\n2026-12-08 10:00:01.000 INFO [net::http] ok\n");
    s.ok("open", json!({ "paths": [path] }));
    let by_module = json!({ "module": { "show": ["net::http"] } });
    for tool in ["read", "count"] {
        let no = s.err(tool, json!({ "log": 1, "where": by_module }));
        assert!(no.contains("no row of this log has a module") && no.contains("template"), "{no}");
    }
    // A template names the column: the same filter works.
    s.ok("open", json!({ "paths": [path], "template": "%{TIMESTAMP:timestamp} %{LEVEL:level} [%{DATA:module}] %{GREEDY:message}" }));
    let read = s.ok("read", json!({ "log": 2, "where": by_module }));
    assert!(read.starts_with("2 rows") && read.contains("refused"), "{read}");
    // The column is there, the value is not: no rows, and said.
    let none = s.ok("read", json!({ "log": 2, "where": { "module": { "show": ["db"] } } }));
    assert!(none.starts_with("0 of 2 rows") && none.contains("no row has module \"db\""), "{none}");
}

/// The newest errors are errors, not the lines of their stack traces.
#[test]
fn read_pages_entries_not_stack_trace_lines() {
    let mut s = Server::start();
    let mut text = String::new();
    for i in 0..5 {
        text += &format!("2026-12-08 10:00:0{i}.000 ERROR [API] failed {i}\n    at a.B\n    at a.C\n");
    }
    let path = s.file("svc.log", &text);
    s.ok("open", json!({ "paths": [path] }));
    let errors = json!({ "level": { "show": ["ERROR"] } });
    let plain = s.ok("read", json!({ "log": 1, "last": 3, "where": errors, "columns": ["row", "message"] }));
    assert!(plain.contains("failed 2") && plain.contains("failed 4") && !plain.contains("failed 1"), "{plain}");
    assert!(!plain.contains("at a.B") && plain.contains("10 Continuation Lines not shown"), "{plain}");
    let whole = s.ok("read", json!({ "log": 1, "last": 3, "where": errors, "with_block": true, "fold": "off" }));
    assert_eq!(whole.matches("at a.B").count(), 3, "{whole}");
    assert!(whole.contains("failed 2") && !whole.contains("not shown"), "{whole}");
}
