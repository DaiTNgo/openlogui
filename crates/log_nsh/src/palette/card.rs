//! The ⌘K card: the field, the list of rows (commands and settings), the foot.

use crate::kit::LIST_H;
use crate::kit::OVERLAY_TOP;
use crate::ws::SettingsJump;
use crate::kit::tokens::AppTheme;
use crate::command::Command;
use crate::command::Here;
use crate::kit::key_label;
use nsh_base::theme;
use nsh_core::keymap::When;
use nsh_icon_lucide::Lucide;
use super::actions::close;
use super::actions::run;
use super::actions::run_place;
use super::actions::run_selected;
use super::actions::to_settings;
use super::places::Found;
use super::places::Place;
use super::places::Places;
use super::rank::hits;
use super::rank::words_of;
use super::state::MAX_PLACES;
use super::state::SETTINGS;
use super::state::Setting;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

/// A row of the list: a heading, a command, a setting, or a place.
#[derive(Clone)]
pub(super) enum Row {
    Head(&'static str),
    Cmd(Command, Vec<bool>),
    Set(Setting, Vec<bool>),
    Place(Found, Vec<bool>),
}


/// What the list shows for what is typed, in the tab shown; and how many commands.
pub(super) fn rows(w: Ws) -> (Vec<Row>, usize, usize) {
    rows_in(w, super::here::here(w, w.shown.get()), super::places::now(w))
}

/// [`rows`] for the tab `here` says. The list and the count read `here` from
/// a memo: `Here::of` reads the shown file and the Live info, which every Live
/// batch writes, while `Here` itself changes only with the tab. `places` comes
/// from a memo for the same reason: a Live batch changes the Log Spaces list.
/// The two counts are of commands and settings, not of places.
pub(super) fn rows_in(w: Ws, here: Here, places: Places) -> (Vec<Row>, usize, usize) {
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
    let spaces = matching(places.spaces, &words);
    let listed = |id: &u64| spaces.iter().any(|(f, _)| f.place == Place::Space(*id));
    let recent = matching(places.recent.into_iter().filter(|f| !f.went_into.iter().any(listed)).collect(), &words);
    let mut cmd_rows: Vec<Row> = cmds.into_iter().map(|(c, m, _)| Row::Cmd(c, m)).collect();
    // Under the Log Spaces the commands need a heading of their own.
    if !spaces.is_empty() && !cmd_rows.is_empty() {
        cmd_rows.insert(0, Row::Head("Commands"));
    }
    let mut set_rows: Vec<Row> = Vec::new();
    if ns > 0 {
        set_rows.push(Row::Head("Settings"));
        set_rows.extend(sets.into_iter().map(|(s, m, _)| Row::Set(s, m)));
    }
    // In Settings, the settings come first.
    let middle = if in_log { [cmd_rows, set_rows].concat() } else { [set_rows, cmd_rows].concat() };
    let out = [group("Log Spaces", spaces), middle, group("Recent", recent)].concat();
    (out, nc, ns)
}

/// The [`MAX_PLACES`] places whose name has every word, ranked as commands are.
fn matching(places: Vec<Found>, words: &[String]) -> Vec<(Found, Vec<bool>)> {
    let mut found: Vec<(Found, Vec<bool>, usize)> = places.into_iter().filter_map(|p| hits(&p.name, words).map(|(m, f)| (p, m, f))).collect();
    found.sort_by_key(|x| x.2);
    found.into_iter().take(MAX_PLACES).map(|(p, m, _)| (p, m)).collect()
}

/// `places` under the heading `head`; nothing when there are none.
fn group(head: &'static str, places: Vec<(Found, Vec<bool>)>) -> Vec<Row> {
    if places.is_empty() {
        return Vec::new();
    }
    std::iter::once(Row::Head(head)).chain(places.into_iter().map(|(p, m)| Row::Place(p, m))).collect()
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


pub fn palette_overlay(w: Ws) -> impl IntoElement {
    let p = w.palette;
    when(move || p.open.get(), move || {
        // Its keys, only while it shows: they work in the field too.
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("down", always, move |_| {
            let n = pickable(&rows(w).0).len();
            if n > 0 {
                p.refused.set(None);
                p.sel.set((p.sel.get() + 1).min(n - 1));
            }
        });
        // With the focus on a refusal's button, the app's own Esc (`lib.rs`) would hear the key.
        on_key_with("escape", always, move |_| close(w));
        on_key_with("up", always, move |_| {
            p.refused.set(None);
            p.sel.set(p.sel.get().saturating_sub(1));
        });
        dialog(OVERLAY_TOP, Scrim::new().overlay_id("palette-overlay").backdrop_id("palette-backdrop"), move || close(w), card(w))
    })
}

/// The palette's box: the field, the list, the hints.
fn card(w: Ws) -> View {
    overlay_card(PALETTE_W)
        .label("Command Palette")
        .test_id("palette")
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
    let field = bare_field()
        .placeholder("Run a command…")
        .label("Run a command")
        .value(p.q)
        .on_change(move |s: &str| {
            p.q.set(s.to_string());
            p.sel.set(0);
            p.refused.set(None);
        })
        .on_submit(move |_: &str| run_selected(w))
        // The focus stays, for a command that has nothing to do.
        .submit_behavior(nsh_core::SubmitBehavior::Submit)
        .auto_focus(true)
        .element_ref(&p.field)
        .test_id("pal-input");
    overlay_field(Some(Lucide::TextSearch), field, Some(ui(scope).test_id("pal-scope")))
}

/// The keys to use, and how many commands and settings are listed.
fn foot(w: Ws) -> View {
    let here = computed(move || super::here::here(w, w.shown.get()));
    let count = move || {
        // Places are not counted: the foot needs none.
        let (_, nc, ns) = rows_in(w, here.get(), Places::default());
        let mut t = format!("{}", plural(nc, "command"));
        if ns > 0 {
            t.push_str(&format!(" · {}", plural(ns, "setting")));
        }
        if w.page.with(|p| p.is_some()) {
            t.push_str(" · log commands hidden here");
        }
        SharedString::from(t)
    };
    overlay_foot(&[("↑↓", "choose"), ("↵", "run"), ("Esc", "close")], Some(ui(count).test_id("pal-count")))
}

/// The list: headings, commands and settings for what is typed.
fn list(w: Ws) -> impl IntoElement {
    let p = w.palette;
    let here = computed(move || super::here::here(w, w.shown.get()));
    let places = computed(move || super::places::now(w));
    dynamic(move || {
        let (rows, nc, _) = rows_in(w, here.get(), places.get());
        let sel = p.sel.get();
        let q = p.q.get();
        let refused = p.refused.get();
        let mut v = view().p_1();
        let mut k = 0usize;
        for r in rows {
            match r {
                Row::Head(h) => {
                    v = v.child(overlay_head(h.to_uppercase()));
                }
                Row::Cmd(c, mask) => {
                    let refusal = c.refuses.filter(|_| refused.as_ref() == Some(&c)).and_then(|f| untracked(|| f(w)));
                    v = v.child(cmd_row(w, c, &mask, k == sel)).children(refusal.map(|r| refusal_bar(w, r)));
                    k += 1;
                }
                Row::Set(s, mask) => {
                    v = v.child(set_row(w, s, mask, k == sel));
                    k += 1;
                }
                Row::Place(pl, mask) => {
                    v = v.child(place_row(w, pl, &mask, k == sel));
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

/// Under the row chosen: why the command has nothing to do now, and its next step.
fn refusal_bar(w: Ws, r: crate::command::Refusal) -> View {
    let next = r.next.map(|(label, go)| {
        btn(label, "pal-refused-next").on_press(move || {
            close(w);
            go(w)
        })
    });
    view().px_2().py_1().accessibility_live_region(|| nsh_core::LiveRegion::Polite).child(message_bar(MessageIntent::Info, r.why, "pal-refused", next.into_iter().collect()))
}

/// A command: its name, On/Off, Changed, its shortcut and the keyboard button.
fn cmd_row(w: Ws, c: Command, mask: &[bool], on_row: bool) -> View {
    let (stroke, changed) = w.palette.key_of(&c);
    let name = c.name();
    let cut = c.group.chars().count() + 2;
    let press = {
        let c = c.clone();
        move || run(w, &c)
    };
    let mut row = overlay_row(format!("pal-{}", c.id.replace('.', "-")), name_text(&name, cut, mask), RowLead::Nothing, move || on_row, press).label(name.clone());
    if let Some(on) = c.on {
        row = row.child(if on(w) { chip("On", theme().ok_text(), theme().ok_soft()) } else { chip("Off", theme().hint(), theme().muted) });
    }
    if changed {
        row = row.child(chip("Changed", theme().hint(), theme().muted));
    }
    if !stroke.is_empty() {
        row = row.child(key_hint(key_label(&stroke)));
    }
    // The keyboard button: change the shortcut on Settings' Keymap page, without running the command.
    // Faint away from the chosen row, and clear under the pointer.
    row.child(
        view().opacity(if on_row { 1.0 } else { alpha::FAINT }).hover(|s| s.opacity(1.0)).child(
            ibtn(Lucide::Keyboard, "Change shortcut", format!("pal-rebind-{}", c.id.replace('.', "-")))
                .icon_size(size::ICON)
                .icon_color(theme().hint())
                .no_tip()
                .in_row()
                .on_press(move || to_settings(w, SettingsJump::Rebind(c.id.clone()))),
        ),
    )
}

/// A setting: "Settings: <name>" and its page; a press shows it in Settings.
fn set_row(w: Ws, s: Setting, mask: Vec<bool>, on_row: bool) -> View {
    let name = format!("Settings: {}", s.label);
    let mut m = vec![false; "Settings: ".len()];
    m.extend(mask);
    let name_line = name_text(&name, "Settings: ".len(), &m);
    let press = move || to_settings(w, SettingsJump::Setting(s.key));
    overlay_row(format!("pal-setting-{}", s.key), name_line, RowLead::Nothing, move || on_row, press).label(name).child(overlay_tag(s.page))
}

/// A Log Space or a Recent Open: its icon (if it has one), name and detail.
fn place_row(w: Ws, f: Found, mask: &[bool], on_row: bool) -> View {
    let lead = f.glyph.map_or(RowLead::Nothing, RowLead::Icon);
    let place = f.place;
    let press = move || run_place(w, &place);
    overlay_row(format!("pal-{}", f.key), name_text(&f.name, 0, mask), lead, move || on_row, press).label(f.name.clone()).child(overlay_detail(f.detail))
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
        .child(link_btn(format!("Search settings for “{typed}” →"), "pal-search-settings").on_press(move || to_settings(w, SettingsJump::Search(search.clone()))))
}
