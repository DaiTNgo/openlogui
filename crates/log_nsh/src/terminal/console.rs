//! The Terminal's panel: console lines, `/` list, prompt row, Settings page.

use nsh_icon_lucide::Lucide;
use crate::commands::engine::{needs_value, spec_on};
use crate::commands::model::{Source, TermCmd, set_name};
use log_core::device::Device;
use crate::kit::*;
use crate::kit::tokens::Palette;
use nsh_base::theme;
use crate::command::Command;
use crate::kit::key_label;
use crate::ws::Ws;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::element::input;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use super::{Caused, Kind, Line, all, arrow, asks, builtin, cancelled, cancelled_which, caused, chose_device, comp_list, complete, confirmed, device_name, focus, listed, needs, not_here, offline, prompt_name, prompt_text, prompt_tip, run_line, server, shell_listed, show_caused, stop, submit};

/// The prompt row under the console: one of a kind (the field and its inset).
const PROMPT_H: f32 = crate::terminal::input::PROMPT_H;
/// The "Save as" field: one of a kind, room for a command's name.
const SAVE_NAME_W: f32 = 130.0;
/// The `/` list: its width, how far above the field's row it opens (the
/// prompt row and a gap), and its tallest before it scrolls. One of a kind.
pub(super) const SLASH_LIST_W: f32 = 560.0;
pub(super) const SLASH_LIST_BOTTOM: f32 = PROMPT_H + sp::XS;
pub(super) const SLASH_LIST_MAX_H: f32 = 300.0;

// ----- the panel -----------------------------------------------------------------

/// A command's name (`/bookmark`, a pinned chip): it can be pressed.
/// The prompt while the line starts with `!`: a shell command, not one of the app's.

/// A line typed with `!` offers "Save as command"; while saving, the name field and Save under it.
fn line_with_save(w: Ws, i: usize, l: &Line) -> View {
    let row = line_view(w, i, l);
    if l.kind != Kind::You || !l.text.starts_with('!') || l.text.trim() == "!" {
        return row;
    }
    let cs = w.cmds;
    let saving = cs.saving().with(|s| s.as_ref().filter(|(at, _)| *at == i).map(|(_, n)| n.clone()));
    let text = l.text.clone();
    let row = row.child(
        ui("Save as command")
            .ml_2p5()
            .text_xs()
            .text_color(theme().primary)
            .cursor_pointer()
            .tooltip(crate::kit::overlay::tip("Save this line as a command"))
            .test_id(&format!("term-save-{i}"))
            .on_press(move || cs.save_line(Some((i, crate::commands::name_for(&text))))),
    );
    let Some(name) = saving else { return row };
    let typed = signal(name);
    let (line, line2) = (l.text.clone(), l.text.clone());
    let form = view()
        .flex_row()
        .items_center()
        .gap_2()
        .ml_4()
        .mt_1()
        .mb_0p5()
        .px_2()
        .py_1p5()
        .rounded_md()
        .border_1()
        .border_color(theme().primary_wash_edge())
        .bg(theme().primary_wash())
        .test_id("term-save-form")
        .child(ui("Save as").text_xs().text_color(theme().muted_foreground))
        .child(
            input()
                .w(px(SAVE_NAME_W))
                .h(px(size::BTN))
                .font_family(crate::kit::mono_family())
                .text_xs()
                .label("Command name")
                .value(typed)
                .on_change(move |s: &str| typed.set(s.to_string()))
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |s: &str| crate::commands::save_line(w, &line, s))
                .test_id("term-save-name"),
        )
        .child(ui("My commands, every Project").flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().muted_foreground))
        .child(
            view()
                .h(px(size::BTN))
                .px_2p5()
                .rounded_md()
                .bg(theme().primary)
                .items_center()
                .justify_center()
                .cursor_pointer()
                .test_id("term-save-do")
                .on_press(move || crate::commands::save_line(w, &line2, &typed.get_untracked()))
                .child(ui("Save").text_xs().font_weight(FontWeight::MEDIUM).text_color(theme().background)),
        )
        .child(
view().cursor_pointer().label("Cancel").test_id("term-save-x").on_press(move || cs.save_line(None)).child(icon(Lucide::X, size::ICON_SM).text_color(theme().hint())));
    view().child(row).child(form)
}

