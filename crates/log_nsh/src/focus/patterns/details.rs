//! The values behind the wildcards of the chosen pattern.

use super::*;

// ----- the values behind a wildcard ------------------------------------------------------

/// Reads the values of the chosen pattern's wildcards from its lines (at most
/// 100 000 of the counted ones), in the background.
pub(super) fn open_values(w: Ws, tab: Tab, id: PatternId) {
    open_values_at(w, tab, id, None);
}

/// As `open_values`, from a `∅` chip: that wildcard's title is marked. The
/// values of a pattern already open are not read again.
pub(super) fn open_values_at(w: Ws, tab: Tab, id: PatternId, slot: Option<usize>) {
    let same = tab.values.with_untracked(|c| c.as_ref().is_some_and(|c| c.id == id && c.values.is_some()));
    if same {
        tab.values.update(|c| {
            if let Some(c) = c {
                c.slot = slot;
            }
        });
        return;
    }
    let (Some(sp), Some(m), Some(item)) = (w.file.get_untracked(), tab.model.get_untracked(), item_of(tab, id)) else { return };
    let Some(template) = m.table.read().template(id).cloned() else { return };
    let Some(walk) = walk_of(tab, id) else { return };
    tab.values.set(Some(ValuesView { id, text: item.text.clone(), template: template.clone(), values: None, slot }));
    let space = sp.space.clone();
    let of = walk.len();
    spawn(async move {
        let done = blocking(move || tally_values(&space, template, &walk, of)).await;
        let Ok(v) = done else { return };
        // Only if it is still the one asked for.
        if tab.values.with_untracked(|c| c.as_ref().is_some_and(|c| c.id == id)) {
            tab.values.update(|c| {
                if let Some(c) = c {
                    c.values = Some(Rc::new(v));
                }
            });
        }
    });
}

/// The values of `template`'s wildcards over the lines of `walk` (the pattern's counted lines), `of` of them.
pub(super) fn tally_values(space: &crate::spaces::timeline::Space, template: Template, walk: &Walk, of: usize) -> Values {
    let mut t = ValueTally::new(template);
    space.with_rows(|rows, _| {
        use log_core::rows::Rows;
        let mut pos = 0;
        while !t.is_full() {
            let Some(row) = walk.row_at(pos) else { break };
            pos += 1;
            if let Some(e) = rows.get(row) {
                t.add(e.payload());
            }
        }
    });
    t.finish(of)
}

pub(super) fn values_panel(w: Ws, tab: Tab) -> View {
    view().flex_none().child(dynamic(move || {
        let Some(v) = tab.values.get() else { return view() };
        let close = link_btn("Close", "patterns-values-close").on_press(move || tab.values.set(None));
        let head = view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .px_2()
            .h(px(size::ROW_H))
            .child(note_line("Values behind ∅", NoteTone::Muted))
            .child(mono(v.text.clone()).flex_1().min_w(px(0.0)).text_xs().text_color(theme().faint()))
            .child(close);
        let mut body = view().flex_col().px_2().pb_1p5().gap_1();
        match &v.values {
            None => body = body.child(note_line("Reading the lines…", NoteTone::Hint).test_id("patterns-values-reading")),
            Some(vals) => {
                if vals.slots.is_empty() {
                    body = body.child(note("This pattern has no ∅: every line says the same.", NoteTone::Hint));
                }
                for (n, slot) in vals.slots.iter().enumerate() {
                    let asked = v.slot == Some(n);
                    let mut col = view().flex_col().gap(px(1.0)).child(
                        ui(format!("∅ {}", n + 1))
                            .text_xs()
                            .text_color(if asked { theme().primary } else { theme().muted_foreground })
                            .test_id(&format!("patterns-values-slot-{n}")),
                    );
                    for (k, val) in slot.values.iter().enumerate() {
                        let text = val.text.clone();
                        // The pattern with this wildcard made constant: only for a whole-token wildcard.
                        let fixed = val.fix.clone().and_then(|f| v.template.fixed(n, f));
                        let menu_text = val.text.clone();
                        let shown_as = format!("{} = {}", v.text, val.text);
                        let pct = if slot.total == 0 { 0 } else { (val.count * 100 / slot.total) as i64 };
                        col = col.child(
                            pressable()
                                .flex_row()
                                .gap_1p5()
                                .label("Copy this value")
                                .test_id(&format!("patterns-value-{n}-{k}"))
                                .on_press(move || {
                                    let _ = set_clipboard_text(text.clone());
                                })
                                .on_context_menu(move |e: &ContextMenuEvent| {
                                    let (fixed, copy, label) = (fixed.clone(), menu_text.clone(), shown_as.clone());
                                    let mut items = Vec::new();
                                    if let Some(t) = fixed {
                                        let on = (tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t));
                                        let name = if on { "Stop focusing on this value" } else { "Focus on this value" };
                                        items.push(MenuItem::new(name).on_select(move || focus_on(w, tab, &t, &label, !on)));
                                    }
                                    items.push(MenuItem::new("Copy value").on_select(move || {
                                        let _ = set_clipboard_text(copy.clone());
                                    }));
                                    let _ = popup_menu_at(items, e.page_position);
                                })
                                .child(mono(val.text.clone()).text_xs())
                                .child(mono(format!("· {} · {}%", grouped(val.count), pct)).text_xs().text_color(theme().faint())),
                        );
                    }
                    if slot.more > 0 {
                        col = col.child(note_line(format!("+{} more values", grouped(slot.more)), NoteTone::Hint));
                    }
                    body = body.child(col);
                }
                if vals.read < vals.of {
                    body = body.child(
                        note_line(format!("from the first {} of {} lines", grouped(vals.read), grouped(vals.of)), NoteTone::Hint),
                    );
                }
            }
        }
        view().flex_none().h(px(200.0)).flex_col().border_t(px(1.0)).border_color(theme().line_soft()).test_id("patterns-values").child(head).child(scroll().flex_1().min_h(px(0.0)).child(body))  // token-ok: the height of the values list
    }))
}
