//! The Terminal's panel: console lines, `/` list, prompt row.

use nsh_icon_lucide::Lucide;
use crate::commands::engine::{needs_value, spec_of};
use crate::commands::model::{Source, TermCmd, set_name};
use crate::kit::*;
use crate::kit::tokens::Palette;
use crate::terminal::{Kind, ansi_text, prompt_name};
use nsh_base::theme;
use crate::kit::key_label;
use crate::ws::Ws;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::time::Duration;
use super::{Line, arrow, asks, builtin, cancelled, cancelled_which, chose_device, comp_list, complete, confirmed, device_name, focus, listed, not_here, prompt_text, prompt_tip, run_line, server, shell_listed, show_caused, stop, submit};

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
        link_btn("Save as command", format!("term-save-{i}"))
            .on_press(move || cs.save_line(Some((i, crate::commands::name_for(&text)))))
            .ml_2p5()
            .tooltip(crate::kit::overlay::tip("Save this line as a command")),
    );
    let Some(name) = saving else { return row };
    let typed = signal(name);
    let line = l.text.clone();
    let refused = cs.save_refused();
    let name_field = element_ref();
    let save = move |name: &str| {
        // Refused, the focus is in the name, wherever the press was.
        if !crate::commands::save_line(w, &line, name) {
            name_field.focus();
        }
    };
    let (press, free_save) = (save.clone(), save.clone());
    let free = dynamic(move || match refused.get().and_then(|(_, free)| free) {
        None => view(),
        Some(free) => {
            let save = free_save.clone();
            link_btn(format!("Use {free}"), "term-save-free").on_press(move || {
                typed.set(free.clone());
                save(&free)
            })
        }
    });
    let form = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(note_line("Save as", NoteTone::Muted))
        .child(
            field()
                .width(SAVE_NAME_W)
                .label("Command name")
                .value(typed)
                .on_change(move |s: &str| {
                    typed.set(s.to_string());
                    refused.set(None);
                })
                .error_when(move || refused.with(|r| r.is_some()))
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |s: &str| save(s))
                .element_ref(&name_field)
                .test_id("term-save-name"),
        )
        .child(note_line("My commands, every Project", NoteTone::Muted).flex_1().min_w(px(0.0)))
        .child(btn("Save", "term-save-do").primary(true).on_press(move || press(&typed.get_untracked())))
        .child(ibtn(Lucide::X, "Cancel", "term-save-x").icon_color(theme().hint()).no_tip().on_press(move || cs.save_line(None)));
    // The line for a refusal is always there, as high as its button: it moves nothing.
    let says = view()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::BTN_SM))
        .child(view().flex_shrink(1.0).min_w(px(0.0)).child(message_slot("term-save", move || refused.with(|r| r.as_ref().map(|(why, _)| why.clone())), || None)))
        .child(view().flex_none().child(free));
    let form = view()
        .ml_4()
        .mt_1()
        .mb_0p5()
        .px_2()
        .py_1p5()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(theme().primary_wash_edge())
        .bg(theme().primary_wash())
        .test_id("term-save-form")
        .child(form)
        .child(says);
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
        list = list.child(cap(title).mt_1p5().mb_1().mx_2());
        for c in items {
            let i = v.iter().position(|x| x == c).unwrap_or(0);
            let on = i == sel;
            let name = c.name.clone();
            let pin_name = c.name.clone();
            let pin_on = crate::commands::pinned(w, &c.name);
            // One that does not run on this Device: greyed, with why (a press runs it, which says why).
            let why = not_here(w, c, dev.as_ref());
            let mut item = list_row(format!("term-cmd-{}", c.name)).selected(on).dimmed(why.is_some()).rounded().face();
            if let Some(why) = why {
                item = item.label(why.clone()).tooltip(crate::kit::overlay::tip(why));
            }
            list = list.child(
                item
                    .on_press(move || {
                        w.term.q.set(format!("/{name}"));
                        w.term.sel.set(0);
                        submit(w);
                        focus(w);
                    })
                    .child(mono(format!("/{}", c.name)).text_color(theme().primary_text()).font_weight(FontWeight::SEMIBOLD))
                    // The values left to type on this Device: not those it fills.
                    .child(mono(spec_of(w, c, dev.as_ref())).text_xs().text_color(theme().faint()))
                    .child(ui(c.about.clone()).flex_1().min_w(px(0.0)).truncate().text_color(theme().muted_foreground))
                    .child(
                        ibtn(Lucide::Pin, if pin_on { "Unpin from above the prompt" } else { "Pin above the prompt" }, format!("term-pin-{}", c.name))
                            .size(BtnSize::Xs)
                            .icon_color(if pin_on { theme().primary_text() } else { theme().ghost() })
                            .in_row()
                            .tip(if pin_on { "Unpin from above the prompt" } else { "Pin to keep this command above the prompt" })
                            .on_press(move || crate::commands::toggle_pin(w, &pin_name)),
                    )
                    .child(mono(if c.key.is_empty() { String::new() } else { key_label(&c.key) }).text_xs().text_color(theme().muted_foreground)),
            );
        }
    }
    if v.is_empty() {
        list = list.child(note("No command matches · /help lists them", NoteTone::Hint).m_2());
    }
    // A popup over the console, from just above the field.
    popover_card(SLASH_LIST_W)
        .absolute()
        .left_2()
        .bottom(px(SLASH_LIST_BOTTOM))
        .test_id("term-slash")
        .child(scroll().max_h(px(SLASH_LIST_MAX_H)).child(list))
        .child(slash_foot(w, server(w).map_or("no Device".to_string(), |d| d.name)))
}