fn line_view(w: Ws, i: usize, l: &Line) -> View {
    // What the command printed reads darkest; what the app says about it is quieter. `ansi_text` takes the
    // Palette and `0xRRGGBB` (its spans are made like the Lit emulator's).
    let pal = Palette::now();
    let (pre, color, weight) = match l.kind {
        Kind::You => ("› ", pal.fg(), FontWeight::SEMIBOLD),
        Kind::Out => ("  ", pal.fg(), FontWeight::NORMAL),
        Kind::Err => ("  ", pal.error(), FontWeight::NORMAL),
        Kind::Note => ("  ", pal.muted(), FontWeight::NORMAL),
        Kind::Caused => ("  ", pal.muted(), FontWeight::NORMAL),
    };
    let mut row = view().flex_row().when(l.kind == Kind::You, |v| v.mt_2());
    if !pre.is_empty() {
        row = row.child(mono(pre).text_color(if l.kind == Kind::You { theme().primary } else { theme().ghost() }).font_weight(FontWeight::SEMIBOLD));
    }
    let Some((r, c)) = l.link.clone() else {
        return row.child(ansi_text(&pal, &l.text, color).whitespace_normal().flex_1().min_w(px(0.0)).font_weight(weight));
    };
    // "12 new lines in api-prod" is a link to the first of them.
    let piece = |s: &str| mono(s.to_string()).text_color(rgb(color));
    let parts = view()
        .flex_row()
        .flex_wrap()
        .flex_1()
        .min_w(px(0.0))
        .child(piece(&l.text[..r.start]))
        .child(
            mono(l.text[r.clone()].to_string())
                .text_color(theme().primary)
                .underline()
                .cursor_pointer()
                .label("Show the first of these lines in the view")
                .tooltip(crate::kit::overlay::tip("Show the first of these lines in the view"))
                .test_id(&format!("term-caused-{i}"))
                .on_press(move || show_caused(w, &c)),
        )
        .child(piece(&l.text[r.end..]));
    row.child(parts)
}

/// The console's text as it shows: what was typed after "› ", every line in order.
pub fn console_text(w: Ws) -> String {
    w.term.lines.with_untracked(|v| v.iter().map(|l| if l.kind == Kind::You { format!("› {}", l.text) } else { crate::kit::ansi::strip(&l.text) }).collect::<Vec<_>>().join("\n"))
}

/// A line as a command printed it: its ANSI colors in the palette's
/// (`crate::kit::ansi`), the rest in `color`, no escape shown.
/// Parsed once per line and color (`ansi::parse_cached`): a row scrolled
/// back into sight does not parse it again.
pub(crate) fn ansi_text(p: &Palette, raw: &str, color: u32) -> Text {
    let parsed = crate::kit::ansi::parse_cached(p, raw, color);
    let (plain, spans) = (&parsed.0, &parsed.1);
    if spans.is_empty() {
        return mono(plain.clone()).text_color(rgb(color));
    }
    let mut out = mono("").text_color(rgb(color));
    let mut at = 0;
    for &(ref r, look) in spans {
        if r.start > at {
            out = out.child(SharedString::from(plain[at..r.start].to_string()));
        }
        let mut t = text(SharedString::from(plain[r.clone()].to_string())).text_color(rgb(look.fg));
        if let Some(bg) = look.bg {
            t = t.bg(rgb(bg));
        }
        if look.bold {
            t = t.font_weight(FontWeight::BOLD);
        }
        if look.italic {
            t = t.italic();
        }
        if look.underline {
            t = t.underline();
        }
        out = out.child(t);
        at = r.end;
    }
    if at < plain.len() {
        out = out.child(SharedString::from(plain[at..].to_string()));
    }
    out
}

