//! The card over a `∅` chip of the list (ticket patterns-ux/05): the wildcard's name and its most
//! frequent values. Also the values kept of the last patterns read, which the details use too.
//!
//! The chip's tooltip is inside the row's: NSH shows only the innermost, so never both. The card is
//! shown by the tooltip itself (the pointer resting on the chip) or by the keyboard's focus, which
//! shows no tooltip on macOS by itself; its lines are read only then.

use super::*;
use log_core::pattern::slots::{ValueKind, slot_names};
use nsh_base::TooltipEvent;
use nsh_core::platform::InputModality;
use std::rc::Weak;
use std::sync::atomic::{AtomicBool, Ordering};

/// Patterns whose values are kept, at most.
const KEPT_PATTERNS: usize = 4;
/// Values the card lists for a varied wildcard.
const SHOWN: usize = 3;

/// The values read for one pattern, and what they were read from.
struct Kept {
    /// The recount whose counted lines were read.
    lines: Weak<Snapshot>,
    id: PatternId,
    template: Template,
    values: Values,
}

thread_local! {
    /// Oldest first.
    static CACHE: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

/// The lines counted now, to say later what was read.
pub(super) fn counted_now(tab: Tab) -> Option<Weak<Snapshot>> {
    tab.snap.with_untracked(|s| s.as_ref().map(|s| Rc::downgrade(&s.0)))
}

/// The values of `id` as `template` has its wildcards, if they were read from the lines counted now.
/// Those read from other lines are dropped.
pub(super) fn cached(tab: Tab, id: PatternId, template: &Template) -> Option<Values> {
    let now = counted_now(tab)?;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.retain(|k| k.lines.ptr_eq(&now));
        c.iter().find(|k| k.id == id && k.template == *template).map(|k| k.values.clone())
    })
}

/// Keeps `values`, read from `lines`; nothing when other lines are counted by now.
pub(super) fn keep(tab: Tab, lines: Weak<Snapshot>, id: PatternId, template: &Template, values: &Values) {
    if !counted_now(tab).is_some_and(|now| now.ptr_eq(&lines)) {
        return;
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.retain(|k| k.lines.ptr_eq(&lines) && !(k.id == id && k.template == *template));
        if c.len() >= KEPT_PATTERNS {
            c.remove(0);
        }
        c.push(Kept { lines, id, template: template.clone(), values: values.clone() });
    });
}

/// Reads the values of `id` in the background into `got`. Setting the flag returned stops it. It is
/// not the details' reading: neither stops the other.
fn read(w: Ws, tab: Tab, id: PatternId, template: Template, got: Signal<Option<Values>>) -> Option<Arc<AtomicBool>> {
    let (Some(sp), Some(walk), Some(lines)) = (w.file.get_untracked(), walk_of(tab, id), counted_now(tab)) else { return None };
    let of = walk.len();
    let stop = Arc::new(AtomicBool::new(false));
    let space = sp.space.clone();
    let stopped = stop.clone();
    spawn(async move {
        let (t, flag) = (template.clone(), stopped.clone());
        let Ok(values) = blocking(move || tally_values(&space, t, &walk, of, Some(flag))).await else { return };
        if !stopped.load(Ordering::Relaxed) {
            keep(tab, lines, id, &template, &values);
            got.set(Some(values));
        }
    });
    Some(stop)
}

