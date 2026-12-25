//! The console's own memory: its lines, what is typed, the question asked, the prompt's folders.

use crate::terminal::{Kind, Said};
use nsh_core::prelude::*;
use std::collections::HashMap;
use std::time::Duration;

/// How long after a command ends its lines are counted (a Live space's
/// lines come a little after what caused them).
pub(super) const SETTLE: Duration = Duration::from_millis(600);

/// A line of the console.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
    /// A command's result line: the part of `text` saying "12 new lines in
    /// api-prod" (when more than 0), and the lines it means.
    pub link: Option<(std::ops::Range<usize>, Caused)>,
    /// A `!` line typed: what is known of its run.
    pub typed: Option<Typed>,
}

/// A `!` line typed in the Terminal: what saving it as a command needs.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Typed {
    /// Its number: it stays the same while the console drops older lines.
    pub id: u64,
    /// The folder and home of the Terminal's own shell when the line was sent
    /// to it; `None`: the login folder, or it ran in no such shell.
    pub folder: Option<(String, String)>,
    /// The same when it ended, as that shell told.
    pub ended_in: Option<(String, String)>,
    /// The Device it ran on, and whether it ended well there (not while it runs, nor when stopped).
    pub device: Option<String>,
    pub ok: bool,
    /// The shell could not run it: no such command, or not one that runs.
    pub no_command: bool,
}

impl Said for Line {
    fn said(kind: Kind, text: String) -> Self {
        Line { kind, text, link: None, typed: None }
    }
    fn text(&self) -> &str {
        &self.text
    }
}

/// The lines a command caused in the Live Log Space `id` (file `part`
/// alone, or merged; `space` is the key of that view): each one's file and
/// place among every line it held, so they are found while rows move.
#[derive(Clone, PartialEq, Debug)]
pub struct Caused {
    pub space: u64,
    pub id: u64,
    pub part: Option<usize>,
    pub lines: Vec<(usize, i64)>,
    pub what: String,
}

/// The Terminal's signals: one field of `Ws`.
#[derive(Clone, Copy)]
pub struct Term {
    pub(in crate::live::console) open: Signal<bool>,
    /// What is typed.
    pub(in crate::live::console) q: Signal<String>,
    /// The picked row of the `/` list.
    pub(in crate::live::console) sel: Signal<usize>,
    pub(in crate::live::console) lines: Signal<Vec<Line>>,
    /// How many places the lines moved up since the start, as old ones went
    /// ([`crate::terminal::keep`]): a line's place plus this never changes.
    pub(super) moved: Signal<usize>,
    /// The lines above the one being saved that are saved with it, by number.
    pub(super) save_added: Signal<Vec<u64>>,
    /// The name field under a line being saved, and whether it has the keyboard focus.
    pub(super) save_field: ElementRef,
    pub(super) save_focused: Signal<bool>,
    /// The number of the `!` line typed last ([`Typed::id`]).
    typed_last: Signal<u64>,
    pub(in crate::live::console) caused: Signal<Option<Caused>>,
    /// Lines typed before (oldest first), and where ↑ is among them: in
    /// memory for this run of the app only, never written to a file.
    pub(in crate::live::console) history: Signal<Vec<String>>,
    pub(in crate::live::console) hist_at: Signal<Option<usize>>,
    /// A command is running: what is typed waits.
    pub(in crate::live::console) busy: Signal<bool>,
    /// The command running is a `!` line in the Terminal's own shell, the
    /// program it starts named so ("docker"): Enter sends what is typed to
    /// it as its input ([`term_shell::input`]), and the prompt names it.
    pub(in crate::live::console) feeding: Signal<Option<String>>,
    pub(in crate::live::console) focused: Signal<bool>,
    /// The console's text selected now (empty: none).
    pub(in crate::live::console) selected: Signal<String>,
    pub(in crate::live::console) field: ElementRef,
    pub(in crate::live::console) scroller: ElementRef,
    /// The Devices of the Log Space shown that have a Shell (see [`device_name`]).
    pub(super) shell: Memo<Vec<String>>,
    /// The Device the user chose when the Terminal asked, kept until a row of
    /// another Device is selected or another Log Space shows.
    pub(super) chosen: Signal<Option<String>>,
    /// A line waiting for "Run on which Device?" to be answered.
    pub(in crate::live::console) which: Signal<Option<String>>,
    /// A line waiting for "Run /restart on prod-2?" to be answered.
    pub(in crate::live::console) confirm: Signal<Option<String>>,
    /// The question's Run: it takes the keyboard focus while it is asked.
    pub(super) ask_run: ElementRef,
    /// The question's Run has the keyboard focus: only then do Enter and
    /// Esc answer it.
    pub(super) ask_focused: Signal<bool>,
    /// The field had the focus when the question came: it gets it back after.
    pub(super) ask_back: Signal<bool>,
    /// Which runs are still wanted: Stop moves it on, and every run started
    /// before it is no longer live (its step ends on the Device).
    pub(super) run_gen: Signal<u64>,
    /// The Log Space whose own shell the `!` line running runs in (None: a
    /// Terminal Command): closing it ends the run ([`Term::forget_shells`]).
    pub(super) run_space: Signal<Option<u64>>,
    /// The folder and home of each own shell (`term_shell`), by Log Space id
    /// and Device name, for the prompt: in memory only, never in a file.
    pub(in crate::live::console) cwd: Signal<HashMap<(u64, String), (String, String)>>,
    /// The names a Tab on a `!` line offered (more than one), and where the
    /// word they complete starts in the line.
    pub(in crate::live::console) comp: Signal<Option<(usize, Vec<String>)>>,
    /// Moved on by each Tab: an answer for an older one is dropped.
    pub(super) comp_gen: Signal<u64>,
    /// `/bookmark [note]` was typed: its number (so the same note twice is two asks) and the note.
    /// Plain data: `marks/` (above this folder) reads it in an Effect and keeps the lines.
    bookmark_asked: Signal<Option<(u64, String)>>,
}

