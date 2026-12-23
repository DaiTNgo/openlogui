//! The right dock: full height beside the center and the status bar, one panel at a time (Filter / Highlights / Columns).

use log_core::view_cols::{Cols, ViewCol};
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::filter::values::{ListState, Press, value_list};
use std::rc::Rc;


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
                        .row(RowSize::Medium)
                        // The names line up with the Filter's column names.
                        .indent(crate::filter::panel::NAME_X - sp::SM)
                        // Switched here, SOURCE no longer follows Settings' Source Column.
                        .on_change(move |_| w.vw.flip_col(&k))
                        .mx_1p5()
                };
                let m = merged.get();
                // The columns of the Log Format the Log Space reads with, in its order (ADR-0022).
                let fields = fmt.get();
                let listed = Cols::listed(&fields, m);
                let fixed = |label: &'static str, note: &'static str, id: &'static str| {
                    list_row(id)
                        .inert()
                        .indent(crate::filter::panel::NAME_X - sp::SM)
                        .face()
                        .mx_1p5()
                        .child(mono(label).flex_1().text_color(theme().foreground))
                        .child(ui(note).text_xs().text_color(theme().faint()))
                };
                // "Show all" while a column of the format, or SOURCE, is off.
                let show_all = (c.hidden(&fields, m) > 0).then(|| {
                    link_btn("Show all", "cols-show-all")
                        .name("Show every column of the Log Format")
                        .flush()
                        .on_press(move || crate::view::actions::show_all_columns(w))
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
        let mut footer = small_toolbar(true).accessibility_label("Panels").test_id("right-dock-footer");
        for p in Panel::FOOTER {
            footer = footer.child(
                dock_btn(p.icon(), p.tip(), p.button_id(), move || panel.get() == p)
                    // A dot while the Filter has conditions on; and while a Highlight Template this Log Space left has
                    // changed and the Highlights panel does not show (no mark on the sidebar).
                    .badge_dot(if p == Panel::Highlights { "hl-changed-dot" } else { "filter-dot" }, move || match p {
                        Panel::Filter if fh.active(w) > 0 => Some(if fh.paused() { theme().ghost() } else { theme().primary }),
                        Panel::Highlights if panel.get() != Panel::Highlights && crate::highlight::panel::has_notice(w) => Some(theme().primary),
                        _ => None,
                    })
                    .on_press(move || panel.set(p)),
            );
        }
        let footer = footer.child(spacer()).child(
            dock_btn(Lucide::PanelRight, format!("Hide the right dock  {}", crate::kit::key_label("mod+alt+b")), "hide-right-dock", true)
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
        v = v.child(cap("Detected").ml(px(crate::filter::panel::NAME_X - sp::SM)).mt_2().mb_0p5().test_id("cols-detected"));
        for key in keys {
            let k2 = key.clone();
            let on = move || w.vw.det_cols().with(|v| v.contains(&k2));
            let k3 = key.clone();
            v = v.child(
                switch(key.clone(), format!("col-det-{key}"))
                    .checked(on)
                    .label(mono(key.clone()).flex_1().text_color(theme().foreground))
                    .label_position(LabelPosition::Before)
                    .row(RowSize::Medium)
                    // The names line up with the Filter's column names.
                    .indent(crate::filter::panel::NAME_X - sp::SM)
                    .on_change(move |_| {
                        w.vw.toggle_det_col(&k3);
                    })
                    .mx_1p5(),
            );
        }
        v
    })
}



