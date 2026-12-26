//! Toast: the short note in the status bar (one with at most one button), and what says it.

use crate::ws::*;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// A short note in the status bar, with at most one button. `seq` tells one
/// note from the next (each said note gets a new one).
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub text: String,
    pub button: Option<ToastButton>,
    pub seq: u64,
    /// It is about work that can be lost ([`Ws::say_until`]): no timeout, and it comes back after another note.
    pub stays: bool,
}

/// The toast's button: Undo (⌘Z), or another action.
#[derive(Clone, PartialEq, Debug)]
pub enum ToastButton {
    Undo,
    Act(ToastAction),
    /// Undo and another action, side by side.
    UndoAnd(ToastAction),
}

/// What holds the note on screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ToastHold {
    /// The pointer is over it.
    Pointer,
    /// The keyboard focus is on one of its buttons.
    Focus,
}

/// What the toast's button does when it is not Undo.
#[derive(Clone, PartialEq, Debug)]
#[allow(unpredictable_function_pointer_comparisons)]
pub enum ToastAction {
    /// "Show in Finder" (Explorer, Folder) after "Unpacked to …": shows the
    /// folder an Archive was unpacked into.
    Reveal { folder: PathBuf },
    /// An action of the feature that says the note: `label` on the button,
    /// `run` (with `arg`) when it is pressed. "Choose a Reader Plugin…" after
    /// no telemetry was found, "Save as Saved Scope…" after View Settings with a
    /// Scope were pasted, "Make a new one" after a file was opened into the Log Space that had it: the owner passes its own function, the toast names no feature.
    Call { label: &'static str, arg: String, run: fn(Ws, &str) },
}

impl ToastAction {
    /// For a note that names the setting `key` (`log_core::prefs::def_of`): shows it in Settings.
    pub(crate) fn setting(label: &'static str, key: &'static str) -> Self {
        ToastAction::Call {
            label,
            arg: key.to_string(),
            run: |w, key| {
                if let Some(d) = log_core::prefs::def_of(key) {
                    w.palette.jump_to(SettingsJump::Setting(d.key));
                    show_page(w, Page::Settings);
                }
            },
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ToastAction::Reveal { .. } => crate::kit::os_words::show_in_label_here(),
            ToastAction::Call { label, .. } => label,
        }
    }
}

impl Ws {
    pub fn say(self, text: String) {
        self.toast_for(text, None);
    }

    /// Says `text` with a button that does `action`.
    pub fn say_with(self, text: String, action: ToastAction) {
        self.toast_for(text, Some(ToastButton::Act(action)));
    }

    /// Says `text` with a button that does `action`, until that or × is pressed: it is about work that can be
    /// lost. A note said after it shows for its six seconds, then this one is back.
    pub fn say_until(self, text: String, action: ToastAction) {
        self.toast_for(text, Some(ToastButton::Act(action)));
        self.toast.update(|t| if let Some(t) = t { t.stays = true });
        // Cancels the timer `toast_for` armed.
        TOAST_ARMED.with(|a| a.set(a.get() + 1));
        TOAST_STAYS.with(|s| *s.borrow_mut() = self.toast.get_untracked());
    }

    /// The note goes: the one that stays, if it was over it, is back.
    pub(crate) fn toast_gone(self) {
        self.toast.set(TOAST_STAYS.with(|s| s.borrow().clone()));
    }

    /// × of a note that stays.
    pub fn toast_close(self) {
        TOAST_STAYS.with(|s| s.borrow_mut().take());
        self.toast.set(None);
    }

    /// The toast's button (not Undo): does what it says, and the toast goes.
    pub fn toast_act(self) {
        let Some(action) = self.toast.with_untracked(|t| match t.as_ref().and_then(|t| t.button.as_ref()) {
            Some(ToastButton::Act(a) | ToastButton::UndoAnd(a)) => Some(a.clone()),
            _ => None,
        }) else {
            return;
        };
        if self.toast.with_untracked(|t| t.as_ref().is_some_and(|t| t.stays)) { self.toast_close() } else { self.toast_gone() }
        match action {
            ToastAction::Reveal { folder } => {
                let shown = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| folder.display().to_string());
                self.root.run(|| spawn(async move {
                    match nsh_core::element::reveal_path(folder).await {
                        Ok(()) => self.say(crate::kit::os_words::revealed_here(&shown)),
                        Err(e) => self.say(format!("Could not show {shown}: {e}")),
                    }
                }));
            }
            ToastAction::Call { arg, run, .. } => run(self, &arg),
        }
    }

    /// A change that ⌘Z takes back: says `text` with Undo.
    pub fn did(self, text: String, undo: impl Into<Undo>) {
        let mut v = self.undo_stack.get();
        v.push(undo.into());
        self.undo_stack.set(v);
        self.toast_for(text, Some(ToastButton::Undo));
    }

    /// A change that ⌘Z takes back and that is said where it was made, not in a note. A note's Undo
    /// takes back the newest change, which is now this one: such a note goes.
    pub fn did_in_place(self, undo: impl Into<Undo>) {
        self.undo_stack.update(|v| v.push(undo.into()));
        if self.toast.with_untracked(|t| t.as_ref().is_some_and(|t| matches!(t.button, Some(ToastButton::Undo | ToastButton::UndoAnd(_))))) {
            self.toast_gone();
        }
    }

    /// [`Ws::did`] with a second button, `action`, next to Undo.
    pub fn did_and(self, text: String, undo: impl Into<Undo>, action: ToastAction) {
        let mut v = self.undo_stack.get();
        v.push(undo.into());
        self.undo_stack.set(v);
        self.toast_for(text, Some(ToastButton::UndoAnd(action)));
    }