/// A right click in the console: Copy (while text is selected), Copy all, Clear.
fn console_menu(w: Ws, at: Point<Points>) {
    let sel = w.term.selected.get_untracked();
    let mut items = Vec::new();
    if !sel.is_empty() {
        items.push(MenuItem::new("Copy").on_select(move || {
            let _ = set_clipboard_text(sel.clone());
        }));
    }
    items.push(MenuItem::new("Copy all").on_select(move || {
        let _ = set_clipboard_text(console_text(w));
    }));
    items.push(MenuItem::new("Clear").on_select(move || builtin(w, "clear", "")));
    let _ = popup_menu_at(items, at);
}

/// Runs a pinned command, or its Shortcut: one that takes a value here is
/// typed in the prompt instead; one that does not run on this Device runs at
/// once, which says why (nothing runs).
pub(super) fn run_pinned(w: Ws, c: &TermCmd) {
    if asks(w, c) && not_here(w, c, untracked(|| server(w)).as_ref()).is_none() {
        w.term.q.set(format!("/{} ", c.name));
        focus(w);
    } else {
        run_line(w, format!("/{}", c.name));
    }
}

/// A right click on a pinned command: Run, Edit… (not a built-in), Unpin.
fn pin_menu(w: Ws, c: TermCmd, at: Point<Points>) {
    let (run_c, edit_c, name) = (c.clone(), c.clone(), c.name.clone());
    let items = vec![
        MenuItem::new("Run").on_select(move || run_pinned(w, &run_c)),
        MenuItem::new("Edit…").disabled(c.from == Source::Built).on_select(move || {
            crate::commands::show_dock(w);
            crate::commands::edit(w, &edit_c);
        }),
        MenuItem::new("Unpin").on_select(move || crate::commands::toggle_pin(w, &name)),
    ];
    let _ = popup_menu_at(items, at);
}

