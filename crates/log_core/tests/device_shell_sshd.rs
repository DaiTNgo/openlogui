//! The Device Shell over a real sshd (`.scratch/device-shell-stability/`): what `FakeRemote`,
//! whose shell is written in Rust, cannot show. Needs a local sshd (`scripts/ssh-test-env.sh`):
//! `SSH_TEST_DIR`, `SSH_TEST_PORT`, `SSH_TEST_NO_SFTP_PORT`; skipped without them.
//!
//! A test says on stderr what it skipped, past the capture of `println!`; under nextest add
//! `--success-output immediate` to see it.
#![cfg(unix)]

use log_core::device::{Device, Exec, ExecOut, Files, Follow, Follows, Foreground, Remote, Shell, ShellEnd, ShellIn, SshRemote};
use log_core::live::SourceEvent;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

mod ssh_support;
use ssh_support::*;

/// The login shells a Device may have; those not installed here are skipped by name.
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "dash", "csh", "tcsh", "fish"];

/// What `command` prints on `d`.
fn exec(remote: &SshRemote, d: &Device, command: &str) -> Result<String, String> {
    let mut text = Vec::new();
    remote.exec(d, command, &AtomicBool::new(false), &mut |o| {
        if let ExecOut::Stdout(b) = o {
            text.extend(b);
        }
    })?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Waits up to `within` for `f`; how long it took.
fn wait_for(what: &str, within: Duration, mut f: impl FnMut() -> bool) -> Duration {
    let started = Instant::now();
    while !f() {
        assert!(started.elapsed() < within, "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
    started.elapsed()
}

/// A Device Shell and what it has printed so far.
struct Term {
    shell: Shell,
    seen: String,
    rt: tokio::runtime::Runtime,
}

impl Term {
    fn open(remote: &SshRemote, d: &Device) -> Term {
        let shell = remote.shell(d, 80, 24).unwrap();
        Term { shell, seen: String::new(), rt: tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap() }
    }

    fn send(&self, text: &str) {
        self.shell.input.send(ShellIn::Data(text.as_bytes().to_vec())).unwrap();
    }

    /// Reads until `want` was printed since the last call; what came with it.
    fn until(&mut self, want: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(at) = self.seen.find(want) {
                return self.seen.drain(..at + want.len()).collect();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let output = &mut self.shell.output;
            // The timer is made inside the runtime.
            match self.rt.block_on(async { tokio::time::timeout(left, output.recv()).await }) {
                Ok(Some(b)) => self.seen.push_str(&String::from_utf8_lossy(&b)),
                Ok(None) => panic!("the Shell ended before {want:?}: {:?}", self.seen),
                Err(_) => panic!("never printed {want:?}: {:?}", self.seen),
            }
        }
    }

    /// Reads to the end of the Shell, up to `within`; why it ended.
    fn end(self, within: Duration) -> ShellEnd {
        let Term { mut shell, rt, .. } = self;
        rt.block_on(async {
            tokio::time::timeout(within, async {
                while shell.output.recv().await.is_some() {}
                shell.ended.await.expect("the reason is always told")
            })
            .await
            .expect("the Shell ends")
        })
    }
}

fn exited(status: u32) -> ShellEnd {
    ShellEnd::Exited { status: Some(status), signal: None }
}

// ----- 01: the parts themselves -----------------------------------------------

#[test]
fn bash_starts_runs_a_command_and_hears_a_resize() {
    let Some(sshd) = sshd() else { return };
    if !sshd.has("bash") {
        return;
    }
    let (remote, d) = (remote(), sshd.device("bash-1", "bash", sshd.port));
    connect(&remote, &d).unwrap();
    let mut t = Term::open(&remote, &d);
    // The command's echo has the quotes, its output not.
    t.send("echo one''two\r");
    t.until("onetwo");
    t.shell.input.send(ShellIn::Resize(100, 40)).unwrap();
    t.send("stty size\r");
    t.until("40 100");
    t.shell.input.send(ShellIn::Close).unwrap();
}

#[test]
fn each_key_signs_in_with_its_login_shell() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for shell in SHELLS {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("login-{shell}"), shell, sshd.port);
        connect(&remote, &d).unwrap();
        let said = exec(&remote, &d, "echo login=$SHELL").unwrap();
        assert!(said.trim().ends_with(&format!("/{shell}")), "{shell}: {said:?}");
    }
}

#[test]
fn a_server_without_sftp_lists_nothing_and_runs_commands() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("no-sftp-1", "sh", sshd.no_sftp));
    connect(&remote, &d).unwrap();
    assert!(remote.list(&d, "/").is_err());
    assert_eq!(exec(&remote, &d, "echo here").unwrap(), "here\n");
}

