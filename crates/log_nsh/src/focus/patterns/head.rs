//! The head of the Patterns group: Find, the summary, Main View | Focus, New since.

use super::*;

// ----- the head --------------------------------------------------------------------------

/// The "Since…" menu: one-press choices that fill the New since field.
fn since_popup(w: Ws, tab: Tab, at: Point<Points>) {
    let Some(sp) = w.file.get_untracked() else { return };
    let live = crate::live::is_live(w, sp.id);
    let opened = tab.model.get_untracked().and_then(|m| m.opened_at);
    let last_break = (live && sp.part.is_none())
        .then(|| w.live.info().with_untracked(|m| m.get(&sp.id).and_then(|i| i.breaks.keys().next_back().copied())))
        .flatten()
        .and_then(|row| own_time(&sp.space, row, false));
    let current = w.selected.get_untracked().and_then(|row| own_time(&sp.space, row, true));
    let mut items = Vec::new();
    // Only a Live Log Space has a moment its tab started reading.
    if live {
        items.push(MenuItem::new("Since this tab was opened").disabled(opened.is_none()).on_select(move || tab.since.set(opened.map(full_time).unwrap_or_default())));
        items.push(MenuItem::new("Since the last Break").disabled(last_break.is_none()).on_select(move || tab.since.set(last_break.map(full_time).unwrap_or_default())));
    }
    items.push(MenuItem::new("Since the current line").disabled(current.is_none()).on_select(move || tab.since.set(current.map(full_time).unwrap_or_default())));
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Clear").disabled(tab.since.get_untracked().is_empty()).on_select(move || tab.since.set(String::new())));
    let _ = popup_menu_at(items, at);
}

pub(super) fn head(w: Ws, tab: Tab) -> View {
    let find = field()
        .sized(FieldSize::Small)
        .placeholder("Find in patterns")
        .label("Find in patterns: narrows this list only")
        .value(move || tab.find.get())
        .on_change(move |s: &str| tab.find.set(s.to_string()))
        .test_id("patterns-find")
        .flex_1()
        .min_w(px(0.0));
    let summary = mono(move || {
        let p = tab.progress.get();
        let s = tab.snap.get();
        let Some(s) = s else { return SharedString::from(if tab.model.get().is_some() { "counting…" } else { "" }) };
        let mut t = format!("{} in {}", plural(s.patterns, "pattern"), plural(s.total, "line"));
        if !p.done && p.error.is_none() && p.total > 0 {
            t += &format!(" · counting… {}%", (p.fraction() * 100.0) as u32);
        }
        if let Some(e) = &p.error {
            t += &format!(" · stopped: {e}");
        }
        if crate::live::is_paused(w) {
            t += " · paused";
        }
        SharedString::from(t)
    })
    .text_xs()
    .text_color(theme().muted_foreground)
    .test_id("patterns-summary");
    let over = segments("Count over", vec![segment(Over::Main, "Main View", "patterns-over-main"), segment(Over::Focus, "Focus", "patterns-over-focus")])
        .value(move || tab.over.get())
        .size(SegSize::Small)
        .on_change(move |o| set_over(w, tab, o))
        .flex_none();
    let notice = dynamic(move || {
        let s = tab.snap.get();
        let Some(s) = s else { return view() };
        let msg = if s.capped { Some(format!("Stopped at {} patterns: this log has too many distinct messages", grouped(MAX_PATTERNS))) } else { s.notice.map(str::to_string) };
        match msg {
            Some(m) => view().px_2().pb_1().child(note_line(m, NoteTone::Hint).test_id("patterns-notice")),
            None => view(),
        }
    });
    let since = field()
        .sized(FieldSize::Small)
        .error_when(move || !crate::filter::compute::time_ok(&tab.since.get()))
        .placeholder("New since — 10:05, -15m or a date")
        .label("New since: patterns first seen at or after this time are New")
        .value(move || tab.since.get())
        .on_change(move |s: &str| tab.since.set(s.to_string()))
        .test_id("patterns-since")
        .flex_1()
        .min_w(px(0.0));
    let since_menu = link_btn("Since…", "patterns-since-menu")
        .name("Choose a time to count New from")
        .on_press_at(move |at| since_popup(w, tab, at))
        .says_popup();
    let only_new = btn("Only new", "patterns-only-new")
        .appearance(Appearance::Subtle)
        .size(BtnSize::Small)
        .checked(move || tab.only_new.get())
        .on_press(move || tab.only_new.update(|o| *o = !*o));
    view()
        .flex_none()
        .flex_col()
        .child(view().flex_none().h(px(size::SMALL_BAR_H)).flex_row().items_center().gap_1p5().px_2().child(since).child(since_menu).child(only_new))
        .child(
            view()
                .flex_none()
                .h(px(size::TAB_BAR_H))
                .flex_row()
                .items_center()
                .gap_1p5()
                .px_2()
                .child(find)
                .child(over),
        )
        .child(view().flex_none().flex_row().items_center().px_2().pb_1().child(summary))
        .child(notice)
}
