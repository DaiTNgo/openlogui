//! What a Live Log Space draws: Pause, Clear and Copy as file in the log tab's top bar,
//! the Breaks above and below the rows (with their buttons), a Break above a
//! row where a file was rotated or the connection came back, the Live state
//! in the status bar, and the ⋯ menu's Live items.

use nsh_icon_lucide::Lucide;
use super::held::{grouped, Limits, Top};
use super::Info;
use crate::spaces::actions::{Item, Target};
use log_core::device::Follow;
use crate::kit::*;
use crate::kit::Appearance;
use nsh_base::theme;
use crate::kit::os_words::shown_device_here;
use crate::ws::*;
use nsh_core::element::desktop::MenuItem;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;


/// Pause (Resume), Clear and Copy as file, at the right of the log tab's top bar: only while
/// the tab is live. Their room is kept on every log tab, so Search and Go to
/// time stay where they are between a Static and a Live tab (ticket 15).
pub(crate) fn top_buttons(w: Ws, tight: Memo<bool>) -> View {
    let paused = paused_of(w);
    // Pause and Clear, Copy as file, then Terminal: the room for all of them is kept.
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .ml(move || Length::from(px(if tight.get() { sp::XS } else { sp::LG })))
        .w(move || {
            let term_w = if super::terminal_panel::is_here(w) { sp::XS + size::BTN } else { 0.0 };
            Length::from(px(2.0 * size::BTN + sp::XXS + sp::XS + size::BTN + term_w))
        })
        .h(px(size::text_h(size::BTN)))
        .child(view().flex_none().w(px(2.0 * size::BTN + sp::XXS)).h(px(size::text_h(size::BTN))).child(dynamic(move || {
            let Some(paused) = paused.get() else {
                return view();
            };
            view()
                .flex_row()
                .items_center()
                .gap_0p5()
                .child(
                    ibtn(
                        if paused { Lucide::Play } else { Lucide::Pause },
                        if paused {
                            "Resume — show the lines that waited"
                        } else {
                            "Pause — new lines wait, up to the Live Window"
                        },
                        "live-pause",
                    )
                    .size(BtnSize::Medium)
                    .checked(paused)
                    .command(w.palette.keymap(), log_core::keymap::Command::TogglePause)
                    .on_press(move || super::toggle_pause(w)),
                )
                .child(
                    ibtn(Lucide::Eraser, "Clear — drop the lines received so far from this view; the file is unchanged", "live-clear")
                        .size(BtnSize::Medium)
                        .command(w.palette.keymap(), log_core::keymap::Command::ClearLive)
                        .on_press(move || super::clear(w)),
                )
        })))
        .child(copy_button(w, paused))
        .child(super::terminal_panel::button(w))
}

/// Copy as file: the lines held, as a new Static Log Space.
fn copy_button(w: Ws, paused: Memo<Option<bool>>) -> View {
    let live = computed(move || paused.get().is_some());
    view().flex_none().w(px(size::BTN)).h(px(size::BTN)).child(dynamic(move || {
        if !live.get() {
            return view();
        }
        let name = "Copy as file — the lines held that the Scope keeps (the Filter is not applied), opened as a new Static Log Space";
        view().flex_row().child(
            ibtn(Lucide::Copy, name, "live-copy")
                .size(BtnSize::Medium)
                .icon_color(theme().muted_foreground)
                .on_press(move || {
                    if let Some((id, _, _)) = super::shown(w) {
                        super::copy_one_file::copy_as_one_file(w, id);
                    }
                }),
        )
    }))
}

/// Whether the Live tab shown is paused (None: no Live tab shows). A memo, so what draws
/// only that is not made again for the rest of the Info a batch changes.
fn paused_of(w: Ws) -> Memo<Option<bool>> {
    computed(move || super::shown(w).map(|(_, _, i)| i.paused.is_some()))
}

/// A Break: a line across the view with its text and buttons.
fn strip(text_: String, glyph: nsh_icon::Icon, amber: bool, id: &str, acts: Vec<View>) -> View {
    let (bg, bc, tone, ic) = if amber {
        (
            theme().warn_soft(),
            theme().warn_edge(),
            NoteTone::Warn,
            theme().warn_dot(),
        )
    } else {
        (
            theme().primary_wash(),
            theme().primary_wash_edge(),
            NoteTone::Muted,
            theme().primary,
        )
    };
    let mut v = view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(size::text_h(size::SMALL_BAR_H)))
        .px_3()
        .py_1()
        .bg(bg)
        .border_t(px(1.0))
        .border_b(px(1.0))
        .border_color(bc)
        .test_id(id)
        .child(icon(glyph, size::ICON).text_color(ic))
        .child(note_line(text_, tone).flex_1().min_w(px(0.0)));
    for a in acts {
        v = v.child(a);
    }
    v
}

