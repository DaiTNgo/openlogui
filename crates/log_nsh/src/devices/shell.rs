//! Devices: the Shell of a Device tab.

use crate::devices::Conn;
use crate::devices::DPanel;
use crate::devices::TRANSCRIPT_MAX;
use crate::devices::answer;
use crate::devices::connect;
use crate::devices::disconnect;
use crate::devices::lost;
use crate::devices::set_list_focus;
use crate::devices::side;
use crate::devices::trust;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device::Foreground;
use log_core::device::ShellEnd;
use log_core::device::ShellIn;
use log_core::device;
use nsh_base::Terminal;
use nsh_base::TerminalApi;
use std::sync::atomic::Ordering;
use std::time::Duration;
use super::nav::list;
use super::replay;

// ----- the Shell --------------------------------------------------------------

/// How long a Shell that prints faster than it is shown leaves the app to itself between two
/// pieces: about a frame's half, so one piece is drawn once.
const FLOOD_PAUSE: Duration = Duration::from_millis(8);

/// Starts a Shell (a new one replaces the current): its output goes to the
/// Terminal. A Shell that ends says why: `exit` (then Enter or New Shell), or
/// the connection dropped (then it reconnects by itself).
pub fn start_shell(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let (old, generation) = side(name, |s| {
        s.shell_gen += 1;
        s.starting = true;
        s.pid = None;
        (s.shell.take(), s.shell_gen)
    });
    // A New Shell starts on an empty screen; the first one goes on under what connecting printed.
    if let Some(o) = old {
        let _ = o.send(ShellIn::Close);
        side(name, |s| s.transcript.clear());
        if let Some(api) = term_api(name) {
            api.reset();
        }
    }
    w.dev.update(name, |rt| {
        rt.shell_ended = false;
        rt.shell_menu = false;
        rt.shell_cwd = None;
    });
    let n = name.to_string();
    let (cols, rows) = side(name, |s| s.term_size).unwrap_or((120, 32));
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || device::remote().need_commands(&d)?.shell(&d, cols, rows)).await.unwrap_or_else(|e| Err(e.to_string()));
            let mut sh = match r {
                Ok(sh) => sh,
                Err(e) => {
                    // Another Shell was started, the connection was lost or the tab closed meanwhile.
                    if side(&n, |s| s.shell_gen) != generation {
                        return;
                    }
                    side(&n, |s| s.starting = false);
                    say(&n, &format!("Could not start a shell: {}. Press Enter to try again.", super::conn::reason(&e)));
                    w.dev.update(&n, |rt| rt.shell_ended = true);
                    return;
                }
            };
            if side(&n, |s| s.shell_gen) != generation {
                let _ = sh.input.send(ShellIn::Close);
                return;
            }
            let size = side(&n, |s| {
                s.starting = false;
                s.shell = Some(sh.input.clone());
                s.pid = Some(sh.pid.clone());
                s.term_size
            });
            // The Terminal may have changed size while the Shell was opening.
            if let Some((c, r)) = size.filter(|size| *size != (cols, rows)) {
                let _ = sh.input.send(ShellIn::Resize(c, r));
            }
            while let Some(bytes) = sh.output.recv().await {
                if side(&n, |s| s.shell_gen) != generation {
                    return;
                }
                write_term(&n, &bytes);
                // More came while this was shown: a flood. The app draws and hears keys (a ⌃C)
                // before the next piece, which takes all that came until then.
                if sh.output.is_waiting() {
                    timer(FLOOD_PAUSE).await;
                }
            }
            if side(&n, |s| s.shell_gen) != generation {
                return;
            }
            let exited = matches!(sh.ended.await, Ok(ShellEnd::Exited { .. }));
            // Another Shell was started, or the tab closed, meanwhile.
            if side(&n, |s| s.shell_gen) != generation {
                return;
            }
            if exited && w.dev.rt_of(&n).conn == Conn::On {
                side(&n, |s| {
                    s.shell = None;
                    s.pid = None;
                });
                say_after_program(&n, "The shell ended. Press Enter for a new one.");
                w.dev.update(&n, |rt| rt.shell_ended = true);
            } else {
                lost(w, &n);
            }
        })
    });
}

