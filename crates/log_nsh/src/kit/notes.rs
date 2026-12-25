//! Small text: notes and hints, the line under a field, the text of an empty place, and the bar of a notice.

use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use crate::kit::tokens::AppTheme;
use crate::kit::icon;
use crate::kit::sans;
use crate::kit::size;
use crate::kit::ui;

/// What a note says by its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteTone {
    /// The one hint color (`hint`).
    Hint,
    Muted,
    Warn,
    Error,
    Ok,
}

impl NoteTone {
    pub(crate) fn color(self) -> AdaptiveColor {
        match self {
            NoteTone::Hint => theme().hint(),
            NoteTone::Muted => theme().muted_foreground,
            NoteTone::Warn => theme().warn_text(),
            NoteTone::Error => theme().destructive,
            NoteTone::Ok => theme().ok_text(),
        }
    }
}

/// A line of small text that wraps.
///
/// A grey line is added only where it tells the user something they would otherwise get wrong. It stays
/// only if it says (1) what is lost, sent, stored or exposed and cannot be seen another way, (2) a syntax
/// nobody can guess, (3) in an empty place, the next step, or (4) a state now. It goes if it repeats the
/// title or label, says what a control shows by itself, or lists common keys. It is one sentence and is
/// never cut: it wraps (a [`note_line`] that can be cut has a `tip_wrapped`).
pub(crate) fn note(t: impl IntoReactive<SharedString>, tone: NoteTone) -> Text {
    text(t).font_family(sans()).text_xs().text_color(tone.color())
}

/// [`note`] on one line, cut with an ellipsis.
pub(crate) fn note_line(t: impl IntoReactive<SharedString>, tone: NoteTone) -> Text {
    ui(t).truncate().text_color(tone.color())
}

/// What a slot says while nothing is wrong: the words, their color and a test id.
pub(crate) type Hint = Option<(String, AdaptiveColor, Option<&'static str>)>;

/// The line under a field or a row: what is wrong (`error`), else `hint`. It keeps its height, so
/// neither moves what follows; the error line's test id is `<id>-error`.
pub(crate) fn message_slot(id: &str, error: impl Fn() -> Option<String> + 'static, hint: impl Fn() -> Hint + 'static) -> View {
    let id = format!("{id}-error");
    // Its own box, so that padding a caller adds does not eat into the kept height.
    let slot = view().min_h(px(size::text_h(size::NOTE_LINE_H))).min_w(px(0.0)).child(dynamic(move || match error() {
        Some(t) => view()
            .flex_row()
            .items_center()
            .gap_1()
            .min_w(px(0.0))
            .test_id(&id)
            .child(icon(Lucide::CircleAlert, size::ICON_SM).text_color(theme().destructive))
            .child(view().flex_1().min_w(px(0.0)).child(text(t).font_family(sans()).text_xs().truncate().text_color(theme().destructive))),
        None => match hint() {
            Some((t, color, test_id)) => {
                let line = text(t).font_family(sans()).text_xs().text_color(color);
                view().child(match test_id {
                    Some(id) => line.test_id(id),
                    None => line,
                })
            }
            None => view(),
        },
    }));
    view().min_w(px(0.0)).child(slot)
}

/// How much a [`message_bar`] asks to be looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageIntent {
    Info,
    Warning,
    Error,
}

/// A notice in the flow or over a page: its words, which wrap, and what can be done. The actions go under
/// the words where there is no room beside them. `id` is the bar's test id, `<id>-text` the words'.
pub(crate) fn message_bar(intent: MessageIntent, t: impl IntoReactive<SharedString>, id: impl AsRef<str>, actions: Vec<View>) -> View {
    let (ground, edge, ink) = match intent {
        MessageIntent::Info => (theme().primary_wash(), theme().primary_wash_edge(), theme().fg_2()),
        MessageIntent::Warning => (theme().warn_soft(), theme().warn_edge(), theme().warn_ink()),
        MessageIntent::Error => (theme().error_soft(), theme().error_edge(), theme().destructive),
    };
    let id = id.as_ref();
    let words = ui(t).whitespace_normal().line_height(px(size::NOTE_LINE_H)).text_color(ink).test_id(&format!("{id}-text"));
    view()
        .flex_none()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2p5()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(edge)
        .bg(ground)
        .test_id(id)
        .child(view().flex_1().min_w(px(size::NAME_SM_W)).child(words))
        .children(actions)
}

/// The text of a place with nothing in it, and what can be done, centered in what is left.
/// `id` is the text's test id.
pub(crate) fn empty_state(t: impl IntoReactive<SharedString>, tone: NoteTone, id: &str, buttons: Vec<View>) -> View {
    // The words take the whole width, so that they wrap in a narrow column instead of being cut.
    let v = view().flex_1().items_center().justify_center().p_3().gap_2().child(note(t, tone).w_full().text_center().test_id(id));
    if buttons.is_empty() { v } else { v.child(view().flex_row().gap_1p5().children(buttons)) }
}