/// Load more, with ▾ for another count than one step. Always the
/// last of a Break's buttons, so it stays at the strip's right end whatever
/// comes before it (ticket 17); while older lines are read it shows off.
fn load_more_button(w: Ws, limits: Limits, enabled: bool) -> View {
    let step = limits.step;
    let full = limits.full;
    let action = btn(format!("Load more ({})", grouped(step)), "live-load-more").size(BtnSize::Small).primary(true).disabled(!enabled);
    split_btn(action, "Load more: choose how many lines", "live-load-more-menu").on_press(
        move || super::load_more(w, None),
        move |arrow| arrow.on_press(move || {
            let mut items = Vec::new();
            for n in [1_000usize, 10_000, 100_000] {
                let hint = if n == step { "  · default" } else { "" };
                items.push(
                    MenuItem::new(format!("{} lines{hint}", grouped(n)))
                        .on_select(move || super::load_more(w, Some(n))),
                );
            }
            items.push(
                MenuItem::new(format!("Everything up to {} lines", grouped(full)))
                    .on_select(move || super::load_more(w, Some(full))),
            );
            let _ = crate::kit::overlay::native_menu(w.root, items, None);
        }),
    )
}

/// What the Break above a file's oldest line held is drawn from: only this
/// part of its [`super::FileInfo`], which a batch mostly leaves as it was.
#[derive(Clone, PartialEq)]
struct TopSaid {
    label: String,
    device: String,
    what: Follow,
    top: Top,
    /// The lines held, where the Break says the number (Extended); else 0.
    held: usize,
    /// Fewer lines held than the Live Window: older ones are still on the Device.
    short: bool,
}

/// What the Breaks above the rows say (None: no merged Live view shows). A memo:
/// `Info` changes with every batch (`held`, `errors`), the Breaks mostly do not.
fn tops_of(w: Ws) -> Memo<Option<(Limits, Vec<TopSaid>)>> {
    computed(move || {
        let (id, None) = crate::spaces::show::view_key_tracked(w)? else { return None };
        w.live.info.with(|m| {
            m.get(&id).map(|info| {
                let files = info
                    .files
                    .iter()
                    .filter(|f| f.top != Top::Start)
                    .map(|f| TopSaid {
                        label: f.label.clone(),
                        device: f.device.clone(),
                        what: f.what.clone(),
                        top: f.top.clone(),
                        held: if f.top == Top::Extended { f.held } else { 0 },
                        short: f.top == Top::Left && f.held < info.limits.window,
                    })
                    .collect();
                (info.limits, files)
            })
        })
    })
}

/// The Break above a file's oldest line held, for each file that has one.
fn top_strip(w: Ws, limits: Limits, f: &TopSaid) -> Option<View> {
    let label = f.label.clone();
    let device = f.device.clone();
    let remote_file = match &f.what {
        Follow::File(p) => Some(p.clone()),
        Follow::Command(_) | Follow::Tab(_) | Follow::UrlPattern(_) | Follow::Logcat(_) | Follow::LastBoot(_) | Follow::Terminal => None,
    };
    // A browser keeps no older lines: what left the Live Window is gone, so there is nothing to Load more or Open in full.
    let browser = f.what.is_browser();
    // A file followed over adb has no Rotated Files, Load more or Open in full (Open a copy and Download read it whole).
    let adb = matches!(f.what, Follow::File(_)) && w.dev.get(&f.device).is_some_and(|d| d.kind.newest_lines_only());
    let open_full = move |id: &str| {
        let (d, p) = (device.clone(), remote_file.clone());
        btn("Open in full…", id).size(BtnSize::Small).primary(true).on_press(move || {
            if let Some(p) = &p {
                super::download(w, d.clone(), p.clone());
            }
        })
    };
    let left_since = |left: bool| if left { format!("; older lines since then left the window (Live Window {})", grouped(limits.window)) } else { String::new() };
    Some(match &f.top {
        Top::Start => return None,
        Top::Left if adb => strip(format!("{label} · older lines left the Live Window ({}); Open a copy or Download reads the whole file", grouped(limits.window)), Lucide::ArrowUpToLine, false, "live-top", vec![]),
        Top::Limit if adb => strip(format!("{label} · holds {} lines, the Full Read Limit; Open a copy or Download reads the whole file", grouped(limits.full)), Lucide::ArrowUpToLine, false, "live-top", vec![]),
        Top::Left if browser => strip(format!("{label} · older lines left the Live Window ({}) and are gone: a browser keeps none", grouped(limits.window)), Lucide::ArrowUpToLine, false, "live-top", vec![]),
        Top::Left if f.short => strip(format!("{label} · read from where the file ended when Live started; older lines are on {}", shown_device_here(&f.device)), Lucide::ArrowUpToLine, false, "live-top", vec![load_more_button(w, limits, true)]),
        Top::Left => strip(format!("{label} · older lines left the window (Live Window {})", grouped(limits.window)), Lucide::ArrowUpToLine, false, "live-top", vec![load_more_button(w, limits, true)]),
        Top::Loading { want, got } => strip(
            format!("{label} · reading {} older lines from {}… {} so far", grouped(*want), shown_device_here(&f.device), grouped(*got)),
            Lucide::ChevronsUp,
            false,
            "live-top",
            vec![btn("Cancel", "live-load-cancel").size(BtnSize::Small).on_press(move || super::cancel_load(w)), load_more_button(w, limits, false)],
        ),
        Top::Extended => strip(
            format!("{label} · {} lines held, Extended — new lines no longer push these out", grouped(f.held)),
            Lucide::ArrowUpToLine,
            false,
            "live-top",
            vec![btn("Back to Live Window", "live-back-window").size(BtnSize::Small).on_press(move || super::back_to_window(w)), load_more_button(w, limits, true)],
        ),
        // The file of the oldest line held, which may be a Rotated File read
        // above the one followed; Load more reads on into the one before it.
        Top::Generation { top, next } => strip(
            format!("{label} · this is line 1 of {top} — {} ({}) is on {}", next.name, log_core::units::format_bytes(next.size), shown_device_here(&f.device)),
            Lucide::ArrowUpToLine,
            false,
            "live-top",
            vec![load_more_button(w, limits, true)],
        ),
        Top::Limit => strip(format!("{label} · holds {} lines, the Full Read Limit", grouped(limits.full)), Lucide::ArrowUpToLine, false, "live-top", vec![open_full("live-open-full")]),
        Top::Cleared { at, freed, left } if browser => strip(format!("{label} cleared {at} — {} lines freed; new console lines come on{}", grouped(*freed), left_since(*left)), Lucide::Trash, false, "live-top", vec![]),
        Top::Cleared { at, freed, left } => strip(format!("{label} cleared {at} — {} lines freed; the file on {} is unchanged{}", grouped(*freed), shown_device_here(&f.device), left_since(*left)), Lucide::Trash, false, "live-top", vec![]),
    })
}