#[test]
fn a_connection_can_be_cut_hung_and_brought_back() {
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    let (remote, d) = (remote(), sshd.device("net-1", "sh", net.port));
    connect(&remote, &d).unwrap();
    net.cut();
    wait_for("the connection seen as cut", Duration::from_secs(10), || connect(&remote, &d).is_err());
    net.back();
    connect(&remote, &d).unwrap();

    net.hang();
    let mut raw = TcpStream::connect(("127.0.0.1", net.port)).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let mut banner = [0u8; 4];
    let e = raw.read(&mut banner).unwrap_err();
    assert!(matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut), "no byte and no close: {e}");
    net.back();
    raw.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    raw.read_exact(&mut banner).unwrap();
    assert_eq!(&banner, b"SSH-");
}

// ----- 02: any login shell ----------------------------------------------------

#[test]
fn the_shell_starts_with_any_login_shell() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for shell in SHELLS {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("starts-{shell}"), shell, sshd.port);
        connect(&remote, &d).unwrap();
        let mut t = Term::open(&remote, &d);
        t.send("echo one''two\r");
        let said = t.until("onetwo");
        assert!(!said.contains("LOG_NSH_PID"), "{shell}: the pid line is not shown: {said:?}");
        // The pid is the shell's own, so its folder is found (Files follows it).
        let pid = t.shell.pid.load(Ordering::SeqCst);
        assert_ne!(pid, 0, "{shell}");
        t.send("cd /usr/lib && echo mo''ved\r");
        t.until("moved");
        assert_eq!(remote.shell_cwd(&d, pid).as_deref(), Some("/usr/lib/"), "{shell}");
        t.shell.input.send(ShellIn::Close).unwrap();
    }
}

#[test]
fn a_refused_account_says_why() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("nologin-1", "nologin", sshd.port));
    connect(&remote, &d).unwrap();
    Term::open(&remote, &d).until("This account is currently not available.");
}

// ----- 04: why it ended -------------------------------------------------------

#[test]
fn exit_ends_the_shell_with_and_without_sftp() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for (name, port) in [("exit-sftp", sshd.port), ("exit-no-sftp", sshd.no_sftp)] {
        let d = sshd.device(name, "sh", port);
        connect(&remote, &d).unwrap();
        for (typed, status) in [("true; exit\r", 0), ("exit 3\r", 3)] {
            let mut t = Term::open(&remote, &d);
            t.send("echo one''two\r");
            t.until("onetwo");
            t.send(typed);
            assert_eq!(t.end(Duration::from_secs(10)), exited(status), "{name}: {typed:?}");
        }
    }
}

#[test]
fn a_killed_shell_ended_too() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("killed-1", "sh", sshd.port));
    connect(&remote, &d).unwrap();
    let t = Term::open(&remote, &d);
    t.send("kill -KILL $$\r");
    // 137 when the account's own shell stayed above it to run the forced command.
    let end = t.end(Duration::from_secs(10));
    assert!(end == ShellEnd::Exited { status: None, signal: Some("KILL".into()) } || end == exited(137), "{end:?}");
}

#[test]
fn a_cut_connection_is_lost_also_when_it_is_back_at_once() {
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    let (remote, d) = (remote(), sshd.device("cut-1", "sh", net.port));
    for back_at_once in [false, true] {
        net.back();
        connect(&remote, &d).unwrap();
        let mut t = Term::open(&remote, &d);
        t.send("echo one''two\r");
        t.until("onetwo");
        net.cut();
        if back_at_once {
            net.back();
        }
        assert_eq!(t.end(Duration::from_secs(10)), ShellEnd::Lost, "back at once: {back_at_once}");
    }
}

#[test]
fn a_hung_connection_is_lost_after_the_keepalive_limit() {
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    // The shortest a Device may have: asked at 5 s of silence, lost at 10 s.
    let d = sshd.device_with("hung-1", "sh", net.port, |s| {
        s.keepalive_interval_secs = 5;
        s.keepalive_max_missed = 1;
    });
    let remote = remote();
    connect(&remote, &d).unwrap();
    let mut t = Term::open(&remote, &d);
    t.send("echo one''two\r");
    t.until("onetwo");
    net.hang();
    let started = Instant::now();
    assert_eq!(t.end(Duration::from_secs(30)), ShellEnd::Lost);
    assert!(started.elapsed() > Duration::from_secs(8), "lost too soon: {:?}", started.elapsed());
}

// ----- 15: what runs in it ----------------------------------------------------

