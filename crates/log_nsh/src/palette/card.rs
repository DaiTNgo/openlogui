//! The ⌘K card: the field, the list of rows (commands and settings), the foot.

use crate::kit::DIALOG_MAX_H;
use crate::kit::FIELD_BAR_H;
use crate::kit::LIST_H;
use crate::kit::OVERLAY_TOP;
use crate::ws::SettingsJump;
use crate::kit::tokens::AppTheme;
use crate::command::Command;
use crate::command::Here;
use crate::kit::key_label;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::keymap::When;
use nsh_icon_lucide::Lucide;
use super::actions::close;
use super::actions::run;
use super::actions::run_selected;
use super::actions::to_settings;
use super::rank::hits;
use super::rank::words_of;
use super::state::SETTINGS;
use super::state::Setting;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

/// A row of the list: a heading, a command, or a setting.
#[derive(Clone)]
pub(super) enum Row {
    Head(&'static str),
    Cmd(Command, Vec<bool>),
    Set(Setting, Vec<bool>),
}


/// What the list shows for what is typed, in the tab shown; and how many commands.
pub(super) fn rows(w: Ws) -> (Vec<Row>, usize, usize) {
    rows_in(w, super::here::here(w, w.shown.get()))
}

/// [`rows`] for the tab `here` says. The list and the count read `here` from
/// a memo: `Here::of` reads the shown file and the Live info, which every Live
/// batch writes, while `Here` itself changes only with the tab.
pub(super) fn rows_in(w: Ws, here: Here) -> (Vec<Row>, usize, usize) {
    let p = w.palette;
    let in_log = here.in_log;
    let avail: Vec<Command> = p.commands.with(|v| v.iter().filter(|c| c.palette && here.allows(c).is_ok()).cloned().collect());
    let words = words_of(&p.q.get());
    if words.is_empty() {
        let recent: Vec<Command> = p.recent.with(|r| r.iter().filter_map(|id| avail.iter().find(|c| *c.id == **id).cloned()).collect());
        let mut out = Vec::new();
        if !recent.is_empty() {
            out.push(Row::Head("Recently used"));
            out.extend(recent.iter().map(|c| Row::Cmd(c.clone(), Vec::new())));
        }
        out.push(Row::Head("All commands"));
        out.extend(avail.iter().filter(|c| !recent.iter().any(|r| r.id == c.id)).map(|c| Row::Cmd(c.clone(), Vec::new())));
        return (out, avail.len(), 0);
    }
    let mut cmds: Vec<(Command, Vec<bool>, usize)> = avail.iter().filter_map(|c| hits(&c.name(), &words).map(|(m, f)| (c.clone(), m, f))).collect();
    cmds.sort_by_key(|x| x.2);
    let mut sets: Vec<(Setting, Vec<bool>, usize)> = SETTINGS.iter().filter_map(|s| hits(s.label, &words).map(|(m, f)| (*s, m, f))).collect();
    sets.sort_by_key(|x| x.2);
    let (nc, ns) = (cmds.len(), sets.len());
    let cmd_rows: Vec<Row> = cmds.into_iter().map(|(c, m, _)| Row::Cmd(c, m)).collect();
    let mut set_rows: Vec<Row> = Vec::new();
    if ns > 0 {
        set_rows.push(Row::Head("Settings"));
        set_rows.extend(sets.into_iter().map(|(s, m, _)| Row::Set(s, m)));
    }
    // In Settings, the settings come first.
    let out = if in_log { [cmd_rows, set_rows].concat() } else { [set_rows, cmd_rows].concat() };
    (out, nc, ns)
}

/// The rows that can be picked (no headings).
pub(super) fn pickable(rows: &[Row]) -> Vec<Row> {
    rows.iter().filter(|r| !matches!(r, Row::Head(_))).cloned().collect()
}


/// The Command Palette's width.
const PALETTE_W: f32 = 600.0; // token-ok: the palette's own width

/// A name with the typed words in accent, the group part fainter. One
/// weight throughout: the rest of the name keeps its place as words are
/// typed (ticket 25).
fn name_text(name: &str, cut: usize, mask: &[bool]) -> Text {
    let mut out = ui("").text_sm();
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let hit = mask.get(i).copied().unwrap_or(false);
        let head = i < cut;
        let mut j = i;
        while j < chars.len() && mask.get(j).copied().unwrap_or(false) == hit && (j < cut) == head {
            j += 1;
        }
        let seg: String = chars[i..j].iter().collect();
        let color = if hit { theme().primary_text() } else if head { theme().hint() } else { theme().foreground };
        out = out.child(text(SharedString::from(seg)).text_color(color));
        i = j;
    }
    out
}