/// `chip`, the `k`-th wildcard of `id` in the list, with its card. "Other messages" has none.
pub(super) fn with_card(w: Ws, tab: Tab, id: PatternId, k: usize, chip: View) -> View {
    if id.is_other() {
        return chip;
    }
    let open = signal(false);
    let focused = signal(false);
    // The pattern's template when the card opened, and the values once read. Neither is taken back
    // while the card is open, so a Live recount does not restart it.
    let shape: Signal<Option<Template>> = signal(None);
    let got: Signal<Option<Values>> = signal(None);
    // `open` for the cleanup, which may run after the signals are gone.
    let up = Rc::new(Cell::new(false));
    let stop: Rc<RefCell<Option<Arc<AtomicBool>>>> = Rc::new(RefCell::new(None));
    let show: Rc<dyn Fn()> = {
        let (up, stop) = (up.clone(), stop.clone());
        Rc::new(move || {
            if up.get() {
                return;
            }
            let Some(t) = tab.model.get_untracked().and_then(|m| m.table.read().template(id).cloned()) else { return };
            if k >= t.slots().len() {
                return;
            }
            up.set(true);
            let kept = cached(tab, id, &t);
            let unread = kept.is_none();
            got.set(kept);
            shape.set(Some(t.clone()));
            // Holds the row as it is: drawn again, it would take the chip and its card away.
            tab.peek.set(Some(id));
            open.set(true);
            if unread {
                *stop.borrow_mut() = read(w, tab, id, t, got);
            }
        })
    };
    let hide: Rc<dyn Fn()> = {
        let (up, stop) = (up.clone(), stop.clone());
        Rc::new(move || {
            if let Some(s) = stop.borrow_mut().take() {
                s.store(true, Ordering::Relaxed);
            }
            if up.replace(false) {
                open.set(false);
                if tab.peek.get_untracked() == Some(id) {
                    tab.peek.set(None);
                }
            }
        })
    };
    cleanup(move || {
        if let Some(s) = stop.borrow_mut().take() {
            s.store(true, Ordering::Relaxed);
        }
        if up.replace(false) && tab.peek.get_untracked() == Some(id) {
            tab.peek.set(None);
        }
    });
    let content = view().child(dynamic(move || match (open.get(), shape.get()) {
        (true, Some(t)) => card(&t, k, got.get()),
        _ => view(),
    }));
    let (asked_show, asked_hide) = (show.clone(), hide.clone());
    let tip = crate::kit::overlay::peek_bubble()
        .open(move || Some(open.get()))
        .on_open_change(move |e: &TooltipEvent| {
            if let TooltipEvent::OpenChange(next, _) = e {
                if *next { asked_show() } else { asked_hide() }
            }
        })
        .child(content);
    let (on_blur, on_escape) = (hide.clone(), hide);
    chip.tooltip(tip)
        .focusable(true)
        .role(AccessibilityRole::Button)
        .focus_visible(|s| s.bg(theme().primary_soft()))
        .on_focus(move || {
            focused.set(true);
            if input_modality() == Some(InputModality::Keyboard) {
                show();
            }
        })
        .on_blur(move || {
            focused.set(false);
            on_blur();
        })
        // Esc is the card's only while the keyboard is on its chip.
        .child(when(move || focused.get() && open.get(), move || {
            let close = on_escape.clone();
            let o = KeyOptions { for_focus: true, ..KeyOptions::default() };
            on_key_with("escape", o, move |_| close());
            view()
        }))
}

/// The card: the name, then what the values are.
fn card(template: &Template, k: usize, values: Option<Values>) -> View {
    let ink = theme().background;
    let name = slot_names(template).get(k).cloned().unwrap_or_default();
    let said = move |t: String| ui(t).text_color(ink);
    let value = move |t: String| mono(t).whitespace_normal().min_w(px(0.0)).text_xs().text_color(ink);
    let body = view()
        .flex_col()
        .gap_0p5()
        .test_id("patterns-peek")
        .child(ui(name).whitespace_normal().font_weight(FontWeight::SEMIBOLD).text_color(ink));
    let Some(values) = values else {
        return body.child(said("Reading…".to_string()).test_id("patterns-peek-reading"));
    };
    let Some(slot) = values.slots.get(k).filter(|s| s.total > 0) else {
        return body.child(said("no value read".to_string()));
    };
    let mut body = match slot.kind {
        ValueKind::Same => body.child(view().flex_row().items_center().gap_1p5().child(said("always".to_string())).child(value(slot.first.clone()))),
        ValueKind::Different => body.child(said("different on every line".to_string())),
        ValueKind::Varied => {
            let mut body = body;
            for v in slot.values.iter().take(SHOWN) {
                body = body.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(value(v.text.clone()).flex_1())
                        .child(mono(share(v.count, slot.total)).text_xs().text_color(ink)),
                );
            }
            let more = slot.distinct.saturating_sub(slot.values.len().min(SHOWN));
            if more > 0 {
                body = body.child(said(format!("+{} more", grouped(more))));
            }
            body
        }
    };
    if values.read < values.of {
        body = body.child(said(format!("from the first {} lines", grouped(values.read))));
    }
    body
}