fn slash_list(w: Ws, v: Vec<TermCmd>) -> View {
    let sel = w.term.sel.get().min(v.len().saturating_sub(1));
    let dev = untracked(|| server(w));
    let mut list = view().p_1();
    // Built in, the Project's, each Set's, then My commands.
    let mut groups: Vec<(String, Source)> = vec![("Built in".into(), Source::Built)];
    for c in &v {
        if !groups.iter().any(|(_, f)| *f == c.from) {
            let title = match &c.from {
                Source::Built => continue,
                Source::Project(_) => "Project · .logviewer/commands.toml".to_string(),
                Source::User(_) => "My commands".to_string(),
                Source::Set(f) => format!("Set · {}", set_name(f)),
            };
            groups.push((title, c.from.clone()));
        }
    }
    groups.sort_by_key(|(_, f)| match f {
        Source::Built => 0,
        Source::Project(_) => 1,
        Source::Set(_) => 2,
        Source::User(_) => 3,
    });
    for (title, from) in groups {
        let items: Vec<&TermCmd> = v.iter().filter(|c| c.from == from).collect();
        if items.is_empty() {
            continue;
        }
        list = list.child(ui(title).pt_1p5().pb_1().px_2().text_xs().text_color(theme().faint()));
        for c in items {
            let i = v.iter().position(|x| x == c).unwrap_or(0);
            let on = i == sel;
            let name = c.name.clone();
            let pin_name = c.name.clone();
            let pin_on = crate::commands::pinned(w, &c.name);
            // One that does not run on this Device: greyed, with why (a press runs it, which says why).
            let why = not_here(w, c, dev.as_ref());
            let mut item = row_btn()
                .gap_2()
                .px_2()
                .py_1p5()
                .rounded_md()
                .bg(if on { theme().primary_row() } else { theme().background })
                .hover_row(on, theme().primary_row())
                .opacity(if why.is_some() { alpha::DISABLED } else { 1.0 });
            if let Some(why) = why {
                item = item.label(why.clone()).tooltip(crate::kit::overlay::tip(why));
            }
            list = list.child(
                item
                    .test_id(&format!("term-cmd-{}", c.name))
                    .on_press(move || {
                        w.term.q.set(format!("/{name}"));
                        w.term.sel.set(0);
                        submit(w);
                        focus(w);
                    })
                    .child(mono(format!("/{}", c.name)).text_color(theme().primary_text()).font_weight(FontWeight::SEMIBOLD))
                    // The values left to type on this Device: not those it fills.
                    .child(mono(spec_on(&c.args, dev.as_ref())).text_xs().text_color(theme().faint()))
                    .child(ui(c.about.clone()).flex_1().min_w(px(0.0)).truncate().text_color(theme().muted_foreground))
                    .child(
                        box_btn(size::BTN_XS, size::BTN_XS).rounded_md()
                            .label(if pin_on { "Unpin from above the prompt" } else { "Pin above the prompt" })
                            .tooltip(crate::kit::overlay::tip(if pin_on { "Unpin from above the prompt" } else { "Pin above the prompt" }))
                            .test_id(&format!("term-pin-{}", c.name))
                            .on_press(move || crate::commands::toggle_pin(w, &pin_name))
                            .child(icon(Lucide::Pin, size::ICON_SM).text_color(if pin_on { theme().primary_text() } else { theme().ghost() })),
                    )
                    .child(mono(if c.key.is_empty() { String::new() } else { key_label(&c.key) }).text_xs().text_color(theme().muted_foreground)),
            );
        }
    }
    if v.is_empty() {
        list = list.child(ui("No command matches · /help lists them").p_2().text_color(theme().faint()));
    }
    let hint = |s: &'static str| ui(s).text_xs().text_color(theme().faint());
    // A popup over the console, from just above the field.
    view()
        .absolute()
        .left_2()
        .bottom(px(SLASH_LIST_BOTTOM))
        .w(px(SLASH_LIST_W))
        .rounded_lg()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .test_id("term-slash")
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
            .child(hint("Tab complete"))
            .child(hint("Enter run"))
            .child(spacer())
            .child(ui(format!("Pin to keep a command above the prompt · runs on {}", server(w).map_or("no Device".to_string(), |d| d.name))).text_xs().text_color(theme().faint()))
            .child(ui("Manage commands…").text_xs().text_color(theme().primary).cursor_pointer().test_id("term-manage").on_press(move || crate::commands::show_dock(w))),
        )
}