/// The Breaks above the rows (the list's header): older lines, Load more, a cleared file.
pub fn top_break(w: Ws) -> View {
    let said = tops_of(w);
    view().flex_none().child(dynamic(move || {
        #[cfg(any(test, feature = "testing"))]
        crate::diagnostics::probe::ran(|c| &mut c.top_break_builds);
        let Some((limits, files)) = said.get() else {
            return view();
        };
        let mut v = view().flex_none();
        for f in &files {
            if let Some(s) = top_strip(w, limits, f) {
                v = v.child(s);
            }
        }
        v
    }))
}

/// The Breaks below the rows (the list's footer): a lost connection, Paused.
pub fn bottom_break(w: Ws) -> View {
    view().flex_none().child(dynamic(move || {
        let Some((_, _, info)) = super::shown(w) else { return view() };
        let mut v = view().flex_none();
        for t in &info.trailing {
            v = v.child(strip(t.clone(), Lucide::SeparatorHorizontal, false, "live-break-end", vec![]));
        }
        for f in &info.files {
            if let Some((at, tries, secs)) = &f.lost {
                // Why the last try failed, when the source said (reactive-overlay-close 04).
                let why = f.why.as_ref().map_or(String::new(), |y| format!(" ({y})"));
                v = v.child(strip(
                    format!("{} · connection lost {at} — trying again in {secs} s (try {tries}{why}); lines received so far are kept", shown_device_here(&f.device)),
                    Lucide::Unlink,
                    true,
                    "live-lost",
                    vec![btn("Retry now", "live-retry").size(BtnSize::Small).on_press(move || super::retry(w))],
                ));
            }
        }
        if let Some(at) = &info.paused {
            v = v.child(strip(
                format!("Paused {at} — {} new lines are waiting{}; the view, Filter and Bottom View do not change", grouped(info.waiting), left_text(&info, ", ", "older ones left the Live Window")),
                Lucide::Pause,
                false,
                "live-paused",
                vec![btn("Resume", "live-resume").size(BtnSize::Small).primary(true).command(w.palette.keymap(), log_core::keymap::Command::TogglePause).on_press(move || super::resume(w))],
            ));
        }
        v
    }))
}

/// `sep`, how many lines left the Live Window while Paused, `what`; nothing while none did.
fn left_text(info: &Info, sep: &str, what: &str) -> String {
    if info.left > 0 { format!("{sep}{} {what}", grouped(info.left)) } else { String::new() }
}

/// What the Break above row `n` of the merged view says (a rotated file, a
/// connection back), if there is one. A row keeps a memo of it: a Live batch
/// that does not change it does not draw the row again.
pub fn row_break_text(w: Ws, n: usize) -> Option<String> {
    w.live.info.with(|m| {
        let id = w
            .file
            .with(|f| f.as_ref().filter(|f| f.part.is_none()).map(|f| f.id))?;
        m.get(&id)?.breaks.get(&n).cloned()
    })
}

/// Whether row `n` has a Break above it (not tracked).
pub fn has_break(w: Ws, n: usize) -> bool {
    untracked(|| row_break_text(w, n)).is_some()
}

/// The Break above row `n` that says `t`.
pub fn break_of(n: usize, t: Option<String>) -> Option<View> {
    Some(strip(
        t?,
        Lucide::SeparatorHorizontal,
        false,
        &format!("live-break-{n}"),
        vec![],
    ))
}

