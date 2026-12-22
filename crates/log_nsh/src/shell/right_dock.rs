//! The right dock: full height beside the center and the status bar, one panel at a time (Filter / Highlights / Columns).

use log_core::view_cols::{Cols, ViewCol};
use nsh_base::{accordion, accordion_header, accordion_item, accordion_panel, accordion_trigger, theme};
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::Appearance;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use log_core::filter::ValueState;


/// The dot on the Filter's footer button while it has conditions on: smaller
/// than `size::DOT`, it sits in the button's corner.
const ON_DOT: f32 = 5.0;

/// What the Highlights panel gets from folders above it.
fn hl_up() -> crate::highlight::panel::Up {
    crate::highlight::panel::Up {
        share_items: |w| crate::view::share::items(w, log_core::view_settings::Part::Highlights),
        column_gone: crate::view::actions::column_gone,
        text_highlights: crate::marks::markers::text_highlights_section,
        put: crate::spaces::highlights::put,
    }
}

/// What the Filter panel gets from `view/`.
fn filter_up() -> crate::filter::panel::Up {
    crate::filter::panel::Up { shown: |w| crate::view::actions::shown_view(w).into(), column_gone: crate::view::actions::column_gone }
}

pub fn right_dock(w: Ws) -> impl IntoElement {
    let Ws { side, panel, filter: fh, .. } = w;
    let cols = w.vw.cols();
    // `w.merged()` and `w.fmt_fields()` read `w.file`, which every Live batch
    // sets. As memos they tell the panels only when the answer changes, so a
    // batch does not make a panel's rows again (signal-placement 03).
    let merged = computed(move || crate::view::actions::merged(w));
    let fmt = computed(move || crate::view::actions::fmt_fields(w));
    // No Log Space open: nothing to filter, so no dock (⌘⌥B's choice is kept for later).
    // Settings, a Log Format and a Command page have no right dock: it is not shown there, and shows again on a Log Space.
    let on_page = computed(move || w.page.with(|p| matches!(p, Some(Page::Settings | Page::LogFormat(_) | Page::Command(_) | Page::Compare(_)))));
    when(move || side.get() && !w.tabs.with(|v| v.is_empty()) && !on_page.get(), move || {
        let body = dynamic(move || match panel.get() {
            Panel::Highlights => untracked(|| crate::highlight::panel::highlights_panel(w, hl_up())),
            Panel::Columns => {
                let c = cols.get();
                let row = move |label: String, on: bool, key: String| {
                    let k = key.clone();
                    switch(label.clone(), format!("col-{key}"))
                        .checked(on)
                        .label(mono(label).flex_1().text_color(theme().foreground))
                        .label_position(LabelPosition::Before)
                        // Switched here, SOURCE no longer follows Settings' Source Column.
                        .on_change(move |_| w.vw.flip_col(&k))
                        .h(px(size::ROW_H))
                        .pl(px(crate::filter::panel::NAME_X - sp::SM))
                        .pr_2()
                        .mx_1p5()
                        .rounded_md()
                        .hover_bg()
                };
                let m = merged.get();
                // The columns of the Log Format the Log Space reads with, in its order (ADR-0022).
                let fields = fmt.get();
                let listed = Cols::listed(&fields, m);
                let fixed = |label: &'static str, note: &'static str, id: &'static str| {
                    view()
                        .h(px(size::ROW_H))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .pl(px(crate::filter::panel::NAME_X - sp::SM))
                        .pr_2()
                        .mx_1p5()
                        .test_id(id)
                        .child(mono(label).flex_1().text_color(theme().foreground))
                        .child(ui(note).text_xs().text_color(theme().faint()))
                };
                // "Show all" while a column of the format, or SOURCE, is off.
                let show_all = (c.hidden(&fields, m) > 0).then(|| {
                    link_btn("Show all", "cols-show-all")
                        .name("Show every column of the Log Format")
                        .on_press(move || crate::view::actions::show_all_columns(w))
                        .px_0p5()
                });
                let mut list = view().child(panel_head(Panel::Columns.label(), "", show_all));
                for (i, x) in listed.into_iter().enumerate() {
                    let r = match &x {
                        ViewCol::Time => fixed("TIMESTAMP", "always shown", "col-time"),
                        ViewCol::Source => row("SOURCE".into(), c.source, "source".into()),
                        x => row(x.name(), c.on(x.key()), x.key().to_string()),
                    };
                    list = list.child(if i == 0 { r.mt_1() } else { r });
                }
                list.child(fixed("MESSAGE", "always shown", "col-message")).child(untracked(|| detected_columns(w, fmt))).on_context_menu(move |_: &ContextMenuEvent| crate::view::share::panel_menu(w, log_core::view_settings::Part::Columns))
            }
            Panel::Scope => untracked(|| scope_panel(w)).on_context_menu(move |_: &ContextMenuEvent| crate::view::share::panel_menu(w, log_core::view_settings::Part::Scope)),
            Panel::Filter => untracked(|| crate::filter::panel::filter_panel(w, merged, filter_up())).on_context_menu(move |_: &ContextMenuEvent| crate::view::share::panel_menu(w, log_core::view_settings::Part::Filter)),
        });
        // The footer, in line with the status bar: a button per panel (pressing the
        // one that shows does nothing, so a stray click never closes the dock), then
        // the one that hides the dock.
        let mut footer = view()
            .h(px(size::SMALL_BAR_H))
            .flex_none()
            .flex_row()
            .items_center()
            .gap_0p5()
            .px_1p5()
            .bg(theme().muted)
            .border_t(px(1.0))
            .border_color(theme().border)
            .test_id("right-dock-footer");
        for p in Panel::FOOTER {
            footer = footer.child(
                ibtn(p.icon(), p.tip(), p.button_id())
                    .size(BtnSize::Medium)
                    .appearance(Appearance::Transparent)
                    .checked(move || panel.get() == p)
                    .no_tip()
                    .on_press(move || panel.set(p))
                    .relative()
                    // A dot while the Filter has conditions on.
                    .child(when(move || p == Panel::Filter && fh.active(w) > 0, move || view().absolute().top_0p5().right_1().child(dynamic(move || dot(if fh.paused() { theme().ghost() } else { theme().primary }, ON_DOT)))))
                    // A dot while a Highlight Template this Log Space left has changed and the Highlights panel does not show (no mark on the sidebar).
                    .child(when(move || p == Panel::Highlights && panel.get() != Panel::Highlights && crate::highlight::panel::has_notice(w), move || view().absolute().top_0p5().right_1().test_id("hl-changed-dot").child(dot(theme().primary, ON_DOT)))),
            );
        }
        let footer = footer.child(spacer()).child(
            ibtn(Lucide::PanelRight, format!("Hide the right dock  {}", crate::kit::key_label("mod+alt+b")), "hide-right-dock")
                .size(BtnSize::Medium)
                .appearance(Appearance::Transparent)
                .checked(true)
                .no_tip()
                .on_press(move || side.set(false)),
        );
        view()
            .w(move || px(crate::bottom::dock_w(w, false)))
            .relative()
            .flex_none()
            .bg(theme().sidebar)
            .border_l(px(1.0))
            .border_color(theme().border)
            .test_id("right-dock")
            // Scrolls: a column lists all its values, as many as there are.
            .child(scroll().flex_1().min_h(px(0.0)).child(body))
            .child(footer)
            .child(crate::bottom::dock_splitter(w, false))
    })
}