/// The pinned commands, above the prompt: a click runs one (one that takes
/// a value here, `<needed>` or `[optional]`, is typed in the prompt
/// instead); a right click opens Run, Edit…, Unpin. One that does not run on
/// this Device stays, greyed, with why.
fn pins_row(w: Ws) -> View {
    let pins: Vec<TermCmd> = crate::commands::pins(w);
    let dev = device_name(w).and_then(|_| untracked(|| server(w)));
    // Only the pins, the commands and the Device's name are tracked: a Live
    // batch does not make the chips (and their tooltips) again.
    let dn = device_name(w).filter(|n| untracked(|| w.dev.get(n).is_some())).unwrap_or_else(|| "this Device".to_string());
    let mut row = view().flex_row().flex_wrap().items_center().gap_1p5().pt_1p5().pl_3p5().pr_2p5().label("Pinned commands").test_id("term-pins");
    for c in &pins {
        let key = if c.key.is_empty() { String::new() } else { format!("  {}", key_label(&c.key)) };
        let spec = spec_on(&c.args, dev.as_ref());
        let why = not_here(w, c, dev.as_ref());
        let tip_text = match &why {
            // Greyed: a press runs it, which says why and runs nothing.
            Some(y) => format!("{y}{key} · right-click for more"),
            None if asks(w, c) => format!("Fill /{} in the prompt: it {} {spec}{key} · right-click for more", c.name, if needs_value(&spec) { "needs" } else { "takes" }),
            None => format!("Run /{} on {dn}{key} · right-click for more", c.name),
        };
        let (run_c, menu_c) = (c.clone(), c.clone());
        let mut chip = row_btn()
            .opacity(if why.is_some() { alpha::DISABLED } else { 1.0 })
            .h(px(size::BTN_SM))
            .gap_1p5()
            .px_2()
            .rounded_full()
            .border_1()
            .border_color(theme().border)
            .bg(theme().sidebar)
            .tooltip(crate::kit::overlay::tip(tip_text))
            .test_id(&format!("term-pinned-{}", c.name))
            .on_press(move || run_pinned(w, &run_c))
            .on_context_menu(move |e: &ContextMenuEvent| pin_menu(w, menu_c.clone(), e.page_position))
            .child(mono(format!("/{}", c.name)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary_text()));
        if let Some(y) = &why {
            chip = chip.label(y.clone());
        }
        if !spec.is_empty() {
            chip = chip.child(mono(spec).text_xs().text_color(theme().faint()));
        }
        if !c.key.is_empty() {
            chip = chip.child(mono(key_label(&c.key)).text_xs().text_color(theme().muted_foreground));
        }
        row = row.child(chip);
    }
    row.child(spacer()).child(
        box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
            .label("Commands dock")
            .tooltip(crate::kit::overlay::tip("Commands dock"))
            .test_id("term-cmds-dock")
            .on_press(move || crate::commands::show_dock(w))
            .child(icon(Lucide::ListVideo, size::ICON_SM).text_color(theme().muted_foreground)),
    )
}

/// The prompt row: the Device `!` runs on, the field, what it is doing.
fn prompt_row(w: Ws) -> View {
    let t = w.term;
    view()
        .h(px(PROMPT_H))
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3p5()
        .pr_2p5()
        // The Device `!` runs on, then the prompt: "prod-2 ›" (faint while lost; the hint says so).
        .child(
            mono(move || SharedString::from(prompt_text(w).0))
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .text_color(move || if prompt_text(w).1 { theme().faint() } else if t.q.with(|q| q.starts_with('!')) { theme().ok_text() } else { theme().primary_text() })
                // The shell's whole folder (the prompt may cut it), else the Device.
                .tooltip(crate::kit::overlay::tip_live(move || {
                    SharedString::from(prompt_tip(w).or_else(|| device_name(w).map(|n| format!("Runs on {n}"))).unwrap_or_default())
                }))
                .test_id("term-prompt"),
        )
        .child(
            crate::terminal::input::line_field(t.q)
                .placeholder(move || if t.feeding.with(Option::is_some) { "input for the running command".to_string() } else { "/ command · ! shell".to_string() })
                .label("Terminal")
                .on_change(move |s: &str| {
                    t.q.set(s.to_string());
                    t.sel.set(0);
                })
                // What the field shows is what runs: a bộ gõ that cancels or commits
                // composed text may not have fired `on_change`, so `t.q` could be stale.
                .on_submit(move |s: &str| {
                    if t.q.get_untracked() != s {
                        t.q.set(s.to_string());
                    }
                    submit(w)
                })
                .on_focus(move || t.focused.set(true))
                .on_blur(move || t.focused.set(false))
                .element_ref(&t.field)
                .test_id("term-input"),
        )
        // What it is doing; while a command runs, "running…" and Stop (⌃C) in
        // the same slot at the row's end: the field keeps its place.
        .child(
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .child(
                    ui(move || {
                        let (_, off) = prompt_text(w);
                        SharedString::from(if t.busy.get() {
                            "running…".to_string()
                        } else if off {
                            format!("{} is offline", device_name(w).map_or(String::new(), |n| prompt_name(&n)))
                        } else {
                            String::new()
                        })
                    })
                    .text_xs()
                    .text_color(theme().faint()),
                )
                .child(when(move || t.busy.get(), move || stop_button(w))),
        )
}