/// The foot of the / list: the Device its commands run on (cut, whole in its tooltip), and the way to the dock.
fn slash_foot(w: Ws, device: String) -> View {
    let runs_on = format!("Runs on {device}");
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_2()
        .pt_1p5()
        .pb_1()
        .mt_1()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .tooltip(crate::kit::overlay::tip_wrapped(runs_on.clone()))
                .child(note_line(runs_on, NoteTone::Hint).test_id("term-runs-on")),
        )
        .child(link_btn("Manage commands…", "term-manage").on_press(move || crate::commands::show_dock(w)).flex_shrink_0())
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
        let spec = spec_of(w, c, dev.as_ref());
        let why = not_here(w, c, dev.as_ref());
        let tip_text = match &why {
            // Greyed: a press runs it, which says why and runs nothing.
            Some(y) => format!("{y}{key} · right-click for more"),
            None if asks(w, c) => format!("Fill /{} in the prompt: it {} {spec}{key} · right-click for more", c.name, if needs_value(&spec) { "needs" } else { "takes" }),
            None => format!("Run /{} on {dn}{key} · right-click for more", c.name),
        };
        let (run_c, menu_c) = (c.clone(), c.clone());
        let mut chip = btn(format!("/{}", c.name), format!("term-pinned-{}", c.name))
            .mono()
            .tone(BtnTone::Accent)
            .shape(Shape::Circular)
            .size(BtnSize::Small)
            .dimmed(why.is_some())
            .tip(tip_text);
        if let Some(y) = &why {
            chip = chip.name(y.clone());
        }
        if !spec.is_empty() {
            chip = chip.secondary(spec);
        }
        if !c.key.is_empty() {
            chip = chip.key(key_label(&c.key));
        }
        row = row.child(chip.on_press(move || run_pinned(w, &run_c)).on_context_menu(move |e: &ContextMenuEvent| pin_menu(w, menu_c.clone(), e.page_position)));
    }
    row.child(spacer()).child(
        ibtn(Lucide::ListVideo, "Commands dock", "term-cmds-dock").icon_size(size::ICON_SM).on_press(move || crate::commands::show_dock(w)),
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
                    note_line(move || {
                        let (_, off) = prompt_text(w);
                        SharedString::from(if t.busy.get() {
                            "running…".to_string()
                        } else if off {
                            format!("{} is offline", device_name(w).map_or(String::new(), |n| prompt_name(&n)))
                        } else {
                            String::new()
                        })
                    }, NoteTone::Hint),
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
        .child(note_line(why, NoteTone::Muted).flex_1().min_w(px(0.0)).test_id("term-confirm-why"))
        // Whether Enter and Esc answer it now; before the buttons, so they hold still.
        .child(note_line(move || SharedString::from(if t.ask_focused.get() { "Enter runs · Esc cancels" } else { "Waiting for an answer" }), NoteTone::Hint).flex_none().test_id("term-confirm-hint"))
        .child(
            // `face`: the focus must be on the view that `ask_run` holds.
            btn("Run", "term-confirm-run")
                .primary(true)
                .face()
                .on_press(move || confirmed(w))
                .element_ref(&t.ask_run)
                .on_focus(move || t.ask_focused.set(true))
                .on_blur(move || t.ask_focused.set(false)),
        )
        .child(btn("Cancel", "term-confirm-cancel").no_focus().on_press(move || cancelled(w)))
}

/// "Run /restart on  [prod-1] [prod-2]  Cancel" in place of the prompt, on
/// one row of its height: a Live Log Space of several Devices, no row of one
/// selected, so which one the line runs on is asked (never this computer).
/// The choice is kept for this Terminal until a row of another Device is
/// selected.
pub(super) fn which_row(w: Ws, line: String) -> View {
    let devices = w.term.shell.get_untracked();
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
        row = row.child(btn(prompt_name(&d), format!("term-which-{d}")).primary(true).on_press(move || chose_device(w, n.clone())));
    }
    row.child(btn("Cancel", "term-which-cancel").on_press(move || cancelled_which(w)))
}

/// About the height of a line of the console (12.5 pt monospace), before it is measured.
const LINE_H: f32 = size::LINE_MONO;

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