/// Columns' "Detected" section: the fields of the lines, each a switch, off
/// at first; the field most lines hold on top, no count shown.
fn detected_columns(w: Ws, fmt: Memo<Vec<String>>) -> impl IntoElement {
    let hl = w.hl;
    // Only the names, in order: `columns` is set on every Live batch and its
    // counts move, but the list changes only when a field comes or the order does.
    let names = computed(move || {
        // Not a column of the Log Format: those are listed above. Ordered by how many lines have it.
        let fields = fmt.get();
        let mut keys: Vec<(String, usize)> = hl.columns().with(|v| v.iter().filter(|c| log_core::view_cols::is_detected(&c.key) && !fields.contains(&c.key)).map(|c| (c.key.clone(), c.lines)).collect());
        keys.sort_by(|a, b| b.1.cmp(&a.1));
        keys.into_iter().map(|(k, _)| k).collect::<Vec<String>>()
    });
    dynamic(move || {
        let keys = names.get();
        let mut v = view();
        if keys.is_empty() {
            return v;
        }
        v = v.child(ui("Detected").pl(px(crate::filter::panel::NAME_X - sp::SM)).pt_2().pb_0p5().text_xs().text_color(theme().faint()).test_id("cols-detected"));
        for key in keys {
            let k2 = key.clone();
            let on = move || w.vw.det_cols().with(|v| v.contains(&k2));
            let k3 = key.clone();
            v = v.child(
                switch(key.clone(), format!("col-det-{key}"))
                    .checked(on)
                    .label(mono(key.clone()).flex_1().text_color(theme().foreground))
                    .label_position(LabelPosition::Before)
                    .on_change(move |_| {
                        w.vw.toggle_det_col(&k3);
                    })
                    .h(px(size::ROW_H))
                    .pl(px(crate::filter::panel::NAME_X - sp::SM))
                    .pr_2()
                    .mx_1p5()
                    .rounded_md()
                    .hover_bg(),
            );
        }
        v
    })
}