impl Term {
    /// `/bookmark [note]` asked, most recent: read by `marks::kept::install`.
    pub fn bookmark_asked(self) -> ReadSignal<Option<(u64, String)>> {
        self.bookmark_asked.read_only()
    }

    pub(super) fn ask_bookmark(self, note: &str) {
        let n = self.bookmark_asked.with_untracked(|a| a.as_ref().map_or(0, |(n, _)| n + 1));
        self.bookmark_asked.set(Some((n, note.to_string())));
    }

    /// Adds lines to the console, which keeps the newest ones.
    pub(super) fn add(self, kind: Kind, lines: impl IntoIterator<Item = String>) {
        let mut moved = 0;
        self.lines.update(|v| moved = crate::terminal::keep(v, lines.into_iter().map(|t| Line::said(kind, t))));
        if moved > 0 {
            self.moved.update(|m| *m += moved);
        }
    }

    /// Adds the `!` line `line` as it was typed; gives its [`Typed::id`].
    pub(super) fn add_typed(self, line: String) -> u64 {
        let id = self.typed_last.get_untracked() + 1;
        self.typed_last.set(id);
        self.add(Kind::You, [line]);
        self.lines.update(|v| {
            if let Some(l) = v.last_mut() {
                l.typed = Some(Typed { id, ..Typed::default() });
            }
        });
        id
    }

    /// The `!` line `id` changes, if the console still has it.
    pub(super) fn update_typed(self, id: u64, f: impl FnOnce(&mut Typed)) {
        self.lines.update(|v| {
            if let Some(t) = v.iter_mut().rev().filter_map(|l| l.typed.as_mut()).find(|t| t.id == id) {
                f(t);
            }
        });
    }

    /// The Terminal's own shells of Log Space `id` ended: the folders its prompt showed are forgotten,
    /// and a `!` line running there is stopped, so the prompt takes a line again at once.
    pub fn forget_shells(self, id: u64) {
        self.cwd.update(|m| m.retain(|(space, _), _| *space != id));
        if self.busy.get_untracked() && self.run_space.get_untracked() == Some(id) {
            self.run_gen.update(|g| *g += 1);
            self.busy.set(false);
            self.feeding.set(None);
            log::info!("terminal command stopped: its Log Space {id} was closed or went Dormant");
            self.add(Kind::Note, ["Stopped".to_string()]);
        }
    }
}

impl Term {
    /// Made once with the window's state; `shell` is the Devices of the Log Space shown that have a Shell ([`super::shell_devices`]).
    pub fn new(shell: Memo<Vec<String>>) -> Self {
        Term {
            shell,
            chosen: signal(None),
            which: signal(None),
            open: signal(false),
            q: signal(String::new()),
            sel: signal(0),
            lines: signal(Vec::new()),
            moved: signal(0),
            save_added: signal(Vec::new()),
            save_field: element_ref(),
            save_focused: signal(false),
            typed_last: signal(0),
            caused: signal(None),
            history: signal(Vec::new()),
            hist_at: signal(None),
            busy: signal(false),
            feeding: signal(None),
            focused: signal(false),
            selected: signal(String::new()),
            field: element_ref(),
            scroller: element_ref(),
            confirm: signal(None),
            ask_run: element_ref(),
            ask_focused: signal(false),
            ask_back: signal(false),
            run_gen: signal(0),
            run_space: signal(None),
            cwd: signal(HashMap::new()),
            comp: signal(None),
            comp_gen: signal(0),
            bookmark_asked: signal(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cmds::in_order;

    #[test]
    fn matches_letters_in_order() {
        assert!(in_order("chk", "checkout"));
        assert!(!in_order("kc", "checkout"));
    }
}