/// What the TIMESTAMP cell of row `r` shows when its Device has a Clock
/// Offset (multi-device-live-space): the time in the file plus the offset,
/// and the offset beside it (`10:42:07.180 +1.20s`). `None`: the cell shows the
/// file's text as it is (no offset, "Giờ như trong file" is on, a row with no
/// time, or the Log Space shown is not a Live one). Not tracked: an offset
/// changed builds the Log Space again, which draws the rows again.
pub fn shifted_time(w: Ws, r: &crate::files::reading::ParsedRow) -> Option<String> {
    let id = w.file.with_untracked(|f| f.as_ref().map(|f| f.id))?;
    let ms = w.live.info.with_untracked(|m| {
        let i = m.get(&id)?;
        // Most Log Spaces have no offset: nothing more is looked at.
        if i.files.iter().all(|f| f.offset_ms == 0) {
            return None;
        }
        i.files.iter().find(|f| f.name.as_str() == &*r.source).map(|f| f.offset_ms)
    })?;
    let text = r.time.text(&r.raw);
    if ms == 0 || text.is_empty() {
        return None;
    }
    // The Clock Offset applies only in the Row Order Time: in any other the cell shows the file's own time.
    if !time_order_shown(w) {
        return None;
    }
    log_core::live::sources::shown_time(text, ms)
}

/// Whether the rows of the Log Space shown are ordered by time (Row Order Time), which is
/// when Clock Offsets and "Giờ như trong file" apply. Not tracked.
fn time_order_shown(w: Ws) -> bool {
    w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.space.row_order().is_time()))
}

/// The name of the process a Logcat line came from: its `pid` looked up in
/// the processes its source last listed (`SourceEvent::Processes`). None for a
/// line of another source, no `pid`, or a process not running (any more).
/// Only said, never written into the line or a cell (ADR-0007).
pub fn process_name(info: &Info, source: &str, pid: &str) -> Option<String> {
    let pid: u32 = pid.trim().parse().ok()?;
    let f = info.files.iter().find(|f| f.name == source)?;
    f.processes.iter().find(|(p, _)| *p == pid).map(|(_, name)| name.clone())
}

/// [`process_name`] of row `r` of the Log Space shown, for the `pid` cell's
/// tooltip and the Inspector. Not tracked: it is read when the row is drawn.
pub fn process_name_of_row(w: Ws, r: &crate::files::reading::ParsedRow) -> Option<String> {
    let id = w.file.with_untracked(|f| f.as_ref().map(|f| f.id))?;
    let pid = r.field("pid").0;
    if pid.is_empty() {
        return None;
    }
    w.live.info.with_untracked(|m| process_name(m.get(&id)?, &r.source, pid))
}

/// How many more characters the TIMESTAMP column needs for the offsets in
/// the Log Space shown (0 when it has none in force).
pub fn time_extra_chars(w: Ws) -> usize {
    let any = w.file.with_untracked(|f| f.as_ref().map(|f| f.id)).is_some_and(|id| {
        w.live.info.with_untracked(|m| m.get(&id).is_some_and(|i| i.files.iter().any(|f| f.offset_ms != 0)))
    });
    // Outside Time no offset is shown beside a time.
    if any && time_order_shown(w) { log_core::live::sources::SUFFIX_CHARS } else { 0 }
}

/// The Live state in the status bar: the connection (Follow is [`follow_chip`]).
/// While `compact`, its dot alone.
pub(crate) fn status_chips(w: Ws, compact: Memo<bool>) -> View {
    // The text and color it draws, as a memo: the rest of the Info does not make it again.
    let state = computed(move || super::shown(w).map(|(_, _, info)| state_text(&info)));
    let presses = computed(move || super::sources::has_list(w));
    let state = dynamic(move || {
        if presses.get() {
            return super::sources::hang(w, super::sources::From::State, state_button(w, compact, state), Placement::Top, Align::Start);
        }
        // A Terminal Log Space that follows no file has no Sources to open.
        let Some((text_, color)) = state.get() else { return view() };
        let text_ = SharedString::from(text_);
        view().ml_1p5().min_w(px(0.0)).flex_shrink(1.0).child(bar_state(compact, move || text_.clone(), color, "live-state"))
    });
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w(px(0.0))
        .flex_shrink(1.0)
        .child(state)
        .child(watch_button(w))
}

/// The Live state as the button that opens Sources: its dot and text, and "1 source off" while one is
/// unticked. While `compact`, the dot, with "1 off". One button through all of these and as the state ticks
/// (the seconds to the next try), so it keeps the pointer and the keyboard focus. Its press is the popover's.
fn state_button(w: Ws, compact: Memo<bool>, state: Memo<Option<(String, AdaptiveColor)>>) -> View {
    let off = computed(move || super::sources::off_count(w));
    let text_ = move || state.get().map(|(t, _)| t).unwrap_or_default();
    let off_text = move |short: bool| match off.get() {
        0 => String::new(),
        n if short => format!("{n} off"),
        n => format!("{} off", plural(n, "source")),
    };
    let name = move || {
        let off = off_text(false);
        let sep = if off.is_empty() { "" } else { " · " };
        SharedString::from(format!("{}{sep}{off} — Sources: the files this Log Space follows", text_()))
    };
    btn(move || SharedString::from(if compact.get() { String::new() } else { text_() }), "live-state")
        .appearance(Appearance::Subtle)
        .size(BtnSize::Small)
        .cut()
        .media(move || dot(theme().ghost(), size::DOT).bg(move || state.get().map_or(theme().ghost(), |(_, c)| c)))
        .badge(move || SharedString::from(off_text(compact.get())))
        .name(name)
        .no_tip()
        .popup(move || w.live.sources.open.get() == Some(super::sources::From::State))
        .face()
        .tooltip(crate::kit::overlay::tip_live(name))
}