fn tag(label: &str, fg: AdaptiveColor, bg: AdaptiveColor) -> View {
    view().px_1p5().py(px(1.0)).rounded_md().bg(bg).child(ui(label.to_string()).text_xs().text_color(fg))
}


pub fn palette_overlay(w: Ws) -> impl IntoElement {
    let p = w.palette;
    when(move || p.open.get(), move || {
        // Its keys, only while it shows: they work in the field too.
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("down", always, move |_| {
            let n = pickable(&rows(w).0).len();
            if n > 0 {
                p.sel.set((p.sel.get() + 1).min(n - 1));
            }
        });
        on_key_with("up", always, move |_| p.sel.set(p.sel.get().saturating_sub(1)));
        dialog(OVERLAY_TOP, Scrim::new().overlay_id("palette-overlay").backdrop_id("palette-backdrop"), move || close(w), card(w))
    })
}

/// The palette's box: the field, the list, the hints.
fn card(w: Ws) -> View {
    dialog_surface(PALETTE_W)
        .max_h(px(DIALOG_MAX_H))
        .overflow_hidden()
        .label("Command Palette")
        .test_id("palette")
        .on_press(|| {})
        .child(field_bar(w))
        // No flex_1: the box has a max height, not a height, so a basis of 0 would collapse the list.
        .child(scroll().min_h(px(0.0)).max_h(px(LIST_H)).child(list(w)))
        .child(foot(w))
}