    /// [`Ws::did`] for a change that follows another of the same kind (the
    /// press of a − or + after one before it): when the newest step is one
    /// `same` accepts, the change joins it (⌘Z takes back all of them at
    /// once) and only the note is said again; else it is a step of its own.
    pub fn did_joined(self, text: String, undo: impl Into<Undo>, same: impl Fn(&Undo) -> bool) {
        if self.undo_stack.with_untracked(|v| v.last().is_some_and(|u| same(u))) {
            self.toast_for(text, Some(ToastButton::Undo));
        } else {
            self.did(text, undo);
        }
    }

    /// Whether a note with a button (Undo, an action) is up in the window `here` (None: the main one): its status
    /// bar makes room for it (ADR-0050).
    pub fn toast_has_button(self, here: Option<u32>) -> Memo<bool> {
        let Ws { toast, windows, .. } = self;
        computed(move || windows.front() == here && toast.with(|t| t.as_ref().is_some_and(|t| t.button.is_some())))
    }

    /// Shows `text` (with `button`) for six seconds, unless another note comes first.
    fn toast_for(self, text: String, button: Option<ToastButton>) {
        // An agent's call: its name first (`acting`).
        let text = by_agent(text);
        let toast = self.toast;
        let seq = TOAST_SEQ.with(|s| {
            s.set(s.get() + 1);
            s.get()
        });
        toast.set(Some(Toast { text, button, seq, stays: false }));
        // Held (hovered or focused) as it comes: it waits until it is let go.
        TOAST_ARMED.with(|a| a.set(a.get() + 1));
        if !TOAST_HELD.with(|h| h.get() == (false, false)) {
            return;
        }
        self.toast_arm(seq);
    }

    /// Hides the note `seq` after six seconds, unless it is held or another timer is armed first.
    fn toast_arm(self, seq: u64) {
        let toast = self.toast;
        let armed = TOAST_ARMED.with(|a| {
            a.set(a.get() + 1);
            a.get()
        });
        // Under the window's owner: a note said from a menu item outlives the menu.
        self.root.run(|| {
            set_timeout(std::time::Duration::from_secs(6), move || {
                if TOAST_ARMED.with(|a| a.get()) == armed && toast.with(|t| t.as_ref().map(|t| t.seq)) == Some(seq) {
                    self.toast_gone();
                }
            })
        });
    }

    /// The pointer or the keyboard focus came to the note (`on`) or left it. While either is on it, the
    /// timeout stands still; once both have left, the note stays six more seconds.
    pub fn toast_hold(self, by: ToastHold, on: bool) {
        TOAST_HELD.with(|h| {
            let (p, f) = h.get();
            h.set(if by == ToastHold::Pointer { (on, f) } else { (p, on) });
        });
        if TOAST_HELD.with(|h| h.get() != (false, false)) {
            // Cancels the armed timer.
            TOAST_ARMED.with(|a| a.set(a.get() + 1));
        } else if let Some(seq) = self.toast.with_untracked(|t| t.as_ref().filter(|t| !t.stays).map(|t| t.seq)) {
            self.toast_arm(seq);
        }
    }

    /// The note's view went away: nothing holds a note that is not there.
    pub fn toast_unheld(self) {
        TOAST_HELD.with(|h| h.set((false, false)));
    }
}

thread_local! {
    /// The note that stays ([`Ws::say_until`]), also while another shows over it.
    static TOAST_STAYS: std::cell::RefCell<Option<Toast>> = const { std::cell::RefCell::new(None) };
    /// The `seq` of the newest toast said.
    static TOAST_SEQ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Whether the pointer is over the note, and whether the keyboard focus is in it: while either
    /// holds, the note stays (WCAG 2.2.1 / 2.2.2).
    static TOAST_HELD: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
    /// Counts the timers armed: a timer only hides the note if it is still the newest one armed, so
    /// holding the note (or saying another) cancels the timer by arming none or a later one.
    static TOAST_ARMED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// The agent whose MCP call runs now on the UI thread (None: the user).
    static ACTOR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` as agent `actor` did it (None: as the user): what it says on the
/// status bar (`Ws::say`, `Ws::did`) starts with the agent's name
/// ([`by_agent`]), so the user knows who changed their tab or a shared
/// thing (design decision 9, task 8.1). Work `f` leaves to run later (a
/// task) says it as the user unless it goes through its `Ctx`.
pub fn acting<R>(actor: Option<&str>, f: impl FnOnce() -> R) -> R {
    /// Puts the actor before back, also when `f` panics (the bridge goes on).
    struct Back(Option<String>);
    impl Drop for Back {
        fn drop(&mut self) {
            let before = self.0.take();
            ACTOR.with(|a| *a.borrow_mut() = before);
        }
    }
    let _back = Back(ACTOR.with(|a| a.replace(actor.map(str::to_string))));
    f()
}

/// Whether an agent's call runs now ([`acting`]): nobody looks at a control then.
pub fn agent_acts() -> bool {
    ACTOR.with(|a| a.borrow().is_some())
}

/// `text` as the status bar says it: "Claude Code: Cleared gw-01" while an
/// agent's call runs ([`acting`]), else `text`.
pub fn by_agent(text: String) -> String {
    ACTOR.with(|a| match a.borrow().as_deref() {
        Some(name) if !text.starts_with(&format!("{name}: ")) => format!("{name}: {text}"),
        _ => text,
    })
}