/// Watch for the tab shown (live-tab-watch): on, the tab reads on while
/// another shows. Only on a tab that can have it (a Live Log Space with a
/// Remote Command reads anyway, and has none).
fn watch_button(w: Ws) -> View {
    let can = computed(move || {
        crate::spaces::show::shown_tab_tracked(w)
            .and_then(|i| w.tabs.with(|v| v.get(i).copied()))
            .is_some_and(|t| super::can_watch(w, &t))
    });
    view().flex_row().items_center().child(when(
        move || can.get(),
        move || {
            ibtn(Lucide::Eye, "", "live-watch")
                .name(move || {
                    SharedString::from(if super::watch::shown_watched(w) {
                        "Watch is on — this tab reads on while you look at another. Turn off"
                    } else {
                        "Watch — keep reading this tab while you look at another (3 at most)"
                    })
                })
                .command(w.palette.keymap(), log_core::keymap::Command::ToggleWatch)
                .size(BtnSize::Medium)
                .appearance(Appearance::Transparent)
                .checked(move || super::watch::shown_watched(w))
                .on_press(move || super::watch::toggle_watch_shown(w))
        },
    ))
}

/// Follow, at the right of the status bar after the Log Format (design 01b):
/// "Following" at the newest line, else "Follow ↓ 12 new" to go back there;
/// nothing while paused or on a Static Log Space. While `compact`, each is an arrow
/// icon; the lines waiting below are then in the button's name.
pub(crate) fn follow_chip(w: Ws, compact: Memo<bool>) -> View {
    let paused = paused_of(w);
    view().flex_row().items_center().child(dynamic(move || {
        if paused.get() != Some(false) {
            return view();
        }
        let mark = if w.live.at_end.get() {
            if compact.get() {
                bar_mark(Lucide::ArrowDownToLine, "Following", theme().ok_text(), theme().ok_soft(), "live-following")
            } else {
                chip("Following", theme().ok_text(), theme().ok_soft()).test_id("live-following")
            }
        } else {
            // Bound, not read here: each batch changes the count, and a button made again under
            // the pointer loses the press.
            let label = move || {
                let unseen = w.live.unseen.get();
                if unseen > 0 { format!("Follow ↓ {} new", grouped(unseen)) } else { "Follow ↓".to_string() }
            };
            let back = if compact.get() {
                ibtn(Lucide::ArrowDown, "Follow: back to the newest line", "live-follow").name(move || SharedString::from(format!("{} — back to the newest line", label()))).tone(BtnTone::Accent)
            } else {
                link_btn(move || SharedString::from(label()), "live-follow").name("Follow: back to the newest line")
            };
            back.command(w.palette.keymap(), log_core::keymap::Command::ToggleFollow).on_press(move || super::follow_end(w))
        };
        view().flex_row().items_center().child(vsep()).child(mark)
    }))
}