/// The Scope panel: which lines are kept. The hint of what a change does to this Log
/// Space's sources, "Show all lines", "Clear all" and, while lines held lie
/// outside it, the notice of what it dropped and holds outside, the patterns it hides and a list of values per
/// column. Conditions are also set from a cell's Line Menu, the Selection Menu,
/// the Sources ticks, or the text box here.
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
        // Only where lines outside the Scope are lost for good (ADR-0040): no words, no line.
        if text.is_empty() {
            return view();
        }
        view().child(note(text, NoteTone::Hint).mx_3().my_1p5().test_id("scope-hint"))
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
    // What the Scope did to the lines read, and "Drop N lines" while some held lie outside it. A memo: every Live
    // batch sets `w.file`, and the button must not be built again while the counts stay.
    let counts = computed(move || {
        let _ = w.file.get();
        let _ = w.spaces.get();
        let id = id_of()?;
        let c = crate::live::scope::chip(w, id)?;
        Some((id, c.dropped, c.outside))
    });
    let notice = dynamic(move || {
        let Some((id, dropped, outside)) = counts.get() else { return view() };
        let Some(text) = crate::live::scope::notice(dropped, outside) else { return view() };
        let mut actions = Vec::new();
        if outside > 0 {
            actions.push(view().child(
                btn(format!("Drop {}", crate::live::scope::counted(outside)), "scope-drop")
                    .size(BtnSize::Small)
                    .on_press(move || {
                        crate::live::scope::drop_outside(w, id);
                    }),
            ));
        }
        view().child(message_bar(MessageIntent::Info, text, "scope-notice", actions).mx_3().mb_1p5())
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
        field()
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
        list_row("scope-saved")
            .on_press(move || saved_scopes_menu(w, id))
            .label("Save the conditions under a name, and apply them in another Log Space of this format")
            .says_popup()
            .child(ui(if n == 0 { "Saved Scopes".to_string() } else { format!("Saved Scopes · {n}") }).text_color(theme().primary))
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
        view().child(field()
            .words()
            .auto_focus(true)
            .mx_3()
            .mb_1p5()
            .placeholder(if target.is_some() { "New name (Enter)" } else { "Name of the Saved Scope (Enter)" })
            .value(name)
            .on_change(move |s: &str| name.set(s.to_string()))
            .on_submit(move |_: &str| submit())
            .test_id("scope-name")
            )
    });
    // A card for each column of the Log Format with values among the lines kept, and for each column the Scope has
    // a condition on (its values may all be hidden, so none is detected): the same list as the Filter's
    // (`filter/values.rs`). SOURCE is ticked in Sources.
    let open_cols = signal(Vec::<String>::new());
    let finds = signal(Vec::<(String, String)>::new());
    // Another Log Space shows: the cards fold and what was typed goes, as in the Filter panel.
    effect(move || {
        w.shown_key.get();
        open_cols.set(Vec::new());
        finds.set(Vec::new());
    });
    // Columns are kept by key and name, without the counts, which every Live batch changes.
    let cols = computed(move || {
        use log_core::highlight::MESSAGE_COLUMN;
        use log_core::scope::SOURCE_COLUMN;
        let Some((id, _)) = w.shown_key.get() else { return Vec::<(String, String)>::new() };
        let scope = crate::live::scope::scope_tracked(w, id);
        let set = |key: &str| scope.column(key).is_some_and(|c| c.is_active());
        w.hl.columns().with(|cols| {
            let mut out: Vec<(String, String)> = cols
                .iter()
                .filter(|c| c.key != SOURCE_COLUMN && c.key != MESSAGE_COLUMN && (!c.overflow && !c.values.is_empty() || set(&c.key)))
                .map(|c| (c.key.clone(), c.name.clone()))
                .collect();
            // A condition on a column the Log Format does not have (any more).
            for c in scope.columns.iter().filter(|c| c.is_active()) {
                let key = &c.condition.column;
                if key != SOURCE_COLUMN && key != MESSAGE_COLUMN && !cols.iter().any(|x| x.key == *key) {
                    out.push((key.clone(), key.to_uppercase()));
                }
            }
            // Message lists no values: its card is there while the Scope has a text for it.
            if set(MESSAGE_COLUMN) {
                out.push((MESSAGE_COLUMN.to_string(), "Message".to_string()));
            }
            out
        })
    });
    // One card per column; `open_cols` is the list of the open ones.
    let columns = view().child(each(move || cols.get(), |c: &(String, String)| c.clone(), move |c: ReadSignal<(String, String)>, _| {
        let (key, name) = c.get_untracked();
        let (card_id, head_id) = (format!("sisland-{key}"), format!("scol-{key}"));
        let k_body = key.clone();
        accordion_card(key, move || name.clone(), open_cols)
            .ids(card_id, head_id)
            .body(move || scope_values(w, k_body.clone(), finds))
            .mx_2p5()
            .mt_1p5()
    }));
    view()
        .child(crate::kit::panel_head_hinted("Scope", "Which lines are kept, in every view. The Filter only narrows the Focus below.", "scope-head", summary, Some(view().flex_row().items_center().child(actions))))
        .child(notice)
        .child(hint)
        .child(add)
        .child(saved_button)
        .child(name_field)
        .child(patterns)
        .child(columns)
}

/// The value list of column `key`, over the Scope of the Log Space shown; `finds` keeps what is typed in each.
fn scope_values(w: Ws, key: String, finds: Signal<Vec<(String, String)>>) -> View {
    let (k_read, k_find, k_press) = (key.clone(), key.clone(), key.clone());
    let state = ListState {
        prefix: "s",
        keep_gone: true,
        column: Rc::new(move || w.shown_key.get().and_then(|(id, _)| crate::live::scope::scope_tracked(w, id).column(&k_read).cloned())),
        find: finds.with_untracked(|v| v.iter().find(|(k, _)| *k == key).map(|(_, q)| q.clone()).unwrap_or_default()),
        on_find: Rc::new(move |s: &str| {
            finds.update(|v| {
                v.retain(|(k, _)| *k != k_find);
                v.push((k_find.clone(), s.to_string()));
            })
        }),
        press: Rc::new(move |p: Press| {
            let Some((id, _)) = crate::spaces::show::view_key(w) else { return };
            let k = k_press.clone();
            crate::live::scope::change(
                w,
                id,
                move |s| match p {
                    Press::Value(v) => s.cycle_value(&k, &v),
                    Press::Custom(t) => s.cycle_custom(&k, &t),
                    Press::Add(t) => {
                        s.add_custom(&k, &t);
                    }
                },
                |_| "Changed the Scope".to_string(),
            );
        }),
    };
    value_list(w, key, state)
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