#[test]
fn a_program_in_the_foreground_is_busy_and_a_job_in_the_background_is_not() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for shell in SHELLS {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("runs-{shell}"), shell, sshd.port);
        connect(&remote, &d).unwrap();
        let mut t = Term::open(&remote, &d);
        t.send("echo one''two\r");
        t.until("onetwo");
        let pid = t.shell.pid.load(Ordering::SeqCst);
        let runs = |want: Foreground| {
            wait_for(&format!("{shell}: {want:?}"), Duration::from_secs(10), || remote.shell_foreground(&d, pid) == Some(want.clone()));
        };
        runs(Foreground::Idle);
        t.send("sleep 100\r");
        runs(Foreground::Busy(Some("sleep".into())));
        t.send("\x03");
        runs(Foreground::Idle);
        t.send("sleep 5 &\r");
        t.send("echo three''four\r");
        t.until("threefour");
        runs(Foreground::Idle);
        t.shell.input.send(ShellIn::Close).unwrap();
    }
}

#[test]
fn a_server_that_hangs_does_not_say_what_runs_within_a_second() {
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    let (remote, d) = (remote(), sshd.device("runs-hung", "sh", net.port));
    connect(&remote, &d).unwrap();
    let mut t = Term::open(&remote, &d);
    t.send("echo one''two\r");
    t.until("onetwo");
    let pid = t.shell.pid.load(Ordering::SeqCst);
    net.hang();
    let started = Instant::now();
    assert_eq!(remote.shell_foreground(&d, pid), None);
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    net.back();
}

// ----- 06: a flood ------------------------------------------------------------

#[test]
fn a_flood_nobody_reads_waits_on_the_server_and_a_follow_goes_on() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("flood-1", "sh", sshd.port));
    let at = |name: &str| sshd.dir.join(format!("flood-{}-{name}", std::process::id()));
    let (count, done, log) = (at("count"), at("done"), at("app.log"));
    std::fs::write(&log, "first\n").unwrap();
    connect(&remote, &d).unwrap();
    let follow = remote.follow(&d, &Follow::File(log.to_string_lossy().into_owned()), 1000).unwrap();
    // Whether the follow gave a line `want` by now.
    let followed = |want: &str| {
        let mut found = false;
        while let Ok(ev) = follow.events.try_recv() {
            if let SourceEvent::Tail { lines, .. } | SourceEvent::Append { lines, .. } = ev {
                found |= lines.iter().any(|l| l == want);
            }
        }
        found
    };
    // A file opens at its end: its first event is an empty Tail, and only then are lines followed.
    wait_for("the follow opens", Duration::from_secs(10), || matches!(follow.events.try_recv(), Ok(SourceEvent::Tail { .. })));

    let mut t = Term::open(&remote, &d);
    t.send("echo one''two\r");
    t.until("onetwo");
    // Pieces of 1 MB, 200 of them; the file says how many got out.
    let (c, e) = (count.display(), done.display());
    t.send(&format!("i=0; while [ $i -lt 200 ]; do head -c 1000000 /dev/zero | tr '\\0' x; i=$((i+1)); echo $i > '{c}'; done\r"));
    let out = || std::fs::read_to_string(&count).ok().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
    wait_for("the flood starts", Duration::from_secs(10), || out() > 0);
    std::thread::sleep(Duration::from_secs(3));
    let held = out();
    // Up to 5 MB held by the app, and what the sshd and the system hold.
    assert!(held < 12, "{held} MB left the shell with nobody reading");

    // The same connection still carries a Live follow.
    let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    for line in ["second", "third"] {
        writeln!(file, "{line}").unwrap();
        wait_for("a line followed during the flood", Duration::from_secs(10), || followed(line));
    }
    assert!(out() < 12, "it still stands");

    // Read again, the flood goes on; a ⌃C ends it, and the shell takes the next command.
    let Term { shell, rt, .. } = &mut t;
    let mut read_until = |what: &str, within: Duration, f: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !f() {
            assert!(started.elapsed() < within, "never: {what}");
            rt.block_on(async {
                let _ = tokio::time::timeout(Duration::from_millis(20), shell.output.recv()).await;
            });
        }
    };
    read_until("the flood goes on", Duration::from_secs(20), &|| out() > held);
    shell.input.send(ShellIn::Data(vec![3])).unwrap();
    shell.input.send(ShellIn::Data(format!(": > '{e}'\r").into_bytes())).unwrap();
    read_until("the end of the flood after a ⌃C", Duration::from_secs(1), &|| done.exists());
    assert!(out() < 200, "it was ended, not read to its end");
    for f in [&count, &done, &log] {
        let _ = std::fs::remove_file(f);
    }
}