/// The Scope panel: which lines are kept. The conditions it has (a value or
/// a text, shown or hidden), the hint of what a change does to this Log
/// Space's sources, "Show all lines", "Clear all" and, while lines held lie
/// outside it, "Drop them now". Conditions are set from a cell's Line Menu,
/// the Selection Menu, the Sources ticks, or the text box here.
fn scope_panel(w: Ws) -> View {
    let typed = signal(String::new());
    let id_of = move || crate::spaces::show::view_key(w).map(|(id, _)| id);
    let off = move || id_of().is_some_and(|id| crate::live::scope::scope_tracked(w, id).off);
    let summary = move || SharedString::from(if off() { "off" } else { "" });
    let actions = dynamic(move || {
        let Some(id) = id_of() else { return view() };
        let scope = crate::live::scope::scope_tracked(w, id);
        let mut row = view().flex_row().items_center();
        if !scope.is_empty() && !scope.off {
            row = row.child(link_btn("Show all lines", "scope-show-all").on_press(move || {
                crate::live::scope::show_all_lines(w, id);
            }));
        }
        if !scope.is_empty() {
            row = row.child(link_btn("Clear all", "scope-clear-all").on_press(move || {
                crate::live::scope::clear_all(w, id);
            }));
        }
        row
    });
    let hint = dynamic(move || {
        let text = id_of().map(|id| crate::live::scope::hint(w, id)).unwrap_or_default();
        note_line(text, NoteTone::Hint).mx_3().my_1p5().test_id("scope-hint")
    });
    // The conditions, one row each: its checkbox steps Show → Hide → Off, the text says which column and value.
    // Kept by column and value, each reading its own state: the pressed box keeps the focus (ui-behaviors/06).
    type Cond = (String, String, bool);
    let conds = computed(move || {
        let Some(id) = id_of() else { return Vec::<Cond>::new() };
        let mut out = Vec::new();
        for c in &crate::live::scope::scope_tracked(w, id).columns {
            let key = &c.condition.column;
            out.extend(c.condition.values.iter().chain(c.hidden.iter()).map(|v| (key.clone(), v.clone(), false)));
            out.extend(c.condition.custom.iter().chain(c.hidden_custom.iter()).map(|v| (key.clone(), v.clone(), true)));
        }
        out
    });
    let rf = crate::kit::row_focus::RowFocus::new(move || conds.get());
    let cond_rows = each(move || conds.get(), |c: &Cond| c.clone(), move |c: ReadSignal<Cond>, _| {
        let cond = c.get_untracked();
        let held = rf.hold(&cond);
        let (key, value, custom) = cond;
        let name = w.hl.columns().with_untracked(|cols| if key == "source" { "SOURCE".to_string() } else { cols.iter().find(|c| c.key == key).map_or_else(|| key.to_uppercase(), |c| c.name.clone()) });
        let label = if custom { format!("{name} contains {value}") } else { format!("{name}  {value}") };
        let (k, v) = (key.clone(), value.clone());
        let state = computed(move || {
            let hidden = id_of().is_some_and(|id| crate::live::scope::scope_tracked(w, id).columns.iter().any(|c| c.condition.column == k && if custom { &c.hidden_custom } else { &c.hidden }.contains(&v)));
            if hidden { ValueState::Hide } else { ValueState::Show }
        });
        let id = format!("scope-{key}-{value}");
        let flip = move || {
            let Some(id) = id_of() else { return };
            let (k, v) = (key.clone(), value.clone());
            crate::live::scope::change(w, id, move |s| if custom { s.cycle_custom(&k, &v) } else { s.cycle_value(&k, &v) }, |_| "Changed the Scope".to_string());
        };
        let words = mono(label.clone()).flex_1().truncate().text_color(move || crate::filter::panel::value_color(state.get()));
        checkbox(label, id)
            .checked(move || crate::filter::panel::value_mark(state.get()).0)
            .indicator(move || {
                let (_, color, mark) = crate::filter::panel::value_mark(state.get());
                (mark, color)
            })
            .held(held)
            .label(words)
            .on_change(move |_| flip())
            .hover_bg()
            .h(px(size::ROW_H))
            .pl(px(crate::filter::panel::NAME_X - sp::SM))
            .pr_2()
            .mx_1p5()
            .rounded_md()
    });
    let patterns = dynamic(move || {
        let Some(id) = id_of() else { return view() };
        let scope = crate::live::scope::scope_tracked(w, id);
        // The patterns Hide pattern put in the Scope (change `line-patterns`), each with a × that shows it again.
        let again = move |p: &log_core::pattern::template::Template| {
            let (p, text) = (p.clone(), p.text());
            crate::live::scope::change(w, id, move |s| { s.show_pattern_again(&p); }, move |_| format!("Showing again: {}", crate::live::scope::short(&text)));
        };
        view().child(crate::filter::panel::pattern_card("scope", "Show this pattern again", scope.patterns.clone(), again))
    });
    let rows = view().child(cond_rows).child(patterns);
    // "Drop them now" while lines held lie outside the Scope.
    let drop = dynamic(move || {
        let _ = w.file.get();
        let Some(id) = id_of() else { return view() };
        match crate::live::scope::chip(w, id).and_then(|c| c.drop) {
            Some(n) => link_btn(format!("Drop {} held outside now", crate::kit::grouped(n)), "scope-drop")
                .on_press(move || {
                    crate::live::scope::drop_outside(w, id);
                })
                .mx_1p5(),
            None => view(),
        }
    });
    let add = {
        let add = move || {
            let text = typed.get_untracked();
            if let Some(id) = id_of() {
                if !text.trim().is_empty() && crate::live::scope::hide_text(w, id, text.trim()) {
                    typed.set(String::new());
                }
            }
        };
        field_sm()
            .mx_3()
            .placeholder("Hide lines containing… (Enter)")
            .value(typed)
            .on_change(move |s: &str| typed.set(s.to_string()))
            .on_submit(move |_: &str| add())
            .test_id("scope-add-text")
    };
    // Saved Scopes: a button that opens the menu, and the name field that "Save current Scope…" and "Rename…" open.
    let naming = w.share.scope_naming();
    let saved_button = dynamic(move || {
        let Some(id) = id_of() else { return view() };
        let n = crate::live::scope::saved_list(w, id).len();
        row_btn()
            .h(px(size::ROW_H))
            .px_3()
            .gap_1p5()
            .label("Save the conditions under a name, and apply them in another Log Space of this format")
            .says_popup()
            .test_id("scope-saved")
            .on_press(move || saved_scopes_menu(w, id))
            .child(ui(if n == 0 { "Saved Scopes".to_string() } else { format!("Saved Scopes · {n}") }).text_xs().text_color(theme().primary))
            .child(icon(Lucide::ChevronDown, size::ICON_XS).text_color(theme().primary))
    });
    let name_field = dynamic(move || {
        let Some(target) = naming.get() else { return view() };
        let name = signal(match target {
            Some(sid) => log_core::saved_scope_store::with(|s| s.get(sid).map(|x| x.name.clone())).unwrap_or_default(),
            None => String::new(),
        });
        let submit = move || {
            let Some(id) = id_of() else { return };
            let text = name.get_untracked();
            let done = match target {
                Some(sid) => crate::live::scope::rename_saved(w, sid, &text),
                None => crate::live::scope::save_current(w, id, &text),
            };
            match done {
                Ok(()) => crate::view::share::name_scope(w, None),
                Err(e) => w.say(e.to_string()),
            }
        };
        view().child(field_sm()
            .mx_3()
            .mb_1p5()
            .border_color(theme().ring)
            .placeholder(if target.is_some() { "New name (Enter)" } else { "Name of the Saved Scope (Enter)" })
            .value(name)
            .on_change(move |s: &str| name.set(s.to_string()))
            .on_submit(move |_: &str| submit())
            .test_id("scope-name")
            )
    });
    // Each column of the Log Format with the values the lines kept have (most frequent first): a press steps one through Show → Hide → Off.
    let open_cols = signal(Vec::<String>::new());
    // Columns and rows are kept by key, without the counts, which every Live batch changes.
    let cols = computed(move || w.hl.columns().with(|cols| cols.iter().filter(|c| !c.overflow && !c.values.is_empty() && c.key != "source").map(|c| (c.key.clone(), c.name.clone())).collect::<Vec<_>>()));
    // The nsh-base `Accordion` (several open at once) holds which columns are open; `open_cols` stays the app's state.
    let columns = when(move || id_of().is_some(), move || accordion().mt_1p5().multiple(true).value(accordion_value(open_cols)).on_change(move |next: &Vec<SharedString>| open_cols.set(accordion_keys(next))).child(
        each(move || cols.get(), |c: &(String, String)| c.0.clone(), move |c: ReadSignal<(String, String)>, _| {
            let (key, name) = c.get_untracked();
            let island = view().mx_2p5().mt_1().rounded_md().border_1().border_color(theme().border).bg(theme().background).overflow_hidden().test_id(&format!("sisland-{key}"));
            let head = accordion_header().child(
                accordion_trigger()
                    .h(px(size::ROW_H))
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .pl_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(crate::kit::colors::fg_over(alpha::HOVER_OVERLAY)))
                    .accessibility_label(name.clone())
                    .test_id(&format!("scol-{key}"))
                    .child({
                        let k = key.clone();
                        dynamic(move || icon(if open_cols.with(|o| o.contains(&k)) { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground))
                    })
                    .child(mono(name).flex_1().truncate().text_color(theme().foreground)),
            );
            let is_open = { let k = key.clone(); move || open_cols.with(|o| o.contains(&k)) };
            let k_panel = key.clone();
            let panel = accordion_panel().child(when(is_open, move || {
                let (k_vals, key) = (k_panel.clone(), k_panel.clone());
                let values = computed(move || w.hl.columns().with(|cols| cols.iter().find(|c| c.key == k_vals).map(|c| c.values.iter().take(200).map(|(d, f, _)| (d.clone(), f.clone())).collect::<Vec<_>>()).unwrap_or_default()));
                let k_list = key.clone();
                // A value hidden leaves the list of a Static Log Space: focus then goes to the next one.
                let rf = crate::kit::row_focus::RowFocus::new(move || values.with(|v| v.iter().map(|v| v.1.clone()).collect()));
                let rows = each(move || values.get(), |v: &(String, String)| v.1.clone(), move |v: ReadSignal<(String, String)>, _| {
                    let ((display, folded), k, k2) = (v.get_untracked(), key.clone(), key.clone());
                    let (d, test_id, held) = (display.clone(), format!("sval-{k}-{folded}"), rf.hold(&folded));
                    let state = computed(move || id_of().and_then(|id| crate::live::scope::scope_tracked(w, id).column(&k2).map(|c| c.value_state(&folded))).unwrap_or(ValueState::Off));
                    crate::filter::panel::value_row(state, display, &test_id, Some(held), move || {
                        let Some(id) = id_of() else { return };
                        let (k, d) = (k.clone(), d.clone());
                        crate::live::scope::change(w, id, move |s| s.cycle_value(&k, &d), |_| "Changed the Scope".to_string());
                    })
                });
                scroll().max_h(px(crate::filter::panel::COLUMN_VALUES_MAX_H)).test_id(&format!("slist-{k_list}")).child(view().px_1p5().pb_1().child(rows))
            }));
            island.child(accordion_item().value(key).child(head).child(panel))
        }),
    ));
    view()
        .child(panel_head("Scope", summary, Some(view().flex_row().items_center().child(actions))))
        .child(note_line("which lines are kept", NoteTone::Muted).mx_3().mt_1())
        .child(hint)
        .child(add)
        .child(drop)
        .child(saved_button)
        .child(name_field)
        .child(rows)
        .child(columns)
}

