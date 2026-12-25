//! The Device Shell over ADB, and the Terminal's own shell (`pipe`), against a fake adb server
//! with one device, which can be unplugged and plugged back
//! (`.scratch/device-shell-stability/issues/05-*.md`, `06-*.md`, `11-*.md`).

use log_core::device::{AdbHost, AdbRemote, ConnEvent, Connection, Device, Exec, Kind, Pipe, Shell, ShellEnd, ShellIn, SshRemote};
use log_core::remote::{Gate, MemorySecrets};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const SERIAL: &str = "emulator-5554";
const LISTED: &str = "emulator-5554          device product:sdk model:sdk device:emu64a transport_id:2\n";
/// How long after the sockets of an unplugged device close its list changes.
const LIST_LAG: Duration = Duration::from_millis(300);

/// The fake phone: whether it speaks shell v2, and whether it is plugged in.
struct Phone {
    v2: bool,
    plugged: AtomicBool,
    /// Every service asked on the device, oldest first.
    asked: Mutex<Vec<String>>,
    /// The window sizes a terminal was given.
    windows: Mutex<Vec<String>>,
    /// What `flood` got rid of so far, in bytes, and whether it ended.
    flooded: Arc<AtomicUsize>,
    flood_over: Arc<AtomicBool>,
    /// A ⌃C came.
    interrupted: Arc<AtomicBool>,
}

/// How much `flood` prints when it is all read.
const FLOOD: usize = 200_000_000;

fn block(text: &str) -> Vec<u8> {
    format!("{:04x}{text}", text.len()).into_bytes()
}

fn okay(rest: Vec<u8>) -> Vec<u8> {
    [b"OKAY".to_vec(), rest].concat()
}

fn packet(id: u8, data: &[u8]) -> Vec<u8> {
    [&[id][..], &(data.len() as u32).to_le_bytes(), data].concat()
}

fn read_service(s: &mut TcpStream) -> Option<String> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len).ok()?;
    let mut name = vec![0u8; usize::from_str_radix(std::str::from_utf8(&len).ok()?, 16).ok()?];
    s.read_exact(&mut name).ok()?;
    String::from_utf8(name).ok()
}

