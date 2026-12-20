//! Shortcuts through the Command Palette, the `/` list, completion, submit.

use crate::commands::engine::not_on;
use crate::commands::model::TermCmd;
use log_core::device::Device;
use crate::terminal::shell as term_shell;
use crate::kit::*;
use nsh_base::theme;
use crate::palette::Command;
use crate::ws::Ws;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;
use std::time::Duration;
use super::{RELOAD, SLASH_LIST_BOTTOM, SLASH_LIST_MAX_H, SLASH_LIST_W, all, as_input, device_name, has_terminal, needs, offline, reload, run_line, run_pinned, selected_device, server};

// ----- shortcuts, through the Command Palette's registry -------------------------

pub(super) const PREFIX: &str = "terminal./";

/// Puts every Terminal Command into the palette's registry (with its shortcut),
/// and takes out those no longer in a file.
pub(super) fn register(w: Ws) {
    let cmds = all(w);
    let ids: Vec<String> = cmds.iter().map(|c| format!("{PREFIX}{}", c.name)).collect();
    w.palette.commands.update(|v| v.retain(|c| !c.id.starts_with(PREFIX) || ids.iter().any(|id| *id == *c.id)));
    for (c, id) in cmds.into_iter().zip(ids) {
        let name = c.name.clone();
        // The Terminal of the tab shown (over MCP: task 6.4).
        w.palette.add(Command { key: c.key.into(), log_only: true, ..Command::window(id, "Terminal", format!("/{}", c.name), move |w| run_bound(w, &name)) });
    }
}

/// A Terminal Command's shortcut (or its row in the palette): one without
/// args runs at once; one that takes args (needed or optional, as the
/// Commands tab asks them) opens the Terminal with its name typed, as a pin
/// does ([`run_pinned`]). Where no Terminal is, it runs in its Commands tab,
/// as a double click in the Commands dock does.
fn run_bound(w: Ws, name: &str) {
    let Some(c) = all(w).into_iter().find(|c| c.name == name) else { return };
    if !has_terminal(w) {
        return crate::commands::run_in_tab(w, &c);
    }
    show(w);
    run_pinned(w, &c);
}

/// Binds ⌃` and the commands' shortcuts, and reads the `commands.toml` files
/// now, whenever the shown space changes, and every few seconds.
pub fn install(w: Ws) {
    // ⌃` (terminal.toggle) is registered by `bottom::install`, which also hides it.
    reload(w);
    // Only when another space (or another first file) shows: a Live Log
    // Space's new build, every tick, is the same space, so its files are not
    // looked at again on the UI thread then.
    let shown = std::cell::RefCell::new(None::<Option<(u64, Option<PathBuf>)>>);
    effect(move || {
        let now = w.file.with(|f| f.as_ref().map(|f| (f.id, f.space.files.first().map(|x| x.path.clone()))));
        if shown.borrow().as_ref() == Some(&now) {
            return;
        }
        *shown.borrow_mut() = Some(now);
        untracked(|| reload(w));
    });
    fn tick(w: Ws) {
        set_timeout(RELOAD, move || {
            reload(w);
            tick(w);
        });
    }
    tick(w);
    // The Device chosen when the Terminal asked: kept for the Log Space it
    // was chosen in, until a row of another Device is selected.
    let was = std::cell::Cell::new(None::<u64>);
    effect(move || {
        let id = w.file.with(|f| f.as_ref().map(|f| f.id));
        let shell = w.term.shell.get();
        let selected = if shell.len() > 1 { selected_device(w) } else { None };
        untracked(|| {
            let t = w.term;
            if was.replace(id) != id || shell.len() < 2 {
                t.chosen.set(None);
                t.which.set(None);
                return;
            }
            let kept = t.chosen.get();
            let after = log_core::live::sources::remembered_after(&shell, selected.as_deref(), kept.as_deref());
            if after != kept {
                t.chosen.set(after);
            }
        });
    });
}

/// Shows the Terminal. No first line: the prompt says where `!` runs.
pub fn show(w: Ws) {
    w.term.open.set(true);
}

pub(crate) fn focus(w: Ws) {
    let f = w.term.field;
    set_timeout(Duration::from_millis(30), move || f.focus());
}

// ----- the / list ----------------------------------------------------------------