/// The field to type in, and where the commands come from.
fn field_bar(w: Ws) -> View {
    let p = w.palette;
    let scope = move || {
        SharedString::from(match w.page.get() {
            Some(pg) => format!("in {}", pg.label()),
            None => format!("in {}", crate::spaces::show::space_name(w)),
        })
    };
    view()
        .h(px(FIELD_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3p5()
        .pr_3()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .child(icon(Lucide::TextSearch, size::ICON).text_color(theme().faint()))
        .child(
            input()
                .flex_1()
                .font_family(sans())
                .text_sm()
                .placeholder("Run a command…")
                .label("Run a command")
                .value(p.q)
                .on_change(move |s: &str| {
                    p.q.set(s.to_string());
                    p.sel.set(0);
                })
                .on_submit(move |_: &str| run_selected(w))
                .auto_focus(true)
                .element_ref(&p.field)
                .test_id("pal-input"),
        )
        .child(ui(scope).text_xs().text_color(theme().faint()).test_id("pal-scope"))
}

/// The keys to use, and how many commands and settings are listed.
fn foot(w: Ws) -> View {
    let here = computed(move || super::here::here(w, w.shown.get()));
    let count = move || {
        let (_, nc, ns) = rows_in(w, here.get());
        let mut t = format!("{}", plural(nc, "command"));
        if ns > 0 {
            t.push_str(&format!(" · {}", plural(ns, "setting")));
        }
        if w.page.with(|p| p.is_some()) {
            t.push_str(" · log commands hidden here");
        }
        SharedString::from(t)
    };
    let hint = |k: &'static str, t: &'static str| view().flex_row().gap_1().child(mono(k).text_xs().text_color(theme().faint())).child(ui(t).text_xs().text_color(theme().faint()));
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_3p5()
        .px_3()
        .py_1p5()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .child(hint("↑↓", "choose"))
        .child(hint("↵", "run"))
        .child(hint("Esc", "close"))
        .child(spacer())
        .child(ui(count).text_xs().text_color(theme().faint()).test_id("pal-count"))
}

/// The list: headings, commands and settings for what is typed.
fn list(w: Ws) -> impl IntoElement {
    let p = w.palette;
    let here = computed(move || super::here::here(w, w.shown.get()));
    dynamic(move || {
        let (rows, nc, _) = rows_in(w, here.get());
        let sel = p.sel.get();
        let q = p.q.get();
        let mut v = view().p_1();
        let mut k = 0usize;
        for r in rows {
            match r {
                Row::Head(h) => {
                    v = v.child(view().pt_2().pb_1().px_2p5().child(ui(h.to_uppercase()).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().faint())));
                }
                Row::Cmd(c, mask) => {
                    v = v.child(cmd_row(w, c, &mask, k == sel));
                    k += 1;
                }
                Row::Set(s, mask) => {
                    v = v.child(set_row(w, s, mask, k == sel));
                    k += 1;
                }
            }
        }
        if nc == 0 && !q.trim().is_empty() {
            v = v.child(no_match(w, q.trim().to_string()));
        }
        v
    })
}

/// A command: its name, On/Off, Changed, its shortcut and the keyboard button.
fn cmd_row(w: Ws, c: Command, mask: &[bool], on_row: bool) -> View {
    let (stroke, changed) = w.palette.key_of(&c);
    let name = c.name();
    let cut = c.group.chars().count() + 2;
    let mut row = view()
        .h(px(size::FIELD_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_2p5()
        .pr_1p5()
        .rounded_md()
        .cursor_pointer()
        .bg(if on_row { theme().primary_row() } else { theme().background })
        .hover(|s| s.bg(if on_row { theme().primary_row() } else { theme().accent }))
        .label(name.clone())
        .test_id(&format!("pal-{}", c.id.replace('.', "-")))
        .on_press({
            let c = c.clone();
            move || run(w, &c)
        })
        .child(name_text(&name, cut, mask).flex_1().min_w(px(0.0)).truncate());
    if let Some(on) = c.on {
        row = row.child(if on(w) { tag("On", theme().ok_text(), theme().ok_soft()) } else { tag("Off", theme().hint(), theme().muted) });
    }
    if changed {
        row = row.child(tag("Changed", theme().hint(), theme().muted));
    }
    if !stroke.is_empty() {
        row = row.child(
            view().px_1p5().py(px(1.0)).rounded_md().border_1().border_color(theme().border).bg(theme().ruler()).child(mono(key_label(&stroke)).text_xs().text_color(theme().muted_foreground)),
        );
    }
    // The keyboard button: change the shortcut on Settings' Keymap page, without running the command.
    row.child(
        view()
            .w(px(size::BTN_SM))
            .h(px(size::BTN_SM))
            .rounded_md()
            .items_center()
            .justify_center()
            .opacity(if on_row { 1.0 } else { 0.35 })
            .hover(|s| s.bg(theme().accent).opacity(1.0))
            .label("Change shortcut")
            .test_id(&format!("pal-rebind-{}", c.id.replace('.', "-")))
            .on_press(move || to_settings(w, SettingsJump::Rebind(c.id.clone())))
            .child(icon(Lucide::Keyboard, size::ICON).text_color(theme().hint())),
    )
}

/// A setting: "Settings: <name>" and its page; a press shows it in Settings.
fn set_row(w: Ws, s: Setting, mask: Vec<bool>, on_row: bool) -> View {
    let name = format!("Settings: {}", s.label);
    let mut m = vec![false; "Settings: ".len()];
    m.extend(mask);
    view()
        .h(px(size::FIELD_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_2p5()
        .pr_2p5()
        .rounded_md()
        .cursor_pointer()
        .bg(if on_row { theme().primary_row() } else { theme().background })
        .hover(|st| st.bg(if on_row { theme().primary_row() } else { theme().accent }))
        .label(name.clone())
        .test_id(&format!("pal-setting-{}", s.key))
        .on_press(move || to_settings(w, SettingsJump::Setting(s.key)))
        .child(name_text(&name, "Settings: ".len(), &m).flex_1().min_w(px(0.0)).truncate())
        .child(ui(s.page).text_xs().text_color(theme().faint()))
}

/// No command has what is typed: offer to search the settings for it.
fn no_match(w: Ws, typed: String) -> View {
    let search = typed.clone();
    view()
        .pt_3p5()
        .pb_3()
        .px_2p5()
        .gap_2()
        .child(ui(format!("No command matches “{typed}”.")).text_sm().text_color(theme().fg_2()))
        .child(
            view()
                .cursor_pointer()
                .test_id("pal-search-settings")
                .on_press(move || to_settings(w, SettingsJump::Search(search.clone())))
                .child(ui(format!("Search settings for “{typed}” →")).text_sm().text_color(theme().primary)),
        )
}