/// Stop, while a command runs: no taller than the prompt row. Pressed, it
/// leaves the keyboard focus where it is (⌃C still stops from the field).
fn stop_button(w: Ws) -> View {
    crate::terminal::input::stop_button("term-stop", move || stop(w))
}

/// "Run /restart on prod-2?" in place of the prompt, before a command that
/// asks runs, with why it asks and what it runs ("/restart asks before
/// running · runs: systemctl restart api"), on one row of the prompt's
/// height. Run runs it, Cancel runs nothing; Enter and Esc do the same only
/// while its Run has the keyboard focus (bound in [`body`]), else the hint
/// says it is waiting and a click on the row gives it the focus again.
pub(super) fn confirm_row(w: Ws, line: String) -> View {
    // Its Run takes the keyboard focus once this row is up: the field it
    // takes the place of is gone by then (Enter in it asked).
    let run = w.term.ask_run;
    set_timeout(Duration::from_millis(30), move || run.focus());
    let t = w.term;
    let on = match device_name(w) {
        Some(n) => format!("on {}?", prompt_name(&n)),
        None => "?".to_string(),
    };
    let why = crate::commands::run::why_asked(w, &line, untracked(|| server(w)).as_ref());
    let button = |label: &'static str, id: &'static str, primary: bool, press: fn(Ws)| {
        view()
            .h(px(size::BTN))
            .px_2p5()
            .rounded_md()
            .border_1()
            .border_color(if primary { theme().primary } else { theme().border })
            .bg(if primary { theme().primary } else { theme().background })
            .items_center()
            .justify_center()
            .cursor_pointer()
            .test_id(id)
            .on_press(move || press(w))
            .child(ui(label).text_xs().font_weight(FontWeight::MEDIUM).text_color(if primary { theme().background } else { theme().fg_2() }))
    };
    view()
        .h(px(PROMPT_H))
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3p5()
        .pr_2p5()
        .bg(theme().primary_wash())
        .label("Run this command?")
        .test_id("term-confirm")
        .focusable(false)
        .on_press(move || t.ask_run.focus())
        .child(ui("Run").flex_none().font_weight(FontWeight::MEDIUM))
        .child(mono(line).min_w(px(0.0)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary_text()))
        .child(ui(on).flex_none().font_weight(FontWeight::MEDIUM))
        // Why it asks and what runs: what is left of the row, cut at its end.
        .child(ui(why).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().muted_foreground).test_id("term-confirm-why"))
        // Whether Enter and Esc answer it now; before the buttons, so they hold still.
        .child(ui(move || SharedString::from(if t.ask_focused.get() { "Enter runs · Esc cancels" } else { "Waiting for an answer" })).flex_none().text_xs().text_color(theme().faint()).test_id("term-confirm-hint"))
        .child(
            button("Run", "term-confirm-run", true, confirmed)
                .focusable(true)
                .element_ref(&t.ask_run)
                .on_focus(move || t.ask_focused.set(true))
                .on_blur(move || t.ask_focused.set(false)),
        )
        .child(button("Cancel", "term-confirm-cancel", false, cancelled).focusable(false))
}