/// The commands the typed `/word` keeps: those it starts first, then those
/// with its letters in order; those that do not run on this Device last
/// (shown greyed, [`not_here`]). `None` while no `/` list shows.
pub fn listed(w: Ws) -> Option<Vec<TermCmd>> {
    let q = w.term.q.get();
    let word = q.strip_prefix('/')?;
    if word.contains(' ') {
        return None;
    }
    let word = word.to_lowercase();
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for c in all(w) {
        if c.name.starts_with(&word) {
            first.push(c);
        } else if in_order(&word, &c.name) {
            rest.push(c);
        }
    }
    first.extend(rest);
    let dev = device_name(w).and_then(|_| untracked(|| server(w)));
    first.sort_by_cached_key(|c| not_here(w, c, dev.as_ref()).is_some());
    Some(first)
}

/// Why `c` does not run on `dev`, this Terminal's Device: its Command Set
/// runs on other Devices, or it on other Connection Types. One rule for both
/// (`engine::not_on`, what running it says): the `/` list, the pins and
/// `/help` show such a command greyed with this reason, not hidden, so no
/// command goes missing without a word (commands-review 14).
pub(super) fn not_here(w: Ws, c: &TermCmd, dev: Option<&Device>) -> Option<String> {
    w.term.loaded.with_untracked(|l| not_on(l.set_of(&c.from), c, dev))
}

pub(super) fn in_order(word: &str, name: &str) -> bool {
    let mut it = name.chars();
    word.chars().all(|ch| it.any(|n| n == ch))
}

pub(super) fn arrow(w: Ws, down: bool) {
    let t = w.term;
    if let Some(v) = shell_listed(w).filter(|v| !v.is_empty()) {
        let s = t.sel.get();
        t.sel.set(if down { (s + 1).min(v.len() - 1) } else { s.saturating_sub(1) });
        return;
    }
    if let Some(v) = listed(w).filter(|v| !v.is_empty()) {
        let s = t.sel.get();
        t.sel.set(if down { (s + 1).min(v.len() - 1) } else { s.saturating_sub(1) });
        return;
    }
    // History: ↑ older, ↓ newer, past the newest an empty field.
    let h = t.history.get();
    if h.is_empty() {
        return;
    }
    let at = match (t.hist_at.get(), down) {
        (None, false) => Some(h.len() - 1),
        (None, true) => None,
        (Some(i), false) => Some(i.saturating_sub(1)),
        (Some(i), true) if i + 1 < h.len() => Some(i + 1),
        (Some(_), true) => None,
    };
    t.hist_at.set(at);
    t.q.set(at.map(|i| h[i].clone()).unwrap_or_default());
}

/// Tab: on a `!` line the Device completes its last word
/// ([`shell_complete`]); on a `/` line the picked command's name, then a
/// space for its args.
pub(super) fn complete(w: Ws) {
    if w.term.q.with_untracked(|q| q.starts_with('!')) {
        return shell_complete(w);
    }
    if let Some(c) = listed(w).and_then(|v| v.get(w.term.sel.get()).cloned()) {
        w.term.q.set(format!("/{} ", c.name));
        w.term.sel.set(0);
    }
}

/// The names a Tab offered that the last word of the line, as typed now,
/// still starts; `None` when the list is closed or that word is another.
pub(super) fn shell_listed(w: Ws) -> Option<Vec<String>> {
    let (at, names) = w.term.comp.get()?;
    let q = w.term.q.get();
    let (now, word, _) = term_shell::last_word(&q)?;
    if now != at {
        return None;
    }
    Some(names.into_iter().filter(|n| n.starts_with(&word)).collect())
}

/// Puts `name` as the last word of the line, the list closed.
fn take_name(w: Ws, name: &str) {
    let t = w.term;
    let q = t.q.get_untracked();
    if let Some((at, _, _)) = term_shell::last_word(&q) {
        t.q.set(term_shell::put_word(&q, at, name, true));
    }
    t.comp.set(None);
    t.sel.set(0);
}

