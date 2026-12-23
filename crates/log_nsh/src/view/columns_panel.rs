//! The Columns panel of the right dock: the Log Format the columns come from,
//! then one row per column (and per Detected Field) with its switch, its
//! width and, to reorder, a grip. TIMESTAMP and MESSAGE always show.
//! A Detected Field says one of its values, so it can be judged while off.

use crate::kit::*;
use crate::kit::tokens::AppTheme;
use crate::kit::Appearance;
use crate::kit::overlay::popover_at;
use crate::view::grid::{self, FLOOR};
use crate::ws::*;
use log_core::view_cols::ViewCol;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use nsh_core::prelude::*;

/// What the panel gets from folders above it.
pub(crate) struct Up {
    /// The Log Format the shown Log Space reads with (None: Auto-detect).
    pub format: fn(Ws) -> Option<String>,
    /// The menu of formats to read it with.
    pub choose_format: fn(Ws),
}

/// The most a width is set to from the panel.
const WIDEST: u64 = 2000;
/// How far one press of − or + goes.
const WIDTH_STEP: u64 = 10;
/// The width card.
const CARD_W: f32 = 200.0;

/// Payload of a row being dragged: its column's key.
#[derive(Clone)]
struct ColDrag(String);

/// What the rows share.
#[derive(Clone, Copy)]
struct Rows {
    w: Ws,
    /// The column whose width card is open.
    menu: Signal<Option<String>>,
    /// The row a drag is over, and whether it lands below it.
    over: Signal<Option<(&'static str, String, bool)>>,
}

pub(crate) fn columns_panel(w: Ws, up: Up, menu: Signal<Option<String>>) -> View {
    let rows = Rows { w, menu, over: signal(None) };
    let cols = w.vw.cols();
    let merged = computed(move || crate::view::actions::merged(w));
    let fmt = computed(move || crate::view::actions::fmt_fields(w));
    // What makes the rows: not the widths, which only the width buttons read.
    let shape = computed(move || cols.with(|c| (c.source, c.off.clone(), c.order.clone())));
    let head = dynamic(move || {
        // "Show all" while a column of the format, or SOURCE, is off.
        let hidden = cols.with(|c| c.hidden(&fmt.get(), merged.get())) > 0;
        let mut actions = view().flex_row().items_center().gap_1();
        if hidden {
            actions = actions.child(link_btn("Show all", "cols-show-all").name("Show every column of the Log Format").flush().on_press(move || crate::view::actions::show_all_columns(w)));
        }
        let actions = actions.child(link_btn("Auto-fit all", "cols-fit-all").name("Every column as wide as its longest value").flush().on_press(move || crate::view::columns::auto_fit_all(w)));
        view().child(panel_head(Panel::Columns.label(), "", Some(actions)))
    });
    let Up { format, choose_format } = up;
    let format_row = list_row("cols-format")
        .passive()
        .indent(sp::SM)
        .face()
        .child(ui("Log Format").text_xs().text_color(theme().faint()))
        .child(mono(move || SharedString::from(format(w).unwrap_or_else(|| "Auto-detect".to_string()))).flex_1().truncate().text_color(theme().foreground).test_id("cols-format-name"))
        .child(link_btn("Change…", "cols-format-change").name("Choose the Log Format this Log Space reads with").flush().on_press(move || choose_format(w)));
    // The columns of the Log Format the Log Space reads with (ADR-0022), in the user's order.
    let fixed = dynamic(move || {
        let _ = shape.get();
        let (c, fields, m) = (cols.get_untracked(), fmt.get(), merged.get());
        let listed = c.arranged(&fields, m);
        let mut list = view();
        for x in listed {
            list = list.child(match &x {
                ViewCol::Time => always(rows, "time", "TIMESTAMP", "col-time"),
                x => {
                    let key = x.key().to_string();
                    let on = if *x == ViewCol::Source { c.source } else { c.on(x.key()) };
                    let label = x.name();
                    let k = key.clone();
                    // Switched here, SOURCE no longer follows Settings' Source Column.
                    let sw = switch(label.clone(), format!("col-{key}")).checked(on).on_change(move |_| w.vw.flip_col(&k));
                    col_row(rows, "fixed", key, label, None, move || on, sw)
                }
            });
        }
        list.child(always(rows, "message", "MESSAGE", "col-message"))
    });
    view().child(head).child(format_row).child(view().mt_1().child(fixed)).child(detected(rows, fmt, shape))
}

/// TIMESTAMP or MESSAGE: no switch and no grip. MESSAGE takes the rest of the width.
fn always(rows: Rows, key: &str, label: &'static str, id: &'static str) -> View {
    let end = if key == "message" { view() } else { width_button(rows, key.to_string(), label.to_string()) };
    list_row(id)
        .inert()
        .indent(sp::SM)
        .face()
        .gap_1p5()
        .mx_1p5()
        .child(view().w(px(size::ICON_SM)).flex_none())
        .child(mono(label).flex_1().text_color(theme().foreground))
        .child(end)
        .child(ui("always shown").text_xs().text_color(theme().faint()))
}

/// A column that can be switched and moved: grip, name (and a sample), width, switch.
/// `part` is the group its drag stays in.
fn col_row(rows: Rows, part: &'static str, key: String, label: String, sample: Option<Memo<String>>, on: impl Fn() -> bool + Copy + 'static, sw: View) -> View {
    let Rows { w, menu: _, over } = rows;
    let mut name = view().flex_1().min_w(px(0.0)).child(mono(label.clone()).truncate().text_color(theme().foreground));
    if let Some(sample) = sample {
        name = name.child(mono(move || SharedString::from(sample.get())).truncate().text_xs().text_color(theme().faint()).test_id(&format!("col-sample-{key}")));
    }
    let grip = view()
        .flex_none()
        .cursor_pointer()
        .label("Drag to move the column")
        .test_id(&format!("col-grip-{key}"))
        .drag_value(DragValue::new(ColDrag(key.clone())))
        .drag_preview(drag_card(mono(label.clone())))
        .child(icon(Lucide::GripVertical, size::ICON_SM).text_color(theme().faint()));
    let (k_can, k_over, k_leave, k_drop, k_line) = (key.clone(), key.clone(), key.clone(), key.clone(), key.clone());
    let width = {
        let (key, label) = (key.clone(), label);
        dynamic(move || if on() { width_button(rows, key.clone(), label.clone()) } else { view() })
    };
    let group = move || crate::view::actions::column_group(crate::view::actions::shown_view(w), crate::view::actions::merged(w), part == "detected");
    list_row(format!("col-row-{key}"))
        .passive()
        .grows()
        .indent(sp::SM)
        .face()
        .relative()
        .gap_1p5()
        .mx_1p5()
        .can_drop(move |val: &DragValue| val.downcast_ref::<ColDrag>().is_some_and(|d| d.0 != k_can))
        .on_drag_over(move |ev: &DragEvent| {
            let Some(ColDrag(from)) = ev.value.downcast_ref::<ColDrag>() else { return };
            let g = group();
            let at = |k: &str| g.iter().position(|x| x == k);
            if let (Some(a), Some(b)) = (at(from), at(&k_over)) {
                let next = Some((part, k_over.clone(), a < b));
                if over.get_untracked() != next {
                    over.set(next);
                }
            }
        })
        .on_drag_leave(move |_: &DragEvent| {
            if over.get_untracked().is_some_and(|(_, k, _)| k == k_leave) {
                over.set(None);
            }
        })
        .on_drop(move |ev: &DragEvent| {
            over.set(None);
            let Some(ColDrag(from)) = ev.value.downcast_ref::<ColDrag>() else { return };
            if let Some(to) = group().iter().position(|x| *x == k_drop) {
                crate::view::actions::move_column_in(w, crate::view::actions::shown_view(w), from, to);
            }
        })
        .child(grip)
        .child(name)
        .child(width)
        .child(sw)
        .child({
            let k = k_line.clone();
            when(
                move || over.with(|o| o.as_ref().is_some_and(|(p, key, _)| *p == part && *key == k)),
                move || {
                    let below = over.get_untracked().is_some_and(|(_, _, b)| b);
                    drop_line(below).test_id(&format!("col-drop-{k_line}"))
                },
            )
        })
}

/// "Auto" or the width set by hand; a press opens the card that changes it.
fn width_button(rows: Rows, key: String, label: String) -> View {
    let Rows { w, menu, .. } = rows;
    let anchor = element_ref();
    let cols = w.vw.cols();
    let k = key.clone();
    let text = move || {
        let manual = cols.with(|c| c.manual(&k).is_some());
        let px = w.vw.widths().with(|wd| wd.of_key(&k));
        SharedString::from(if manual { format!("{} px", px.round() as i64) } else { "Auto".to_string() })
    };
    let (k_press, k_open) = (key.clone(), key.clone());
    let button = btn(text, format!("col-width-{key}"))
        .appearance(Appearance::Subtle)
        .size(BtnSize::Small)
        .on_press(move || {
            let next = (menu.get_untracked().as_deref() != Some(&k_press)).then(|| k_press.clone());
            menu.set(next);
        });
    view().flex_none().element_ref(&anchor).label(format!("Width of {label}")).child(button).child(view().absolute().child(when(
        move || menu.with(|m| m.as_deref() == Some(k_open.as_str())),
        move || popover_at(&anchor, Placement::Bottom, Align::End, sp::XS, move || menu.set(None), width_card(w, menu, key.clone(), label.clone())),
    )))
}

fn width_card(w: Ws, menu: Signal<Option<String>>, key: String, label: String) -> View {
    let (k_fit, k_narrow, k_value, k_set) = (key.clone(), key.clone(), key.clone(), key.clone());
    let fit = link_btn("Auto-fit", "col-width-fit").on_press(move || {
        crate::view::columns::auto_fit_one(w, &k_fit);
        menu.set(None);
    });
    let narrow = link_btn("Narrow to header", "col-width-narrow").on_press(move || {
        grid::narrow(w, &k_narrow);
        crate::view::columns::settled(w);
        menu.set(None);
    });
    let value = move || w.vw.widths().with(|wd| wd.of_key(&k_value).round() as u64);
    let spin = spin_button(format!("Width of {label}"), "col-width-px", value).step(WIDTH_STEP).range(FLOOR as u64..=WIDEST).on_change(move |v| {
        grid::set_width(w, &k_set, v as f32);
        crate::view::columns::settled(w);
    });
    popover_card(CARD_W)
        .test_id("col-width-card")
        .child(view().items_start().px_1p5().child(fit).child(narrow))
        .child(view().flex_row().items_center().gap_1p5().px_3().py_1().child(spin).child(ui("px").text_xs().text_color(theme().faint())))
}

/// The "Detected" part: the fields of the lines, each off at first; the field
/// most lines hold on top (no count shown), then the user's order.
fn detected(rows: Rows, fmt: Memo<Vec<String>>, shape: Memo<(bool, Vec<String>, Vec<String>)>) -> impl IntoElement {
    let Rows { w, .. } = rows;
    let hl = w.hl;
    // Only the names, in order: `columns` is set on every Live batch and its
    // counts move, but the list changes only when a field comes or the order does.
    let names = computed(move || {
        let fields = fmt.get();
        let mut keys = hl.columns().with(|v| crate::view::actions::detected_keys(v, &fields));
        let _ = shape.get();
        w.vw.cols().with_untracked(|c| c.arrange(&mut keys, |k| k.as_str()));
        keys
    });
    dynamic(move || {
        let keys = names.get();
        let mut v = view();
        if keys.is_empty() {
            return v;
        }
        v = v.child(cap("Detected").ml(px(crate::filter::panel::NAME_X)).mt_2().mb_0p5().test_id("cols-detected"));
        for key in keys {
            let (k_on, k_flip, k_sample) = (key.clone(), key.clone(), key.clone());
            let on = computed(move || w.vw.det_cols().with(|v| v.contains(&k_on)));
            // The value most lines hold; a field with too many to list says so.
            let sample = computed(move || {
                hl.columns().with(|v| match v.iter().find(|c| c.key == k_sample) {
                    Some(c) => c.values.first().map_or_else(|| if c.overflow { "many values".to_string() } else { String::new() }, |v| v.0.clone()),
                    None => String::new(),
                })
            });
            let sw = switch(key.clone(), format!("col-det-{key}")).checked(move || on.get()).on_change(move |_| w.vw.toggle_det_col(&k_flip));
            v = v.child(col_row(rows, "detected", key.clone(), key, Some(sample), move || on.get(), sw));
        }
        v
    })
}