/// "Run /restart on  [prod-1] [prod-2]  Cancel" in place of the prompt, on
/// one row of its height: a Live Log Space of several Devices, no row of one
/// selected, so which one the line runs on is asked (never this computer).
/// The choice is kept for this Terminal until a row of another Device is
/// selected.
pub(super) fn which_row(w: Ws, line: String) -> View {
    let devices = w.term.shell.get_untracked();
    let button = |label: String, id: String, primary: bool, press: Rc<dyn Fn()>| {
        view()
            .flex_none()
            .h(px(size::BTN))
            .px_2p5()
            .rounded_md()
            .border_1()
            .border_color(if primary { theme().primary } else { theme().border })
            .bg(if primary { theme().primary } else { theme().background })
            .items_center()
            .justify_center()
            .cursor_pointer()
            .test_id(&id)
            .on_press(move || press())
            .child(ui(label).text_xs().font_weight(FontWeight::MEDIUM).text_color(if primary { theme().background } else { theme().fg_2() }))
    };
    let mut row = view()
        .h(px(PROMPT_H))
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3p5()
        .pr_2p5()
        .bg(theme().primary_wash())
        .label("Run on which Device?")
        .test_id("term-which")
        .child(ui("Run").flex_none().font_weight(FontWeight::MEDIUM))
        .child(mono(line).min_w(px(0.0)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary_text()))
        .child(ui("on which Device?").flex_none().font_weight(FontWeight::MEDIUM))
        .child(spacer());
    for d in devices {
        let n = d.clone();
        row = row.child(button(prompt_name(&d), format!("term-which-{d}"), true, Rc::new(move || chose_device(w, n.clone()))));
    }
    row.child(button("Cancel".to_string(), "term-which-cancel".to_string(), false, Rc::new(move || cancelled_which(w))))
}

/// About the height of a line of the console (12.5 pt monospace), before it is measured.
const LINE_H: f32 = 18.0;

/// The Terminal's lines and its field. It sits where `panels` puts it (a tab
/// of the Bottom View by default); as a tab it has no head of its own.
pub fn body(w: Ws) -> View {
    let t = w.term;
    // A virtual list, a row per line: only the lines in sight are made, and
    // a line added draws its own row (each row's line is a memo: the rows
    // whose line did not change are not drawn again).
    let lines = nsh_core::element::list(move || t.lines.with(Vec::len), move |at| {
        let line = computed(move || t.lines.with(|v| v.get(at.index()).cloned()));
        view().child(dynamic(move || match line.get() {
            Some(l) => line_with_save(w, at.index(), &l),
            None => view(),
        }))
    })
    .estimated_item_size(px(LINE_H))
    // At its end, it stays there as lines come (`say` scrolls there too).
    .follow_end(px(LINE_H))
    .content_padding_x(px(sp::XL2))
    .content_padding_top(px(sp::MD))
    .content_padding_bottom(px(sp::XS))
    .size_full()
    .element_ref(&t.scroller)
    .test_id("term-lines");
    let body = view()
        .flex_1()
        .min_h(px(0.0))
        .bg(theme().console())
        .selectable(true)
        .on_text_selection_change(move |e: &TextSelectionEvent| t.selected.set(e.text.to_string()))
        .on_context_menu(move |e: &ContextMenuEvent| console_menu(w, e.page_position))
        .label("Terminal — right-click: Copy all, Clear")
        .test_id("term-console")
        .child(lines);
    let asking = computed(move || t.confirm.get());
    let choosing = computed(move || t.which.get());
    let field = view()
        .flex_none()
        .relative()
        .border_t(px(1.0))
        .border_color(theme().cell_line())
        .bg(theme().background)
        .child(dynamic(move || pins_row(w)))
        // The prompt, or in its place "Run /restart on prod-2?" (the same height: nothing moves).
        .child(dynamic(move || match (choosing.get(), asking.get()) {
            (Some(line), _) => which_row(w, line),
            (None, Some(line)) => confirm_row(w, line),
            (None, None) => untracked(|| prompt_row(w)),
        }))
        .child(dynamic(move || match listed(w).filter(|_| t.confirm.with(Option::is_none) && t.which.with(Option::is_none)) {
            Some(v) => slash_list(w, v),
            None => match shell_listed(w) {
                Some(v) if !v.is_empty() => comp_list(w, v),
                _ => view(),
            },
        }));
    // ↑↓ and Tab, only while the field has the focus (a key has one
    // binding at a time: Search's ↑↓ come back on blur); Enter is the field's submit.
    let keys = when(move || t.focused.get(), move || {
        let keys = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("down", keys, move |_| arrow(w, true));
        on_key_with("up", keys, move |_| arrow(w, false));
        on_key_with("tab", keys, move |_| complete(w));
        view()
    });
    // Esc closes a Tab's list, only while it shows and the field has the focus.
    let comp_keys = when(move || t.focused.get() && shell_listed(w).is_some_and(|v| !v.is_empty()), move || {
        on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| t.comp.set(None));
        view()
    });
    // ⌃C stops what runs, only while a command runs and the field has the
    // focus (⌘C, copy, is another key on a Mac). Where Ctrl+C is copy, the
    // key goes on to the field too, so what is selected there is still copied.
    let stop_keys = when(move || t.busy.get() && t.focused.get(), move || {
        let keys = KeyOptions { when: When::Always, pass_through: !apple_keys(), ..KeyOptions::default() };
        on_key_with("ctrl+c", keys, move |_| stop(w));
        view()
    });
    // Enter and Esc answer "Run /restart on prod-2?" only while its Run has
    // the keyboard focus: a key meant for the log, a field, a popup or Find
    // never answers it. Enter comes before the focused Run's own press (the
    // same answer).
    let ask_keys = when(move || t.ask_focused.get() && t.confirm.with(Option::is_some), move || {
        on_key_with("enter", KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| confirmed(w));
        on_key_with("escape", KeyOptions::default(), move |_| cancelled(w));
        view()
    });
    view().flex_1().min_h(px(0.0)).bg(theme().background).test_id("terminal").child(keys).child(comp_keys).child(stop_keys).child(ask_keys).child(body).child(field)
}