/// Tab on a `!` line: the Device the line runs on says what its last word
/// completes to (a command's name where one goes, else a file's), in the
/// Terminal's own shell when it is free (`term_shell::complete`). One name
/// is put in the line; several put what they share and open a list. An
/// answer that comes late (after another Tab, a change of the line, or
/// [`term_shell::COMPLETE_WAIT`]) is dropped; offline, nothing is asked.
fn shell_complete(w: Ws) {
    let t = w.term;
    if let Some(v) = untracked(|| shell_listed(w)).filter(|v| !v.is_empty()) {
        return take_name(w, &v[t.sel.get_untracked().min(v.len() - 1)]);
    }
    let q = t.q.get_untracked();
    let Some((at, word, command)) = term_shell::last_word(&q) else { return };
    let Some(name) = untracked(|| device_name(w)) else { return };
    if untracked(|| offline(w, &name)) {
        return;
    }
    let Some(d) = untracked(|| server(w)) else { return };
    let Some(space) = w.file.with_untracked(|f| f.as_ref().map(|f| f.id)) else { return };
    t.comp_gen.update(|g| *g += 1);
    let asked_gen = t.comp_gen.get_untracked();
    w.root.run(|| {
        spawn(async move {
            let asked = std::time::Instant::now();
            let got = term_shell::complete(space, d, command, word.clone()).await;
            if t.comp_gen.get_untracked() != asked_gen || t.q.get_untracked() != q || asked.elapsed() > term_shell::COMPLETE_WAIT {
                return;
            }
            let Some((names, home)) = got else { return };
            let names: Vec<String> = names.iter().map(|n| term_shell::tilde(n, &word, home.as_deref())).collect();
            match names.as_slice() {
                [] => {}
                [one] => t.q.set(term_shell::put_word(&q, at, one, true)),
                _ => {
                    let shared = term_shell::common(&names);
                    if shared.chars().count() > word.chars().count() {
                        t.q.set(term_shell::put_word(&q, at, &shared, false));
                    }
                    t.sel.set(0);
                    t.comp.set(Some((at, names)));
                }
            }
        })
    });
}

/// A Tab's list of names, over the console from just above the field: a
/// press takes one.
pub(super) fn comp_list(w: Ws, v: Vec<String>) -> View {
    let sel = w.term.sel.get().min(v.len().saturating_sub(1));
    let mut list = view().p_1();
    for (i, n) in v.iter().enumerate() {
        let name = n.clone();
        list = list.child(
            row_btn()
                .px_2()
                .py_1()
                .rounded_md()
                .bg(if i == sel { theme().primary_row() } else { theme().background })
                .hover_row(i == sel, theme().primary_row())
                .test_id(&format!("term-comp-{i}"))
                .on_press(move || {
                    take_name(w, &name);
                    focus(w);
                })
                .child(mono(n.clone()).text_color(if n.ends_with('/') { theme().primary_text() } else { theme().foreground })),
        );
    }
    let hint = |s: &'static str| ui(s).text_xs().text_color(theme().faint());
    view()
        .absolute()
        .left_2()
        .bottom(px(SLASH_LIST_BOTTOM))
        .w(px(SLASH_LIST_W))
        .rounded_lg()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .test_id("term-comp")
        .child(scroll().max_h(px(SLASH_LIST_MAX_H)).child(list))
        .child(
            view()
                .flex_row()
                .gap_3()
                .px_2()
                .pt_1p5()
                .pb_1()
                .mt_1()
                .border_t(px(1.0))
                .border_color(theme().line_soft())
                .child(hint("↑↓ choose"))
                .child(hint("Tab or Enter take"))
                .child(hint("Esc close")),
        )
}

/// Enter: the picked command of the list (completed when it needs a value:
/// one with only optional values, typed whole, runs), else the line typed.
pub(super) fn submit(w: Ws) {
    let t = w.term;
    // Enter takes the name picked in a Tab's list: nothing runs yet.
    if let Some(v) = untracked(|| shell_listed(w)).filter(|v| !v.is_empty()) {
        return take_name(w, &v[t.sel.get_untracked().min(v.len() - 1)]);
    }
    if let Some(c) = listed(w).and_then(|v| v.get(t.sel.get()).cloned()) {
        if needs(w, &c) {
            complete(w);
            return;
        }
        t.q.set(format!("/{}", c.name));
    }
    // A `!` line runs in the shell: what is typed is its input (not
    // trimmed; an empty line too), never kept in ↑↓ nor said here: the
    // Device's terminal echoes it, unless it is a password.
    if t.busy.get() {
        if t.feeding.with(Option::is_some) {
            let space = w.file.get_untracked().map(|f| f.id);
            if space.is_some_and(|sp| term_shell::input(sp, &as_input(&t.q.get_untracked()))) {
                t.q.set(String::new());
            }
        }
        return;
    }
    let line = t.q.get().trim().to_string();
    if line.is_empty() {
        return;
    }
    t.q.set(String::new());
    t.sel.set(0);
    t.hist_at.set(None);
    t.history.update(|h| {
        h.retain(|x| x != &line);
        h.push(line.clone());
    });
    run_line(w, line);
}
