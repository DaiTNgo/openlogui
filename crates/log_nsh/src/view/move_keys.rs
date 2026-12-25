//! The keys that move the current line of the Main View and bring it into sight: ↑↓ (Fixed
//! Keys), Page Up / Down and First / Last Line (Commands of the Keymap, ADR 0053).

use crate::view::grid::ListKind;
use crate::ws::*;
use log_core::keymap::Command;
use nsh_core::keymap::When;
use nsh_core::prelude::*;

/// Where a key takes the current line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    First,
    Last,
}

/// The rows of a page before the list is laid out.
const PAGE_ROWS: usize = 12;

/// The place a `step` goes to among the `len` places of a list, from the current line's place
/// `at`; `sight` is the first and last place the list shows. A page is the rows it shows, less
/// one. With no current line, going down takes the first place in sight and going up the last.
fn target(step: Step, at: Option<usize>, sight: Option<(usize, usize)>, len: usize) -> Option<usize> {
    let end = len.checked_sub(1)?;
    let page = sight.map_or(PAGE_ROWS, |(first, last)| last.saturating_sub(first).max(1));
    Some(match (step, at) {
        (Step::First, _) => 0,
        (Step::Last, _) => end,
        (Step::LineDown | Step::PageDown, None) => sight.map_or(0, |s| s.0),
        (Step::LineUp | Step::PageUp, None) => sight.map_or(end, |s| s.1),
        (Step::LineUp, Some(n)) => n.saturating_sub(1),
        (Step::LineDown, Some(n)) => n.saturating_add(1),
        (Step::PageUp, Some(n)) => n.saturating_sub(page),
        (Step::PageDown, Some(n)) => n.saturating_add(page),
    }
    .min(end))
}

/// Scrolls `list` as little as brings place `at` into sight. The rows at the edges of `sight`
/// may show in part only: those are brought whole to their edge.
fn reveal(list: ElementRef, sight: Option<(usize, usize)>, at: usize) {
    match sight {
        // The very top, with what stands above the first row.
        _ if at == 0 => list.scroll_to_offset(px(0.0), false),
        Some((first, last)) if at > first && at < last => {}
        Some((first, _)) if at <= first => list.scroll_to_index(at as u32, percentage(0.0), px(0.0), false),
        _ => list.scroll_to_index(at as u32, percentage(1.0), px(0.0), false),
    }
}

/// Moves the current line of the Main View by `step`, as a click on that line does (the lines
/// selected in the gutter stay). Going up leaves a Live Log Space's end; Last Line follows it.
pub(crate) fn move_line(w: Ws, step: Step) {
    let kind = ListKind::Main;
    let len = untracked(|| kind.count(w));
    let sight = w.live.view_rows();
    let Some(n) = target(step, w.selected.get_untracked(), sight, len) else { return };
    w.marks.line_note_gone();
    if matches!(step, Step::LineUp | Step::PageUp | Step::First) && n + 1 < len {
        crate::live::leave_end(w);
    }
    kind.press(w, n);
    if step == Step::Last {
        crate::live::follow_end(w);
    } else {
        reveal(w.list, sight, n);
    }
}

/// Whether the Main View may take a key: nothing is in front of it, and the Focus Tab's lines
/// do not have the keys.
fn has_keys(w: Ws) -> bool {
    !w.palette.open().get_untracked()
        && !w.pk.open().get_untracked()
        && w.dev.adding().with_untracked(Option::is_none)
        && !(w.focus_open.get_untracked() && w.fp.keys_here().get_untracked())
        && w.file.with_untracked(Option::is_some)
}

/// Binds the keys, while no page is in front of the log. They do nothing while a text field or
/// a Log Terminal has the cursor. Bound early, so a list or menu that binds the same key when
/// it gets the keys is the newer binding and keeps it.
pub(crate) fn line_keys(w: Ws) -> impl IntoElement {
    let on_page = computed(move || w.page.get().is_some());
    dynamic(move || {
        // Held: the Keymap page hears the next key.
        if on_page.get() || w.palette.held().get() {
            return view();
        }
        let mut keys = vec![("up".to_string(), Step::LineUp), ("down".to_string(), Step::LineDown)];
        w.palette.keymap().with(|km| {
            for (command, step) in [(Command::PageUp, Step::PageUp), (Command::PageDown, Step::PageDown), (Command::FirstLine, Step::First), (Command::LastLine, Step::Last)] {
                keys.extend(km.shortcuts(command).iter().map(|s| (crate::kit::stroke_of(s), step)));
            }
        });
        for (stroke, step) in keys {
            if crate::palette::bindable(&stroke).is_none() {
                continue;
            }
            on_key_with(&stroke, KeyOptions { when: When::NotEditing, repeat: true, ..KeyOptions::default() }, move |_| {
                if has_keys(w) {
                    move_line(w, step);
                }
            });
        }
        view()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_the_rows_in_sight_less_one() {
        let sight = Some((100, 130));
        assert_eq!(target(Step::PageDown, Some(110), sight, 1000), Some(140));
        assert_eq!(target(Step::PageUp, Some(110), sight, 1000), Some(80));
        assert_eq!(target(Step::PageDown, Some(110), None, 1000), Some(122));
    }

    #[test]
    fn with_no_current_line_down_takes_the_first_in_sight_and_up_the_last() {
        let sight = Some((100, 130));
        for (step, at) in [(Step::LineDown, 100), (Step::PageDown, 100), (Step::LineUp, 130), (Step::PageUp, 130)] {
            assert_eq!(target(step, None, sight, 1000), Some(at), "{step:?}");
        }
    }

    #[test]
    fn the_ends_of_the_list_stop_it() {
        assert_eq!(target(Step::LineUp, Some(0), None, 4), Some(0));
        assert_eq!(target(Step::LineDown, Some(3), None, 4), Some(3));
        assert_eq!(target(Step::PageDown, Some(1), None, 4), Some(3));
        assert_eq!(target(Step::First, Some(2), None, 4), Some(0));
        assert_eq!(target(Step::Last, None, None, 4), Some(3));
        assert_eq!(target(Step::Last, None, None, 0), None);
    }
}