impl Phone {
    /// Starts the server; its port.
    fn start(v2: bool) -> (Arc<Phone>, u16) {
        let phone = Arc::new(Phone { v2, plugged: AtomicBool::new(true), asked: Mutex::default(), windows: Mutex::default(), flooded: Arc::default(), flood_over: Arc::default(), interrupted: Arc::default() });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let p = phone.clone();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let p = p.clone();
                // Err: the client went away.
                std::thread::spawn(move || p.serve(s));
            }
        });
        (phone, port)
    }

    fn plugged(&self) -> bool {
        self.plugged.load(Ordering::SeqCst)
    }

    fn plug(&self, on: bool) {
        self.plugged.store(on, Ordering::SeqCst);
    }

    fn serve(&self, mut s: TcpStream) -> std::io::Result<()> {
        let Some(first) = read_service(&mut s) else { return Ok(()) };
        match first.as_str() {
            "host:version" => s.write_all(&okay(block("0029"))),
            "host:track-devices-l" => {
                let mut told = self.plugged();
                s.write_all(&okay(block(if told { LISTED } else { "" })))?;
                loop {
                    std::thread::sleep(Duration::from_millis(20));
                    let now = self.plugged();
                    if now != told {
                        std::thread::sleep(LIST_LAG);
                        s.write_all(&block(if now { LISTED } else { "" }))?;
                        told = now;
                    }
                }
            }
            f if f.ends_with(":features") => s.write_all(&okay(block(if self.v2 { "shell_v2,cmd" } else { "cmd" }))),
            f if f == format!("host:transport:{SERIAL}") && self.plugged() => {
                s.write_all(b"OKAY")?;
                let Some(service) = read_service(&mut s) else { return Ok(()) };
                self.asked.lock().unwrap().push(service.clone());
                s.write_all(b"OKAY")?;
                match service.as_str() {
                    "shell:" => self.terminal(s),
                    // The login shell, or a command on a terminal.
                    pty if pty.starts_with("shell,v2,pty,TERM=xterm-256color:") => self.terminal(s),
                    // Any command: an empty line, and status 0.
                    _ if self.v2 => s.write_all(&[packet(1, b"\n"), packet(3, &[0])].concat()),
                    _ => s.write_all(b"\n"),
                }
            }
            _ => s.write_all(&[b"FAIL".to_vec(), block("device not found")].concat()),
        }
    }

    /// What the shell prints, as a packet or as it is.
    fn printed(&self, text: &[u8]) -> Vec<u8> {
        if self.v2 { packet(1, text) } else { text.to_vec() }
    }

    /// An interactive shell: it echoes what is typed; `exit 3` ends it, `flood`
    /// prints 200 MB while it goes on reading, unplugging cuts it.
    fn terminal(&self, mut s: TcpStream) -> std::io::Result<()> {
        s.write_all(&self.printed(b"$ "))?;
        s.set_read_timeout(Some(Duration::from_millis(20)))?;
        let (mut wire, mut line) = (Vec::new(), String::new());
        let mut buf = [0u8; 4096];
        while self.plugged() {
            match s.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => wire.extend_from_slice(&buf[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                Err(e) => return Err(e),
            }
            let typed = if self.v2 { self.stdin_of(&mut wire) } else { std::mem::take(&mut wire) };
            if typed.contains(&3) {
                self.interrupted.store(true, Ordering::SeqCst);
                continue;
            }
            s.write_all(&self.printed(&typed))?;
            line.push_str(&String::from_utf8_lossy(&typed));
            let Some(at) = line.find('\r') else { continue };
            let command: String = line.drain(..=at).collect();
            if let Some(status) = command.trim().strip_prefix("exit ") {
                if self.v2 {
                    s.write_all(&packet(3, &[status.parse().unwrap()]))?;
                }
                return Ok(());
            }
            if command.trim() == "flood" {
                let (mut to, piece) = (s.try_clone()?, self.printed(&[b'x'; 64 * 1024]));
                let (flooded, over) = (self.flooded.clone(), self.flood_over.clone());
                std::thread::spawn(move || {
                    while flooded.load(Ordering::SeqCst) < FLOOD && to.write_all(&piece).is_ok() {
                        flooded.fetch_add(piece.len(), Ordering::SeqCst);
                    }
                    over.store(true, Ordering::SeqCst);
                });
            }
        }
        Ok(())
    }

    /// Takes the whole packets out of `wire`; the bytes typed that were in them.
    fn stdin_of(&self, wire: &mut Vec<u8>) -> Vec<u8> {
        let mut typed = Vec::new();
        while wire.len() >= 5 {
            let len = u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize;
            if wire.len() < 5 + len {
                break;
            }
            let packet: Vec<u8> = wire.drain(..5 + len).collect();
            match packet[0] {
                0 => typed.extend_from_slice(&packet[5..]),
                5 => self.windows.lock().unwrap().push(String::from_utf8_lossy(&packet[5..]).into_owned()),
                _ => {}
            }
        }
        typed
    }
}

fn remote() -> AdbRemote {
    AdbRemote::new(Arc::new(SshRemote::guarded(Arc::new(MemorySecrets::default()), Gate::default())))
}

fn device(port: u16) -> Device {
    let mut d = Device::new("emu", Kind::Adb);
    d.adb_serial = SERIAL.into();
    d.adb_server = AdbHost::Address { host: "127.0.0.1".into(), port };
    d
}

fn connect(remote: &AdbRemote, d: &Device) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    remote.connect(d, tx);
    while let Some(ev) = rx.blocking_recv() {
        match ev {
            ConnEvent::Ready(_) => return,
            ConnEvent::Failed(e) => panic!("{e}"),
            _ => {}
        }
    }
    panic!("no answer");
}

fn wait<T>(what: impl std::future::Future<Output = T>) -> T {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async { tokio::time::timeout(Duration::from_secs(10), what).await.expect("in time") })
}

/// Reads `shell` until it printed `want`.
fn until(shell: &mut Shell, want: &str) {
    wait(async {
        let mut seen = String::new();
        while !seen.contains(want) {
            let Some(b) = shell.output.recv().await else { panic!("ended before {want:?}: {seen:?}") };
            seen.push_str(&String::from_utf8_lossy(&b));
        }
    })
}