// ----- Settings › Terminal commands -----------------------------------------------

/// The Settings page: Terminal Commands have their own dock (run, pin, share
/// them there; ✎ edits one in a tab); their shortcuts are in Keymap. Files
/// that could not be read are said here too.
pub fn settings_page(w: Ws) -> View {
    let l = w.term.loaded.get();
    let mut out = view().child(
        view()
            .flex_row()
            .items_center()
            .gap_3p5()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(theme().cell_line())
            .bg(theme().sidebar)
            .test_id("set-term-card")
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(ui("Terminal Commands have their own dock").text_sm().font_weight(FontWeight::MEDIUM))
                    .child(ui("Run, pin and share them from the Commands dock; ✎ on a command edits it in a tab. Their shortcuts are in Keymap.").whitespace_normal().mt_1().text_xs().text_color(theme().faint())),
            )
            .child(
                view()
                    .h(px(size::SMALL_BAR_H))
                    .px_3()
                    .rounded_md()
                    .bg(theme().primary)
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .test_id("set-term-open-dock")
                    .on_press(move || crate::commands::show_dock(w))
                    .child(ui("Open the Commands dock").font_weight(FontWeight::MEDIUM).text_color(theme().background)),
            ),
    );
    if let Some(p) = l.project.clone() {
        out = out.child(ui("Open .logviewer/commands.toml").mt_2p5().text_xs().text_color(theme().primary).cursor_pointer().test_id("set-term-open").on_press(move || open_file(w, p.clone())));
    }
    for e in &l.errors {
        out = out.child(ui(e.clone()).whitespace_normal().mt_1p5().text_xs().text_color(theme().destructive));
    }
    out
}

/// Opens a file in the app the system gives it; says so when it could not.
fn open_file(w: Ws, p: PathBuf) {
    w.root.run(|| {
        spawn(async move {
            if let Err(e) = nsh_core::element::open_path(p.clone()).await {
                w.say(format!("Could not open {}: {e}", p.display()));
            }
        })
    });
}