/// The last `lines` lines of what the Shell of `name` printed, as text (escape sequences gone, a
/// line rewritten with a carriage return as it ends), at most `max` bytes: read only, for agents.
/// Nothing is typed. A password is never in it (the Shell does not echo one).
pub fn shell_tail(name: &str, lines: usize, max: usize) -> String {
    let raw = side(name, |s| s.transcript.clone());
    let text = crate::kit::ansi::strip(&String::from_utf8_lossy(&raw));
    let all: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or("")).collect();
    let from = all.len().saturating_sub(lines);
    let mut out = all[from..].join("\n").trim_end().to_string();
    if out.len() > max {
        let mut cut = out.len() - max;
        while !out.is_char_boundary(cut) {
            cut += 1;
        }
        out = out[cut..].to_string();
    }
    out
}

pub(super) fn term_api(name: &str) -> Option<std::rc::Rc<TerminalApi>> {
    side(name, |s| s.term).and_then(|t| t.api::<TerminalApi>())
}

/// Shows Shell output and keeps it for a Terminal made later.
pub(super) fn write_term(name: &str, bytes: &[u8]) {
    side(name, |s| {
        s.transcript.extend_from_slice(bytes);
        // Cut now and then, not on every write: a cut moves all that stays.
        if s.transcript.len() > TRANSCRIPT_MAX + TRANSCRIPT_MAX / 4 {
            replay::keep_last(&mut s.transcript, TRANSCRIPT_MAX);
        }
    });
    if let Some(api) = term_api(name) {
        api.write_bytes(bytes);
    }
}

/// A line of the Shell's own (not the Device's): what connecting does.
pub(super) fn say(name: &str, line: &str) {
    write_term(name, format!("{line}\r\n").as_bytes());
}

/// Ends what a program cut in its middle left on in the terminal: the alternate screen, a scroll
/// region (the cursor stays), a hidden cursor, a color, the line drawing characters, and the
/// application cursor and bracketed paste modes.
const LEAVE_PROGRAM: &str = "\x1b[?1049l\x1b7\x1b[r\x1b8\x1b[?25h\x1b[0m\x1b(B\x0f\x1b[?1l\x1b[?2004l";

/// [`say`] once a Shell is gone: on the normal screen and a line of its own, whatever ran in it. A
/// new Shell goes on under it.
pub(super) fn say_after_program(name: &str, line: &str) {
    write_term(name, LEAVE_PROGRAM.as_bytes());
    say(name, &format!("\r\n{line}"));
}

pub(super) fn focus_term(name: &str) {
    if let Some(api) = term_api(name) {
        api.focus();
    }
}

/// What is typed in a Device tab's Shell. While connecting it answers the
/// question printed there (a passphrase is not echoed, as `ssh` does;
/// ⌃C cancels); with no Shell, Enter alone starts it again ([`shell_again`])
/// and the rest is dropped; else it goes to the Device's shell ([`super::send_text`]).
pub fn term_input(w: Ws, name: &str, data: &str) {
    set_list_focus(w.dev, name, false);
    let rt = w.dev.rt_of(name);
    match rt.conn {
        // An answer of the Terminal's own, an arrow: a sequence is no part of an answer typed here.
        Conn::Connecting if data.starts_with('\x1b') && !data.starts_with("\x1b[200~") => {}
        Conn::Connecting => {
            let asking = rt.host_key.is_some() || rt.ask.is_some();
            let echo = rt.host_key.is_some() || rt.ask.as_ref().is_some_and(|q| q.prompts.first().is_some_and(|p| p.1));
            for c in data.chars() {
                match c {
                    '\x03' => {
                        write_term(name, b"^C\r\n");
                        disconnect(w, name);
                        say(name, "Cancelled. Press Enter to connect again.");
                        w.dev.update(name, |rt| rt.log = true);
                        return;
                    }
                    _ if !asking => {}
                    '\r' | '\n' => {
                        let typed = w.dev.rt_of(name).answer;
                        write_term(name, b"\r\n");
                        w.dev.update(name, |rt| rt.answer.clear());
                        if rt.host_key.is_some() {
                            match typed.trim().to_ascii_lowercase().as_str() {
                                "yes" | "y" => trust(w, name, true),
                                "no" | "n" => {
                                    trust(w, name, false);
                                    say(name, "Not trusted.");
                                }
                                _ => write_term(name, b"Please type yes or no: "),
                            }
                        } else {
                            answer(w, name, Some(vec![typed]));
                        }
                        return;
                    }
                    '\x7f' | '\x08' => {
                        let had = w.dev.rt_of(name).answer.pop().is_some();
                        w.dev.update(name, |rt| {
                            rt.answer.pop();
                        });
                        if echo && had {
                            write_term(name, b"\x08 \x08");
                        }
                    }
                    c if !c.is_control() => {
                        w.dev.update(name, |rt| rt.answer.push(c));
                        if echo {
                            write_term(name, c.to_string().as_bytes());
                        }
                    }
                    _ => {}
                }
            }
        }
        // Enter alone: a paste is dropped, as there is no Shell.
        _ if matches!(data, "\r" | "\n") && side(name, |s| s.shell.is_none()) => shell_again(w, name),
        Conn::Off => {}
        Conn::On | Conn::Lost => super::send_text(w, name, data),
    }
}