/// Reads `shell` to its end; why it ended.
fn end(mut shell: Shell) -> ShellEnd {
    wait(async move {
        while shell.output.recv().await.is_some() {}
        shell.ended.await.expect("the reason is always told")
    })
}

fn send(shell: &Shell, text: &str) {
    shell.input.send(ShellIn::Data(text.as_bytes().to_vec())).unwrap();
}

// ----- 05: why it ended -------------------------------------------------------

#[test]
fn exit_and_an_unplugged_device_are_told_apart() {
    for v2 in [true, false] {
        let (phone, port) = Phone::start(v2);
        let (remote, d) = (remote(), device(port));
        connect(&remote, &d);

        let mut shell = remote.shell(&d, 80, 24).unwrap();
        until(&mut shell, "$ ");
        send(&shell, "exit 3\r");
        // The old `shell:` tells no status.
        assert_eq!(end(shell), ShellEnd::Exited { status: v2.then_some(3), signal: None }, "v2: {v2}");

        let mut shell = remote.shell(&d, 80, 24).unwrap();
        until(&mut shell, "$ ");
        phone.plug(false);
        assert_eq!(end(shell), ShellEnd::Lost, "v2: {v2}");

        // Plugged back, it connects and has a Shell again.
        phone.plug(true);
        connect(&remote, &d);
        let mut shell = remote.shell(&d, 80, 24).unwrap();
        send(&shell, "hello\r");
        until(&mut shell, "hello");

        let asked = phone.asked.lock().unwrap().clone();
        assert!(!asked.iter().any(|s| s.starts_with("sync:") || s.contains("ls ")), "no folder is listed to find out: {asked:?}");
    }
}

#[test]
fn close_ends_the_shell_and_its_socket() {
    let (_phone, port) = Phone::start(true);
    let (remote, d) = (remote(), device(port));
    connect(&remote, &d);
    let mut shell = remote.shell(&d, 80, 24).unwrap();
    until(&mut shell, "$ ");
    shell.input.send(ShellIn::Close).unwrap();
    assert_ne!(end(shell), ShellEnd::Lost);
}

// ----- 06: a flood ------------------------------------------------------------

