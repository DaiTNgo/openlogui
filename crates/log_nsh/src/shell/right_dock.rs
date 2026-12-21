//! The right dock: full height beside the center and the status bar, one panel at a time (Filter / Highlights / Columns).

use log_core::view_cols::{Cols, ViewCol};
use nsh_base::{accordion, accordion_header, accordion_item, accordion_panel, accordion_trigger, theme};
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use log_core::filter::ValueState;
use nsh_core::element::input;


/// A dock footer's button: wider than tall, as in the left dock's footer.
const FOOT_BTN_W: f32 = 26.0;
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
    let Ws { side, panel, cols, filter: fh, .. } = w;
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
                    let flip = press_of(move || cols.update(|c| c.flip(&k)));
                    row_btn()
                        .h(px(size::ROW_H))
                        .gap_2()
                        .pl(px(crate::filter::panel::NAME_X - sp::SM))
                        .pr_2()
                        .mx_1p5()
                        .rounded_md()
                        .test_id(&format!("col-{key}"))
                        // Switched here, SOURCE no longer follows Settings' Source Column.
                        .on_press(run_of(&flip))
                        .child(mono(label.clone()).flex_1().text_color(theme().foreground))
                        .child(switch_in_row(on, label, &flip))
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
                    pressable()
                        .h(px(size::BTN_SM))
                        .px_2()
                        .rounded_md()
                        .items_center()
                        .justify_center()
                        .label("Show every column of the Log Format")
                        .test_id("cols-show-all")
                        .on_press(move || crate::view::actions::show_all_columns(w))
                        .child(ui("Show all").text_xs().text_color(theme().primary))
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
            let on = move || panel.get() == p;
            footer = footer.child(
                box_btn(FOOT_BTN_W, size::BTN_SM).rounded_md()
                    .label(p.tip())
                    .test_id(p.button_id())
                    .on_press(move || panel.set(p))
                    .relative()
                    .child(icon(p.icon(), size::ICON).text_color(move || if on() { theme().primary } else { theme().muted_foreground }))
                    // A dot while the Filter has conditions on.
                    .child(when(move || p == Panel::Filter && fh.active(w) > 0, move || view().absolute().top_0p5().right_1().child(dynamic(move || dot(if fh.paused() { theme().ghost() } else { theme().primary }, ON_DOT)))))
                    // A dot while a Highlight Template this Log Space left has changed and the Highlights panel does not show (no mark on the sidebar).
                    .child(when(move || p == Panel::Highlights && panel.get() != Panel::Highlights && crate::highlight::panel::has_notice(w), move || view().absolute().top_0p5().right_1().test_id("hl-changed-dot").child(dot(theme().primary, ON_DOT)))),
            );
        }
        let footer = footer.child(spacer()).child(
            box_btn(FOOT_BTN_W, size::BTN_SM).rounded_md()
                .label(format!("Hide the right dock  {}", crate::kit::key_label("mod+alt+b")))
                .test_id("hide-right-dock")
                .on_press(move || side.set(false))
                .child(icon(Lucide::PanelRight, size::ICON).text_color(theme().primary)),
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
            let on = move || w.det_cols.with(|v| v.contains(&k2));
            let k3 = key.clone();
            let flip = press_of(move || {
                let mut v = w.det_cols.get_untracked();
                match v.iter().position(|x| *x == k3) {
                    Some(i) => {
                        v.remove(i);
                    }
                    None => v.push(k3.clone()),
                }
                w.det_cols.set(v);
            });
            let name = key.clone();
            v = v.child(
                row_btn()
                    .h(px(size::ROW_H))
                    .gap_2()
                    .pl(px(crate::filter::panel::NAME_X - sp::SM))
                    .pr_2()
                    .mx_1p5()
                    .rounded_md()
                    .test_id(&format!("col-det-{key}"))
                    .on_press(run_of(&flip))
                    .child(mono(key.clone()).flex_1().text_color(theme().foreground))
                    .child(dynamic(move || switch_in_row(on(), name.clone(), &flip))),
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
            row = row.child(accent_link("Show all lines", "scope-show-all".to_string(), move || {
                crate::live::scope::show_all_lines(w, id);
            }));
        }
        if !scope.is_empty() {
            row = row.child(accent_link("Clear all", "scope-clear-all".to_string(), move || {
                crate::live::scope::clear_all(w, id);
            }));
        }
        row
    });
    let hint = dynamic(move || {
        let text = id_of().map(|id| crate::live::scope::hint(w, id)).unwrap_or_default();
        ui(text).mx_3().my_1p5().text_xs().text_color(theme().faint()).test_id("scope-hint")
    });
    // The conditions, one row each: its checkbox steps Show → Hide → Off, the text says which column and value.
    let rows = dynamic(move || {
        let Some(id) = id_of() else { return view() };
        let scope = crate::live::scope::scope_tracked(w, id);
        let cols = w.hl.columns().get();
        let name_of = |key: &str| if key == "source" { "SOURCE".to_string() } else { cols.iter().find(|c| c.key == key).map_or_else(|| key.to_uppercase(), |c| c.name.clone()) };
        let mut list = view();
        for c in &scope.columns {
            let key = c.condition.column.clone();
            let name = name_of(&key);
            let items = c.condition.values.iter().map(|v| (v.clone(), ValueState::Show, false))
                .chain(c.hidden.iter().map(|v| (v.clone(), ValueState::Hide, false)))
                .chain(c.condition.custom.iter().map(|v| (v.clone(), ValueState::Show, true)))
                .chain(c.hidden_custom.iter().map(|v| (v.clone(), ValueState::Hide, true)));
            for (value, state, custom) in items {
                let k = key.clone();
                let v = value.clone();
                let label = if custom { format!("{name} contains {value}") } else { format!("{name}  {value}") };
                let flip = press_of(move || {
                    let (k, v) = (k.clone(), v.clone());
                    crate::live::scope::change(w, id, move |s| if custom { s.cycle_custom(&k, &v) } else { s.cycle_value(&k, &v) }, |_| "Changed the Scope".to_string());
                });
                list = list.child(
                    row_btn()
                        .h(px(size::ROW_H))
                        .gap_2()
                        .pl(px(crate::filter::panel::NAME_X - sp::SM))
                        .pr_2()
                        .mx_1p5()
                        .rounded_md()
                        .test_id(&format!("scope-{key}-{value}"))
                        .on_press(run_of(&flip))
                        .child(crate::filter::panel::value_checkbox(state, label.clone(), &flip))
                        .child(mono(label).flex_1().truncate().text_color(crate::filter::panel::value_color(state))),
                );
            }
        }
        // The patterns Hide pattern put in the Scope (change `line-patterns`), each with a × that shows it again.
        let again = move |p: &log_core::pattern::template::Template| {
            let (p, text) = (p.clone(), p.text());
            crate::live::scope::change(w, id, move |s| { s.show_pattern_again(&p); }, move |_| format!("Showing again: {}", crate::live::scope::short(&text)));
        };
        list.child(crate::filter::panel::pattern_card("scope", "Show this pattern again", scope.patterns.clone(), again))
    });
    // "Drop them now" while lines held lie outside the Scope.
    let drop = dynamic(move || {
        let _ = w.file.get();
        let Some(id) = id_of() else { return view() };
        match crate::live::scope::chip(w, id).and_then(|c| c.drop) {
            Some(n) => accent_link(format!("Drop {} held outside now", crate::kit::grouped(n)), "scope-drop".to_string(), move || {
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
        input()
            .h(px(size::BTN_SM))
            .mx_3()
            .px_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme().border)
            .bg(theme().background)
            .font_family(crate::kit::mono_family())
            .text_xs()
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
        view().child(input()
            .h(px(size::BTN_SM))
            .mx_3()
            .mb_1p5()
            .px_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme().ring)
            .bg(theme().background)
            .font_family(crate::kit::mono_family())
            .text_xs()
            .placeholder(if target.is_some() { "New name (Enter)" } else { "Name of the Saved Scope (Enter)" })
            .value(name)
            .on_change(move |s: &str| name.set(s.to_string()))
            .on_submit(move |_: &str| submit())
            .test_id("scope-name")
            )
    });
    // Each column of the Log Format with the values the lines kept have (most frequent first): a press steps one through Show → Hide → Off.
    let open_cols = signal(Vec::<String>::new());
    let columns = dynamic(move || {
        let Some(id) = id_of() else { return view() };
        let cols = w.hl.columns().get();
        let scope = crate::live::scope::scope_tracked(w, id);
        // The nsh-base `Accordion` (several open at once) holds which columns are open; `open_cols` stays the app's state.
        let mut list = accordion().mt_1p5().multiple(true).value(accordion_value(open_cols)).on_change(move |next: &Vec<SharedString>| open_cols.set(accordion_keys(next)));
        for c in cols.into_iter().filter(|c| !c.overflow && !c.values.is_empty() && c.key != "source") {
            let key = c.key.clone();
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
                    .accessibility_label(c.name.clone())
                    .test_id(&format!("scol-{key}"))
                    .child({
                        let k = key.clone();
                        dynamic(move || icon(if open_cols.with(|o| o.contains(&k)) { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground))
                    })
                    .child(mono(c.name.clone()).flex_1().truncate().text_color(theme().foreground)),
            );
            let is_open = { let k = key.clone(); move || open_cols.with(|o| o.contains(&k)) };
            let panel = accordion_panel().child(when(is_open, {
                let (c, key, scope) = (c.clone(), key.clone(), scope.clone());
                move || untracked(|| {
                let mut values = scroll().max_h(px(crate::filter::panel::COLUMN_VALUES_MAX_H)).test_id(&format!("slist-{key}"));
                let mut inner = view().px_1p5().pb_1();
                for (display, folded, _) in c.values.iter().take(200) {
                    let state = scope.column(&key).map_or(ValueState::Off, |cf| cf.value_state(folded));
                    let (k, d) = (key.clone(), display.clone());
                    let flip = press_of(move || {
                        let (k, d) = (k.clone(), d.clone());
                        crate::live::scope::change(w, id, move |s| s.cycle_value(&k, &d), |_| "Changed the Scope".to_string());
                    });
                    inner = inner.child(
                        row_btn()
                            .h(px(size::BTN_SM))
                            .gap_1p5()
                            .px_1()
                            .rounded_md()
                            .test_id(&format!("sval-{key}-{folded}"))
                            .on_press(run_of(&flip))
                            .child(crate::filter::panel::value_checkbox(state, display.clone(), &flip))
                            .child(mono(display.clone()).flex_1().truncate().text_color(crate::filter::panel::value_color(state))),
                    );
                }
                values = values.child(inner);
                values
                })
            }));
            list = list.child(island.child(accordion_item().value(key.clone()).child(head).child(panel)));
        }
        view().child(list)
    });
    view()
        .child(panel_head("Scope", summary, Some(view().flex_row().items_center().child(actions))))
        .child(ui("which lines are kept").mx_3().mt_1().text_xs().text_color(theme().muted_foreground))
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