/// "Live · prod-2" (its Devices: both names up to two, "Live · prod-1, prod-2", else "Live · 3 Devices"; "Live · prod-2 · 3/4" while some files are not live), "Paused · 1,204 waiting" (and "· 310 left the window" once more came than the Live Window holds), "Reconnecting prod-2 · try 3 in 4 s", and its dot's color.
pub fn state_text(info: &Info) -> (String, AdaptiveColor) {
    // Only the Devices that dropped: the files of the others read on.
    let lost = super::lost_devices(info);
    if !lost.is_empty() {
        let text = match lost.as_slice() {
            [(device, tries, secs)] => format!(
                "Reconnecting {} · try {tries} in {secs} s",
                shown_device_here(device)
            ),
            many => format!(
                "Reconnecting {}",
                many.iter()
                    .map(|(d, _, _)| shown_device_here(d))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        return (text, theme().warn_dot());
    }
    if info.paused.is_some() {
        return (
            format!("Paused · {} waiting{}", grouped(info.waiting), left_text(info, " · ", "left the window")),
            theme().warn_dot(),
        );
    }
    let total = info.files.len();
    let live = info.files.iter().filter(|f| f.live).count();
    if live == 0 {
        let s = info
            .files
            .first()
            .map(|f| f.status.clone())
            .unwrap_or_default();
        return (s, theme().ghost());
    }
    // The Devices the files are on, as shown (this computer's files are one
    // of them, under its own word: "This Mac"): their names up to two, else how many.
    let devices: Vec<String> = info
        .files
        .iter()
        .map(|f| shown_device_here(&f.device))
        .collect();
    (
        log_core::live::sources::live_text(&devices, live, total),
        theme().ok_dot(),
    )
}

/// The ⋯ menu of a Live Log Space (or one of its files), in the sidebar's
/// order: on the space's row, its sources (Follow other files…, Reconnect
/// while a file is lost, Open Device, and for each Live Glob Edit glob… and
/// Stop watching or Resume watching); then Edit… (a Remote File added by its
/// path; a file a Live Glob brought has its glob's items instead), Download
/// (Remote File) or Save output (Remote Command), Download remote files…, Open in new Log Space,
/// Copy path / Copy command; then Rename… and Remove from Log Space (a file
/// of several) or Remove Log Space (Undo, no question). Pause, Clear and
/// Load more are not here: they are in the top bar, the view and the Command
/// Palette, and act on the space shown. Every item acts on the row's space,
/// shown or not. Items that do not apply are left out.
///
/// `remove_space` is what Remove Log Space does (the window's, `shell::close::remove_space`: it
/// closes Compare tabs too), given by the caller.
pub fn menu_items(w: Ws, t: Target, asks: crate::spaces::ask::Place, remove_space: fn(Ws, u64)) -> Option<Vec<Item>> {
    let id = match t {
        Target::Space(id) | Target::File(id, _) => id,
    };
    let info = w.live.info.with(|m| m.get(&id).cloned())?;
    let one = match t {
        Target::File(_, i) => info.files.get(i).cloned(),
        Target::Space(_) if info.files.len() == 1 => info.files.first().cloned(),
        Target::Space(_) => None,
    };
    let file_ix = match t {
        Target::File(_, i) => i,
        _ => 0,
    };
    let mut out: Vec<Item> = Vec::new();
    // Where its lines come from: only on the space's row.
    if let Target::Space(_) = t {
        out.push(Item {
            sub: None,
            label: "Follow other files…",
            sep: false,
            run: Box::new(move || super::follow_other_in(w, id)),
        });
        if super::waits_to_reconnect(&info) {
            out.push(Item {
                sub: None,
                label: "Reconnect",
                sep: false,
                run: Box::new(move || super::retry_space(w, id)),
            });
        }
        // The saved Devices its files are on (this computer's files are none): one
        // is opened by the item, several by a submenu of them.
        let devices: Vec<String> = log_core::live::sources::distinct(
            &info.files.iter().map(|f| f.device.clone()).collect::<Vec<_>>(),
        )
        .into_iter()
        .filter(|d| !d.is_empty() && w.dev.get(d).is_some())
        .collect();
        match devices.as_slice() {
            [] => {}
            [d] => {
                let d = d.clone();
                out.push(Item {
                    sub: None,
                    label: "Open Device",
                    sep: false,
                    run: Box::new(move || crate::devices::open(w, &d)),
                });
            }
            many => {
                let sub: Vec<MenuItem> = many
                    .iter()
                    .map(|d| {
                        let n = d.clone();
                        MenuItem::new(d.clone()).on_select(move || crate::devices::open(w, &n))
                    })
                    .collect();
                out.push(Item {
                    sub: Some(sub),
                    label: "Open Device",
                    sep: false,
                    run: Box::new(|| {}),
                });
            }
        }
        // Its Live Globs: Edit glob…, and Stop watching or Resume watching.
        out.extend(glob_items(w, id, super::edit::globs(w, id)));
    }
    let mut sep = !out.is_empty();
    match one.as_ref().map(|f| f.what.clone()) {
        Some(Follow::File(p)) => {
            let d = one.as_ref().map(|f| f.device.clone()).unwrap_or_default();
            // Added by its path: Edit… changes it in place. Brought by a Live
            // Glob: its glob's items (on the space's row they are there already).
            if super::edit::kept_file(w, id, &d, &p).is_some() {
                out.push(Item {
                    sub: None,
                    label: "Edit…",
                    sep,
                    run: Box::new(move || super::edit::edit_file(w, id, file_ix)),
                });
                sep = false;
            } else if let Target::File(..) = t {
                let mut globs = glob_items(w, id, super::edit::globs_of_file(w, id, &d, &p));
                if let Some(first) = globs.first_mut() {
                    first.sep = sep;
                    sep = false;
                }
                out.extend(globs);
            }
            out.push(Item {
                sub: None,
                label: "Download",
                sep,
                run: Box::new(move || super::download(w, d.clone(), p.clone())),
            });
            sep = false;
        }
        // A command's output, or a browser's console lines, held now; a Logcat changes its buffers and app in place.
        Some(Follow::Command(_) | Follow::Tab(_) | Follow::UrlPattern(_) | Follow::Logcat(_) | Follow::LastBoot(_) | Follow::Terminal) => {
            if matches!(one.as_ref().map(|f| &f.what), Some(Follow::Logcat(_))) {
                out.push(Item {
                    sub: None,
                    label: "Edit…",
                    sep,
                    run: Box::new(move || super::logcat_edit::edit(w, id, file_ix)),
                });
                sep = false;
                // Its last boot's log, beside it: a one-time Run (decision 16).
                if let Some(Follow::Logcat(spec)) = one.as_ref().map(|f| f.what.clone()) {
                    let device = one.as_ref().map(|f| f.device.clone()).unwrap_or_default();
                    out.push(Item {
                        sub: None,
                        label: "Open last boot's log",
                        sep: false,
                        run: Box::new(move || super::android::open_last_boot(w, &device, spec.clone(), Some(id))),
                    });
                }
            }
            out.push(Item {
                sub: None,
                label: "Save output as .log…",
                sep,
                run: Box::new(move || super::save_output(w, id, file_ix)),
            });
            sep = false;
        }
        None => {}
    }
    // A space of several files: every remote file downloaded at once.
    if matches!(t, Target::Space(_)) && info.files.len() > 1 {
        let files: Vec<(String, String)> = info
            .files
            .iter()
            .filter_map(|f| {
                if let Follow::File(p) = &f.what {
                    Some((f.device.clone(), p.clone()))
                } else {
                    None
                }
            })
            .collect();
        if !files.is_empty() {
            out.push(Item {
                sub: None,
                label: "Download remote files…",
                sep,
                run: Box::new(move || {
                    for (d, p) in &files {
                        super::download(w, d.clone(), p.clone());
                    }
                }),
            });
            sep = false;
        }
    }
    // One file of several: the same file followed alone, in a Log Space of its own.
    // (Not the Log Terminal: a Log Space has exactly one, and "Terminal…" makes a new Log Space.)
    if let (Target::File(..), true, Some(f)) = (
        t,
        info.files.len() > 1,
        one.as_ref().filter(|f| !f.what.is_browser() && f.what != Follow::Terminal),
    ) {
        let (d, what, name) = (f.device.clone(), f.what.clone(), f.name.clone());
        let key = match &what {
            Follow::File(p) => super::held::key_of_path(p),
            Follow::Command(c) => super::command_name(c),
            Follow::Tab(_) | Follow::UrlPattern(_) => super::held::BROWSER_KEY.to_string(),
            Follow::Logcat(_) | Follow::LastBoot(_) => super::held::LOGCAT_KEY.to_string(),
            Follow::Terminal => super::held::TERMINAL_KEY.to_string(),
        };
        out.push(Item {
            sub: None,
            label: "Open in new Log Space",
            sep,
            run: Box::new(move || {
                // The file keeps the Log Format it reads alone with here, by its name (ADR-0029).
                let kept = super::source_format(id, &key);
                let new = super::follow_with(
                    w,
                    &d,
                    vec![(what.clone(), None)],
                    None,
                    Some(name.clone()),
                    true,
                );
                if let (Some(new), Some(choice)) = (new, kept) {
                    super::set_source_format(w, new, &key, choice);
                }
            }),
        });
        sep = false;
    }
    // Log Format ▸, as on a Static Log Space's rows: the Log Space's of several files, else the file's own.
    let formats = match (t, info.files.len() > 1) {
        (Target::Space(id), true) => Some(crate::live::format_apply::space_format_items(w, id, asks)),
        // A file of several: the format it reads alone with in this Log Space (ADR-0029).
        (Target::File(id, i), true) => Some(crate::live::format_apply::source_format_items(w, id, i)),
        _ => one.as_ref().map(|f| {
            let key = match &f.what {
                Follow::File(p) => p.rsplit(['/', '\\']).next().unwrap_or(p).to_string(),
                Follow::Command(c) => super::command_name(c),
                Follow::Tab(_) | Follow::UrlPattern(_) => "browser-console".to_string(),
                Follow::Logcat(_) | Follow::LastBoot(_) => super::held::LOGCAT_KEY.to_string(),
                Follow::Terminal => super::held::TERMINAL_KEY.to_string(),
            };
            crate::live::format_apply::file_format_items(w, std::path::Path::new(&key))
        }),
    };
    // Log Format comes after Copy path; with no Copy path (a space of several files) it opens the group.
    let formats_sep = sep && one.is_none();
    // The Log Terminal has no path or command to copy: what runs in it is typed.
    if let Some(f) = one.filter(|f| f.what != Follow::Terminal) {
        let (label, is_cmd, is_browser) = (
            f.label.clone(),
            matches!(f.what, Follow::Command(_) | Follow::Logcat(_) | Follow::LastBoot(_)),
            f.what.is_browser(),
        );
        out.push(Item {
            sub: None,
            label: if is_cmd {
                "Copy command"
            } else if is_browser {
                "Copy URL"
            } else {
                "Copy path"
            },
            sep,
            run: Box::new(move || {
                let text_ = match &f.what {
                    Follow::Command(c) => c.clone(),
                    Follow::Tab(url) => url.clone(),
                    Follow::UrlPattern(p) => p.clone(),
                    Follow::LastBoot(spec) => log_core::remote_command::logcat_last_boot_command(&spec.buffer_list(), &spec.apps()),
                    Follow::Logcat(spec) => log_core::remote_command::PresetFields::Logcat { buffers: spec.buffers_arg(), lines: 1000, advanced: spec.advanced.clone() }.first_command().unwrap_or_default(),
                    Follow::File(_) | Follow::Terminal => label.clone(),
                };
                let _ = set_clipboard_text(text_.clone());
                w.say(format!("Copied {text_}"));
            }),
        });
    }
    if let Some(sub) = formats {
        out.push(Item {
            sub: Some(sub),
            label: "Log Format",
            sep: formats_sep,
            run: Box::new(|| {}),
        });
    }
    // Order ▸ and Sort files by ▸: on the space's row, when it follows several files.
    if matches!(t, Target::Space(_)) {
        out.extend(crate::live::space_ops::order_items(w, id, info.files.len()));
        // Every line the Live Window holds, in the order shown, as one file.
        out.push(Item { sub: None, label: "Copy as one file", sep: false, run: Box::new(move || crate::live::copy_one_file::copy_as_one_file(w, id)) });
    }
    let rename_t = match t {
        Target::File(id, i) if info.files.len() > 1 => Target::File(id, i),
        _ => Target::Space(id),
    };
    let sep = !out.is_empty();
    out.push(Item {
        sub: None,
        label: "Rename…",
        sep,
        run: Box::new(move || crate::spaces::ask::rename(w, rename_t, asks)),
    });
    match t {
        Target::File(id, i) if info.files.len() > 1 => out.push(Item {
            sub: None,
            label: "Remove from Log Space",
            sep: false,
            run: Box::new(move || {
                super::remove_file(w, id, i);
            }),
        }),
        _ => out.push(Item {
            sub: None,
            label: "Remove Log Space",
            sep: false,
            run: Box::new(move || remove_space(w, id)),
        }),
    }
    Some(out)
}

/// Edit glob… and Stop watching or Resume watching, for the Live Globs
/// `globs` of the Live Log Space `id`: one glob's items as they are; with
/// several, each item is a submenu of the globs it applies to.
pub(crate) fn glob_items(w: Ws, id: u64, globs: Vec<super::edit::GlobSpec>) -> Vec<Item> {
    use super::edit::{edit_glob, set_glob_stopped};
    let mut out = Vec::new();
    match globs.as_slice() {
        [] => {}
        [g] => {
            let (a, b, stopped) = (g.clone(), g.clone(), g.stopped);
            out.push(Item {
                sub: None,
                label: "Edit glob…",
                sep: false,
                run: Box::new(move || edit_glob(w, id, &a)),
            });
            out.push(Item {
                sub: None,
                label: if stopped {
                    "Resume watching"
                } else {
                    "Stop watching"
                },
                sep: false,
                run: Box::new(move || set_glob_stopped(w, id, &b, !stopped)),
            });
        }
        many => {
            let edit: Vec<MenuItem> = many
                .iter()
                .map(|g| {
                    let g = g.clone();
                    MenuItem::new(g.pat()).on_select(move || edit_glob(w, id, &g))
                })
                .collect();
            out.push(Item {
                sub: Some(edit),
                label: "Edit glob",
                sep: false,
                run: Box::new(|| {}),
            });
            for (stop, label) in [(true, "Stop watching"), (false, "Resume watching")] {
                let sub: Vec<MenuItem> = many
                    .iter()
                    .filter(|g| g.stopped != stop)
                    .map(|g| {
                        let g = g.clone();
                        MenuItem::new(g.pat()).on_select(move || set_glob_stopped(w, id, &g, stop))
                    })
                    .collect();
                if !sub.is_empty() {
                    out.push(Item {
                        sub: Some(sub),
                        label,
                        sep: false,
                        run: Box::new(|| {}),
                    });
                }
            }
        }
    }
    out
}

/// The dialog a Live Log Space opens when its Device asks the user something
/// while connecting (a password, a passphrase, a host key to trust, a
/// one-time code). Over the window, whichever tab is shown; Esc cancels.
pub fn sign_in_overlay(w: Ws) -> impl IntoElement {
    let devs = w.dev;
    let signin = w.live.signin;
    let asking = move || {
        signin.get().is_some_and(|n| {
            let rt = devs.rt_of(&n.device);
            rt.conn == crate::devices::Conn::Connecting
                && (rt.ask.is_some() || rt.host_key.is_some())
        })
    };
    when(asking, move || {
        let Some(name) = signin.get_untracked().map(|s| s.device) else {
            return view().into_element();
        };
        // Escape cancels, as the Cancel button does; a press on the scrim does not.
        let n = name.clone();
        let cancel_it: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
            if devs.rt_of(&n).host_key.is_some() {
                crate::devices::trust(w, &n, false);
            } else {
                crate::devices::answer(w, &n, None);
            }
        });
        let on_cancel = cancel_it.clone();
        let cancel = btn("Cancel", "signin-cancel").on_press(move || cancel_it());
        let card = dialog_card(size::DIALOG_MD)
            .test_id("live-sign-in")
            .on_press(|| {})
            .child(dialog_title(format!("Connect to {name}")))
            .child(note("This Log Space reads a file on this Device and cannot until you sign in.", NoteTone::Muted))
            .child(crate::devices::tab::sign_in(w, name))
            .child(dialog_foot(vec![cancel]));
        dialog(size::DIALOG_TOP, Scrim::new().inert().backdrop_id("live-sign-in-backdrop"), move || on_cancel(), card).into_element()
    })
}

/// What the status bar says of the Log Space shown, as text: the Live state
/// ("Live · prod-2", "Paused", "Reconnecting…"), "Static · 3 files", or "No
/// Log Space". Untracked (for the MCP Server's `get_state`).
pub fn state_label(w: Ws) -> String {
    untracked(|| {
        if let Some((_, _, info)) = super::shown(w) {
            return state_text(&info).0;
        }
        w.file.with(|f| match f {
            Some(f) => format!("Static · {}", plural(f.space.files.len(), "file")),
            None => "No Log Space".to_string(),
        })
    })
}