/// The Saved Scopes menu of Log Space `id`: save the current Scope, then each one of the format with its own submenu.
fn saved_scopes_menu(w: Ws, id: u64) {
    use nsh_core::element::desktop::{MenuItem, popup_menu};
    let mut items = vec![MenuItem::new("Save current Scope…").on_select(move || crate::view::share::name_scope(w, Some(None)))];
    let list = crate::live::scope::saved_list(w, id);
    if !list.is_empty() {
        items.push(MenuItem::separator());
    }
    for (sid, name, star, now) in list {
        let label = format!("{name}{}{}", if star { "  ★" } else { "" }, if now { "  ✓" } else { "" });
        let sub = vec![
            MenuItem::new("Apply").on_select(move || {
                crate::live::scope::apply_saved(w, id, sid);
            }),
            MenuItem::new("Overwrite with the current Scope").on_select(move || {
                crate::live::scope::overwrite_saved(w, id, sid);
            }),
            MenuItem::new("Rename…").on_select(move || crate::view::share::name_scope(w, Some(Some(sid)))),
            MenuItem::new(if star { "Remove default" } else { "Make default" }).on_select(move || {
                crate::live::scope::set_default_saved(w, sid, !star);
            }),
            MenuItem::new("Delete").on_select(move || {
                crate::live::scope::delete_saved(w, sid);
            }),
        ];
        items.push(MenuItem::submenu(label, sub));
    }
    let _ = popup_menu(items);
}