fn wait_for(what: &str, within: Duration, f: impl Fn() -> bool) {
    let started = Instant::now();
    while !f() {
        assert!(started.elapsed() < within, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_flood_nobody_reads_waits_on_the_device_and_keys_still_go_out() {
    for v2 in [true, false] {
        let (phone, port) = Phone::start(v2);
        let (remote, d) = (remote(), device(port));
        connect(&remote, &d);
        let mut shell = remote.shell(&d, 80, 24).unwrap();
        until(&mut shell, "$ ");
        send(&shell, "flood\r");
        wait_for("the flood starts", Duration::from_secs(5), || phone.flooded.load(Ordering::SeqCst) > 0);
        std::thread::sleep(Duration::from_secs(2));
        let held = phone.flooded.load(Ordering::SeqCst);
        // What the app holds (under 1 MB) and the socket buffers of the system.
        assert!(held < 20_000_000, "v2: {v2}: {held} bytes left the device");
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(phone.flooded.load(Ordering::SeqCst), held, "v2: {v2}: it stands still");

        send(&shell, "\u{3}");
        wait_for("the \u{2303}C on the device", Duration::from_secs(1), || phone.interrupted.load(Ordering::SeqCst));

        // Close is heard though the reader waits for room: the socket closes.
        shell.input.send(ShellIn::Close).unwrap();
        wait_for("the end of the flood", Duration::from_secs(5), || phone.flood_over.load(Ordering::SeqCst));
        assert!(phone.flooded.load(Ordering::SeqCst) < FLOOD, "v2: {v2}: it was cut, not read to its end");
    }
}

// ----- 11: the Terminal's own shell -------------------------------------------

/// What the Terminal runs, in short: any command.
const LAUNCH: &str = "exec sh -c 'exec sh -il'";

/// Reads `pipe` until it printed `want`.
fn pipe_until(pipe: &mut Pipe, want: &str) {
    wait(async {
        let mut seen = String::new();
        while !seen.contains(want) {
            let Some(b) = pipe.output.recv().await else { panic!("ended before {want:?}: {seen:?}") };
            seen.push_str(&String::from_utf8_lossy(&b));
        }
    })
}

/// Reads `pipe` to its end.
fn pipe_ends(mut pipe: Pipe) {
    wait(async move { while pipe.output.recv().await.is_some() {} })
}

#[test]
fn a_pipe_is_a_command_on_a_wide_terminal_until_it_or_the_device_ends() {
    let (phone, port) = Phone::start(true);
    let (remote, d) = (remote(), device(port));
    let refused = remote.pipe(&d, LAUNCH).err();
    assert_eq!(refused.as_deref(), Some("emu is not connected"));
    connect(&remote, &d);

    // It ends when its command does.
    let mut pipe = remote.pipe(&d, LAUNCH).unwrap();
    pipe_until(&mut pipe, "$ ");
    pipe.input.send(ShellIn::Data(b"hello\r".to_vec())).unwrap();
    pipe_until(&mut pipe, "hello");
    assert!(phone.asked.lock().unwrap().contains(&format!("shell,v2,pty,TERM=xterm-256color:{LAUNCH}")));
    assert_eq!(*phone.windows.lock().unwrap(), vec!["50x200,0x0\0".to_string()]);
    pipe.input.send(ShellIn::Data(b"exit 0\r".to_vec())).unwrap();
    pipe_ends(pipe);

    // On Close.
    let mut pipe = remote.pipe(&d, LAUNCH).unwrap();
    pipe_until(&mut pipe, "$ ");
    pipe.input.send(ShellIn::Close).unwrap();
    pipe_ends(pipe);

    // And when the device goes.
    let mut pipe = remote.pipe(&d, LAUNCH).unwrap();
    pipe_until(&mut pipe, "$ ");
    phone.plug(false);
    pipe_ends(pipe);
}

#[test]
fn a_flood_in_a_pipe_waits_on_the_device() {
    let (phone, port) = Phone::start(true);
    let (remote, d) = (remote(), device(port));
    connect(&remote, &d);
    let mut pipe = remote.pipe(&d, LAUNCH).unwrap();
    pipe_until(&mut pipe, "$ ");
    pipe.input.send(ShellIn::Data(b"flood\r".to_vec())).unwrap();
    wait_for("the flood starts", Duration::from_secs(5), || phone.flooded.load(Ordering::SeqCst) > 0);
    std::thread::sleep(Duration::from_secs(2));
    let held = phone.flooded.load(Ordering::SeqCst);
    assert!(held < 20_000_000, "{held} bytes left the device");
    pipe.input.send(ShellIn::Data(vec![3])).unwrap();
    wait_for("the \u{2303}C on the device", Duration::from_secs(1), || phone.interrupted.load(Ordering::SeqCst));
    // Letting go of it ends it.
    drop(pipe);
    wait_for("the end of the flood", Duration::from_secs(5), || phone.flood_over.load(Ordering::SeqCst));
    assert!(phone.flooded.load(Ordering::SeqCst) < FLOOD, "it was cut, not read to its end");
}

#[test]
fn a_device_without_shell_v2_has_no_pipe_and_says_so_in_the_words_the_terminal_knows() {
    let (phone, port) = Phone::start(false);
    let (remote, d) = (remote(), device(port));
    connect(&remote, &d);
    let refused = remote.pipe(&d, LAUNCH).err();
    // `why` in log_nsh's `terminal/shell.rs` reads this: said once, not tried again.
    assert_eq!(refused.as_deref(), Some("emu cannot run commands"));
    assert!(!phone.asked.lock().unwrap().iter().any(|s| s.contains(LAUNCH)));
}

#[test]
fn live_settings_say_whether_the_device_is_connected() {
    let (phone, port) = Phone::start(true);
    let (remote, d) = (remote(), device(port));
    assert!(remote.live_settings(&d).is_none());
    connect(&remote, &d);
    assert_eq!(remote.live_settings(&d).map(|l| l.name), Some("emu".to_string()));
    phone.plug(false);
    wait_for("it is seen unplugged", Duration::from_secs(5), || remote.live_settings(&d).is_none());
}