/// Starts the Shell of `name` when it has none: connects first when it is not connected. Nothing
/// more while that is under way.
pub fn shell_again(w: Ws, name: &str) {
    match w.dev.rt_with(name, |rt| rt.conn) {
        Conn::Off | Conn::Lost => connect(w, name),
        Conn::On if side(name, |s| s.shell.is_none() && !s.starting) => start_shell(w, name),
        Conn::On | Conn::Connecting => {}
    }
}

/// What the Terminal sends: keys typed, and its size.
pub fn shell_input(name: &str, m: ShellIn) {
    if let ShellIn::Resize(c, r) = &m {
        side(name, |s| s.term_size = Some((*c, *r)));
    }
    if let Some(sh) = side(name, |s| s.shell.clone()) {
        let _ = sh.send(m);
    }
}

/// The Terminal of a Device tab was made: it shows what the Shell printed so far. What was asked
/// of the terminal in it is left out: the Terminal before answered it, and an answer now would be typed.
pub fn attach_term(name: &str, r: ComponentRef<Terminal>) {
    side(name, |s| s.term = Some(r));
    let name = name.to_string();
    // Its API is there once it is mounted, and what was printed is written at its own size once it is laid out.
    set_timeout(Duration::from_millis(1), move || {
        let bytes = side(&name, |s| replay::without_questions(&s.transcript));
        if let Some(api) = term_api(&name) {
            api.write_bytes(&bytes);
            // Typing goes to the Shell: a question of connecting is answered there.
            api.focus();
        }
    });
}

/// Drops the lines above the screen (xterm's `ESC [ 3 J`).
const FORGET_SCROLLBACK: &[u8] = b"\x1b[3J";

/// Clear of the Shell's menu: an empty screen with a fresh prompt. While a program runs it is sent
/// nothing, and only what scrolled off the screen goes: what is on it is the program's.
pub fn clear_shell(w: Ws, name: &str) {
    let n = name.to_string();
    super::ending::foreground(w, name, move |said| {
        if matches!(said, Some(Foreground::Busy(_))) {
            write_term(&n, FORGET_SCROLLBACK);
            return;
        }
        side(&n, |s| s.transcript.clear());
        if let Some(api) = term_api(&n) {
            api.reset();
        }
        // Ask the shell for a fresh prompt.
        shell_input(&n, ShellIn::Data(b"\x0c".to_vec()));
    });
}

/// The text the Terminal shows (for tests and Copy).
pub fn shell_text(name: &str) -> String {
    term_api(name).map(|a| a.text()).unwrap_or_default()
}

/// Files follows the Shell: when the Shell's folder changes (`cd`), Files
/// lists it. The folder the Shell starts in does not move Files away from
/// the Default Logs; `now` (the toggle was turned on) goes there at once.
pub fn sync_cwd(w: Ws, name: &str, now: bool) {
    let wanted = w.dev.rt_with(name, |rt| rt.follow_cwd && rt.conn == Conn::On && rt.dock && rt.panel == DPanel::Files && !device::is_glob(&rt.path));
    if !wanted {
        return;
    }
    let Some(d) = w.dev.get(name) else { return };
    if !d.kind.has_full_files() {
        return;
    }
    let Some(pid) = side(name, |s| s.pid.as_ref().map(|p| p.load(Ordering::SeqCst))) else { return };
    let n = name.to_string();
    spawn(async move {
        let cwd = blocking(move || device::remote().commands(&d).and_then(|r| r.shell_cwd(&d, pid))).await.ok().flatten();
        let Some(cwd) = cwd else { return };
        let (known, follow, dir, on) = w.dev.rt_with(&n, |rt| (rt.shell_cwd.clone(), rt.follow_cwd, rt.dir.clone(), rt.conn == Conn::On));
        let moved = known.as_ref().is_some_and(|c| c != &cwd);
        // Written only when it changed: `update` wakes every reader of `w.dev.rt`, and this runs every 1.5 s.
        if known.as_ref() != Some(&cwd) {
            w.dev.update(&n, |rt| rt.shell_cwd = Some(cwd.clone()));
        }
        if (moved || now) && follow && dir != cwd && on {
            list(w, &n, &cwd);
        }
    });
}
