//! The status bar of a Device's tab: what the user looks at and presses often while working in it.
//! At the left the connection (its state, with a menu: Connect, Reconnect, Disconnect, Settings), the
//! address (a press copies it) and its Port Forward rules (a menu of switches with the state of each); at the far
//! end the Transfers with their progress and, while the right dock is hidden, the button that shows it.
//!
//! It gives way by its own width (ADR-0050): under `Full` the speed goes; under `Medium` the address,
//! and a Transfer is its icon and percentage; at `Tight` the state is in short words (no latency).
//! While the note has a button the state is its dot.

use super::dock::dot_color;
use super::{Conn, DPanel, Retry, Transfer, View as DView};
use crate::files::paths::now_ms;
use crate::kit::overlay::{MENU_CARD_W, menu_check_row, menu_list, menu_popup_style, menu_row, menu_row_with, menu_sep, tip_live, tip_wrapped};
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::kit::{Appearance, key_label};
use crate::ws::*;
use log_core::device::{Device, Kind};
use log_core::remote::RuleState;
use log_core::units::format_bytes;
use nsh_base::{MenuEvent, menu, theme};
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::cell::Cell;
use std::time::Duration;

/// The status bar's connection dot, a notch bigger than `size::DOT` so its color reads at a glance.
const STATE_DOT: f32 = 8.0;
/// The most characters of a file's name beside its progress.
const NAME_CHARS: usize = 28;
/// How often the latency is read. It is measured at each keepalive; reading it asks the Device nothing.
const LATENCY_EVERY: Duration = Duration::from_secs(1);
/// How often the Port Forward rules are read: what each is doing (nothing is awaited).
const FORWARDS_EVERY: Duration = Duration::from_secs(1);
/// The most characters of a Port Forward rule in its menu, beside its state.
const RULE_CHARS: usize = 44;
/// A bar just started still shows a sliver.
const BAR_MIN: u8 = 2;

/// The address the status bar shows. An ADB Device that is any USB device (or any emulator) names
/// the phone it reached once connected: `adb · Any USB · Pixel 7 (R58N123ABC)`.
fn address_with_phone(d: &Device, conn: Conn) -> String {
    let phone = match (d.adb_any, conn) {
        (Some(any), Conn::On) => log_core::device::remote().adb_info(d).and_then(|i| i.phone).map(|p| (any, p)),
        _ => None,
    };
    match phone {
        Some((any, p)) => {
            let on = d.adb_server.on_words().map(|o| format!(" {o}")).unwrap_or_default();
            format!("adb · {} · {p}{on}", any.short_label())
        }
        None => d.address(),
    }
}

/// What the state says: in full, and in short words for a tight bar.
#[derive(Clone, PartialEq, Debug)]
struct State {
    conn: Conn,
    supported: bool,
    full: String,
    brief: String,
}

fn state_of(d: &Device, conn: Conn, latency: Option<u64>, retry: Retry) -> State {
    let supported = d.supported();
    let (full, brief) = match (supported, conn) {
        (false, _) => (format!("{} · not built yet", d.kind.label()), "Not built yet"),
        (_, Conn::On) => (latency.map_or("Connected".to_string(), |l| format!("Connected · {l} ms")), "Connected"),
        (_, Conn::Lost) => (super::lost_words(d, retry), "Connection lost"),
        (_, Conn::Connecting) => ("Connecting…".to_string(), "Connecting…"),
        (_, Conn::Off) => ("Not connected".to_string(), "Not connected"),
    };
    State { conn, supported, full, brief: brief.to_string() }
}

fn state_color(s: &State) -> AdaptiveColor {
    match (s.supported, s.conn) {
        (true, Conn::On) => theme().ok_text(),
        (true, Conn::Lost) => theme().warn_text(),
        _ => theme().hint(),
    }
}

/// What the Transfers of one Device (the status bar) or of several (the title bar) say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    Running,
    /// Ended well a moment ago.
    Done,
    /// Failed, and not seen in the Transfers panel yet.
    Failed,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Progress {
    pub(crate) phase: Phase,
    /// All up, all down, or `None`: both.
    pub(crate) up: Option<bool>,
    /// `app.log`, `3 files`, `Install shop.apk`.
    pub(crate) what: String,
    pub(crate) pct: u8,
    speed: Option<u64>,
    /// The Transfers it speaks of, by id (unique across Devices: one counter gives them).
    pub(crate) ids: Vec<u64>,
}

impl Progress {
    pub(crate) fn icon(&self) -> nsh_icon::Icon {
        match (self.phase, self.up) {
            (Phase::Done, _) => Lucide::Check,
            (Phase::Failed, _) => Lucide::CircleAlert,
            (_, Some(true)) => Lucide::Upload,
            (_, Some(false)) => Lucide::Download,
            (_, None) => Lucide::ArrowDownUp,
        }
    }

    /// The whole of it, for the tooltip and screen readers (with no number that ticks).
    pub(crate) fn said(&self) -> String {
        let doing = match (self.phase, self.up) {
            (Phase::Failed, _) => return self.what.clone(),
            (Phase::Running, Some(true)) => "Uploading",
            (Phase::Running, Some(false)) => "Downloading",
            (Phase::Running, None) => "Transferring",
            (Phase::Done, Some(true)) => "Uploaded",
            (Phase::Done, Some(false)) => "Downloaded",
            (Phase::Done, None) => "Transferred",
        };
        format!("{doing} {}", self.what)
    }

    /// The percentage, and the speed where there is room.
    pub(crate) fn numbers(&self, speed: bool) -> String {
        match self.speed.filter(|_| speed) {
            Some(b) => format!("{}% · {}/s", self.pct, format_bytes(b)),
            None => format!("{}%", self.pct),
        }
    }
}

/// How many files a Transfer is: a folder's, else one.
fn files_in(t: &Transfer) -> usize {
    t.files.map_or(1, |(_, n)| n)
}

fn what_of(ts: &[&Transfer]) -> String {
    match ts {
        [t] if t.remote.is_empty() => t.what.clone(),
        [t] => super::base(&t.remote),
        _ => plural(ts.iter().map(|t| files_in(t)).sum::<usize>(), "file"),
    }
}

/// The whole progress of `ts`: by bytes when every size is known, else the mean of theirs.
fn pct_of(ts: &[&Transfer]) -> u8 {
    let pct = if ts.iter().all(|t| t.total > 0) {
        let (done, total) = ts.iter().fold((0u128, 0u128), |(d, n), t| (d + u128::from(if t.finished { t.total } else { t.done.min(t.total) }), n + u128::from(t.total)));
        done * 100 / total.max(1)
    } else {
        ts.iter().map(|t| u128::from(t.pct())).sum::<u128>() / ts.len().max(1) as u128
    };
    pct.min(100) as u8
}

/// A failure not seen in its Transfers panel yet (`seen`: the Device's `fails_seen`).
fn unseen_failure(t: &Transfer, seen: &[u64]) -> bool {
    t.finished && !t.cancelled && t.error.is_some() && !seen.contains(&t.id)
}

/// The failures of `ts` not seen yet, as a bar says them.
pub(crate) fn failure(ts: &[&Transfer], seen: &[u64]) -> Option<Progress> {
    let ids: Vec<u64> = ts.iter().filter(|t| unseen_failure(t, seen)).map(|t| t.id).collect();
    (!ids.is_empty()).then(|| Progress { phase: Phase::Failed, up: None, what: format!("{} failed", plural(ids.len(), "transfer")), pct: 0, speed: None, ids })
}

/// What a bar shows of `said`, the Transfers it speaks of. They are among `all`, those its run is of (the status
/// bar: one Device's, both; the title bar: every Device's, but it does not speak of the Device shown).
/// `from` is the first Transfer of the run now going on: those of it that ended still count, so the percentage
/// does not fall as each file ends. It is forgotten once nothing of `all` runs.
pub(crate) fn progress(all: &[&Transfer], said: &[&Transfer], seen: &[u64], from: &Cell<Option<u64>>, now: u64) -> Option<Progress> {
    let first = all.iter().filter(|t| t.running()).map(|t| t.id).min();
    let start = match (from.get(), first) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    from.set(start);
    let good = |t: &&Transfer| !t.editing && !t.cancelled && t.error.is_none();
    let run: Vec<&Transfer> = said.iter().copied().filter(|t| start.is_some_and(|s| t.id >= s)).filter(good).collect();
    let up = |ts: &[&Transfer]| ts.first().map(|t| t.up).filter(|up| ts.iter().all(|t| t.up == *up));
    let ids = |ts: &[&Transfer]| ts.iter().map(|t| t.id).collect::<Vec<_>>();
    if said.iter().any(|t| t.running()) {
        let speeds: Vec<u64> = said.iter().filter(|t| t.running() && !t.waiting).filter_map(|t| t.speed(now)).collect();
        return Some(Progress { phase: Phase::Running, up: up(&run), what: what_of(&run), pct: pct_of(&run), speed: (!speeds.is_empty()).then(|| speeds.iter().sum()), ids: ids(&run) });
    }
    let over = || {
        if first.is_none() {
            from.set(None);
        }
    };
    if let Some(failed) = failure(said, seen) {
        over();
        return Some(failed);
    }
    if said.iter().any(|t| t.fresh) {
        let ended: Vec<&Transfer> = if run.is_empty() { said.iter().copied().filter(|t| t.fresh).collect() } else { run };
        return Some(Progress { phase: Phase::Done, up: up(&ended), what: what_of(&ended), pct: 100, speed: None, ids: ids(&ended) });
    }
    over();
    None
}

/// A press on what a bar says of Transfers: the right dock of `name`'s tab shows them.
pub(crate) fn show_transfers(w: Ws, name: &str) {
    w.dev.update(name, |rt| {
        rt.dock = true;
        rt.panel = DPanel::Transfers;
        rt.view = DView::Shell;
    });
    w.dock_front.set(Dock::Right);
}

/// A menu that opens upwards from an item of the bar.
fn bar_menu(open: Signal<bool>, width: f32, trigger: View, list: View) -> View {
    view().flex_none().child(
        menu()
            .open(move || Some(open.get()))
            .on_open_change(move |e: &MenuEvent| {
                if let MenuEvent::OpenChange(now, _) = e {
                    open.set(*now);
                }
            })
            .placement(Placement::Top)
            .align(Align::Start)
            .offset(Points(sp::XS))
            .popup_style(menu_popup_style(width))
            .trigger(trigger)
            .child(list),
    )
}

/// The rows of the state's menu: what can be done to the connection now, then Device Settings.
fn state_menu(w: Ws, name: String, conn: Memo<Conn>) -> View {
    let devs = w.dev;
    menu_list("dev-state-menu").child(dynamic(move || {
        let Some(d) = devs.get(&name) else { return view() };
        let conn = conn.get();
        let mut v = view();
        let act = |go: fn(Ws, &str)| {
            let n = name.clone();
            move || go(w, &n)
        };
        if d.supported() {
            v = match conn {
                Conn::Off => v.child(menu_row("Connect", "", false, false, "dev-m-connect", act(super::open))),
                Conn::Lost => v.child(menu_row("Retry now", "", false, false, "dev-m-reconnect", act(super::open))),
                Conn::On => v.child(menu_row("Reconnect", "", false, false, "dev-m-reconnect", act(|w, n| super::end_shell(w, n, super::End::Reconnect)))),
                Conn::Connecting => v,
            };
            if conn != Conn::Off {
                let label = if conn == Conn::Connecting { "Cancel" } else { "Disconnect" };
                let rules = devs.rt_with(&name, |rt| rt.rules.len());
                let go = act(|w, n| super::end_shell(w, n, super::End::Disconnect));
                // The rules hold the connection: they go with it, which the row says.
                v = v.child(if rules > 0 {
                    menu_row_with(label, format!("Also turns off {}", plural(rules, "port forward")), "", false, false, "dev-m-disconnect", go)
                } else {
                    menu_row(label, "", false, false, "dev-m-disconnect", go)
                });
            }
            v = v.child(menu_sep());
        }
        let in_settings = devs.rt_with(&name, |rt| rt.view) == DView::Settings;
        let label = match (in_settings, d.kind.has_shell()) {
            (false, _) => "Device Settings",
            (true, true) => "Back to Shell",
            (true, false) => "Back to what is read",
        };
        let n = name.clone();
        v.child(menu_row(label, "", false, false, "dev-m-settings", move || devs.update(&n, |rt| rt.view = if in_settings { DView::Shell } else { DView::Settings })))
    }))
}

/// The Port Forward rules of a Device that has some: how many are on, colored when one failed or waits,
/// and a menu that switches each and says what it is doing.
fn forwards_chip(w: Ws, name: String, short: Memo<bool>) -> View {
    let devs = w.dev;
    let n = name.clone();
    set_interval(FORWARDS_EVERY, move || super::forwards::refresh(w, &n));
    let open = signal(false);
    let n = name.clone();
    let on = computed(move || devs.rt_with(&n, |rt| rt.rules.iter().filter(|(_, s)| !matches!(s, RuleState::Failed(_))).count()));
    let n = name.clone();
    let worst = computed(move || {
        let tones: Vec<NoteTone> = devs.get(&n).map(|d| d.forwards.iter().map(|f| super::forwards::state_of(w, &n, &f.id).1).collect()).unwrap_or_default();
        [NoteTone::Error, NoteTone::Warn].into_iter().find(|t| tones.contains(t))
    });
    let n = name.clone();
    let shown = computed(move || devs.get(&n).is_some_and(|d| !d.forwards.is_empty()));
    view().flex_none().child(when(move || shown.get(), move || {
        let words = move || match (short.get(), on.get()) {
            (true, k) => k.to_string(),
            (false, 0) => "Forwards".to_string(),
            (false, k) => plural(k, "forward"),
        };
        let said = move || {
            let more = match worst.get() {
                Some(NoteTone::Error) => ", one failed",
                Some(_) => ", one is waiting",
                None => "",
            };
            SharedString::from(format!("Port forwards: {} on{more}", on.get()))
        };
        let trigger = btn(move || SharedString::from(words()), "dev-fwd-chip")
            .appearance(Appearance::Subtle)
            .size(BtnSize::Xs)
            .icon(Lucide::ArrowLeftRight)
            .label_color(move || worst.get().map_or(theme().fg_2(), NoteTone::color))
            .name(said)
            .popup(move || open.get())
            .face()
            .tooltip(tip_live(said));
        let n = name.clone();
        let list = menu_list("dev-fwd-menu").child(dynamic(move || {
            let Some(d) = devs.get(&n) else { return view() };
            d.forwards.iter().fold(view(), |v, f| {
                let (id, id2, n1, n2) = (f.id.clone(), f.id.clone(), n.clone(), n.clone());
                let (n3, id3) = (n.clone(), f.id.clone());
                let label = if f.label.trim().is_empty() { f.summary() } else { format!("{} · {}", f.label.trim(), f.summary()) };
                let checked = move || devs.rt_with(&n1, |rt| rt.rules.iter().any(|(r, _)| r == &id) || rt.rules_pending.contains(&id));
                let state = computed(move || super::forwards::state_of(w, &n3, &id3));
                let words = move || SharedString::from(state.with(|s| s.0.clone()));
                v.child(
                    menu_check_row(cut_middle(&label, RULE_CHARS), checked, &format!("dev-fwd-m-{}", f.id), move || super::forwards::toggle(w, &n2, &id2))
                        .accessibility_description(words)
                        .child(ui(words).min_w(px(0.0)).flex_shrink(1.0).truncate().text_color(move || state.with(|s| s.1.color())).tooltip(tip_wrapped(words))),
                )
            })
        }));
        bar_menu(open, size::DIALOG_MD, trigger, list)
    }))
}

/// The Transfers while the panel that lists them is not on screen; a press opens it.
fn transfers_item(w: Ws, name: String, width: BarWidth, hidden: Memo<bool>) -> View {
    let devs = w.dev;
    let from = Cell::new(None);
    let n = name.clone();
    let now = computed(move || {
        devs.rt_with(&n, |rt| {
            let all: Vec<&Transfer> = rt.transfers.iter().collect();
            progress(&all, &all, &rt.fails_seen, &from, now_ms())
        })
    });
    let phase = computed(move || if hidden.get() { None } else { now.with(|p| p.as_ref().map(|p| p.phase)) });
    let (no_speed, compact) = (width.below(BarTier::Full), width.below(BarTier::Medium));
    // The panel shows them: what failed is seen. A Retry that fails again is a new failure.
    let n = name.clone();
    effect(move || {
        let failed = devs.rt_with(&n, |rt| rt.transfers.iter().filter(|t| t.finished && t.error.is_some()).map(|t| t.id).collect::<Vec<_>>());
        let panel = hidden.get();
        untracked(|| {
            let seen = devs.rt_with(&n, |rt| rt.fails_seen.clone());
            let next: Vec<u64> = failed.into_iter().filter(|id| panel || seen.contains(id)).collect();
            if next != seen {
                devs.update(&n, |rt| rt.fails_seen = next);
            }
        });
    });
    view().flex_none().child(dynamic(move || {
        let Some(phase) = phase.get() else { return view() };
        let (short, n) = (compact.get(), name.clone());
        let running = phase == Phase::Running;
        let get = move |f: &dyn Fn(&Progress) -> String| now.with(|p| SharedString::from(p.as_ref().map(f).unwrap_or_default()));
        let label = move || {
            get(&|p| match (short, p.phase) {
                (true, Phase::Running) => p.numbers(false),
                (true, _) => String::new(),
                (false, Phase::Done) => cut_middle(&p.said(), NAME_CHARS + "Downloaded ".len()),
                (false, _) => cut_middle(&p.what, NAME_CHARS),
            })
        };
        let said = move || get(&|p| p.said());
        let color = move || match phase {
            Phase::Running => theme().fg_2(),
            Phase::Done => theme().ok_text(),
            Phase::Failed => theme().destructive,
        };
        let mut chip = btn(label, "dev-xchip").appearance(Appearance::Subtle).size(BtnSize::Xs).label_color(color).name(move || SharedString::from(format!("{} — show Transfers", said()))).media(move || {
            view().child(dynamic(move || {
                let mark = now.with(|p| p.as_ref().map_or(Lucide::ArrowDownUp, Progress::icon));
                icon(mark, size::ICON_SM).text_color(if phase == Phase::Running { theme().primary } else { color() })
            }))
        });
        if running && !short {
            chip = chip.tail(move || {
                let bar = live_loading_bar("dev-xbar", move || now.with(|p| p.as_ref().map_or(0, |p| p.pct)), BAR_MIN, false, said);
                view()
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(view().relative().w_16().h_0p5().child(bar))
                    .child(ui(move || get(&|p| p.numbers(!no_speed.get()))).text_color(theme().fg_2()).test_id("dev-xnumbers"))
            });
        }
        chip.on_press(move || show_transfers(w, &n))
        .tooltip(tip_live(move || get(&|p| if p.phase == Phase::Running { format!("{} · {}", p.said(), p.numbers(true)) } else { p.said() })))
    }))
}

pub fn status_bar(w: Ws, name: String, toast: AnyElement) -> View {
    let Ws { left, dev: devs, .. } = w;
    let width = BarWidth::new(w.toast_has_button());
    // In the order they give way; what stays at every tier: the docks and the state.
    let no_addr = width.below(BarTier::Medium);
    let tight = width.below(BarTier::Narrow);
    let noted = width.noted();

    // The round trip is measured on the connection; the bar only reads the last one.
    let n = name.clone();
    set_interval(LATENCY_EVERY, move || {
        if devs.rt_with(&n, |rt| rt.conn) != Conn::On {
            return;
        }
        let Some(ms) = devs.get(&n).and_then(|d| log_core::device::remote().latency(&d)) else { return };
        if devs.rt_with(&n, |rt| rt.latency) != Some(ms) {
            devs.update(&n, |rt| rt.latency = Some(ms));
        }
    });

    // The bar reads the Device's runtime state through memos of what it shows: a transfer chunk,
    // a cwd tick or another Device's write makes no item again.
    let n = name.clone();
    let state = computed(move || {
        let (conn, latency, retry) = devs.rt_with(&n, |rt| (rt.conn, rt.latency, rt.retry));
        devs.get(&n).map(|d| state_of(&d, conn, latency, retry))
    });
    let conn = computed(move || state.with(|s| s.as_ref().map_or(Conn::Off, |s| s.conn)));
    let n = name.clone();
    let address = computed(move || devs.get(&n).map(|d| address_with_phone(&d, conn.get())).unwrap_or_default());

    let open = signal(false);
    let n = name.clone();
    let state_item = dynamic(move || {
        let full = move || state.with(|s| SharedString::from(s.as_ref().map(|s| s.full.clone()).unwrap_or_default()));
        let mark = move || view().child(dynamic(move || dot(dot_color(conn.get()), STATE_DOT)));
        // The words change in place, so a new latency closes no menu.
        let face = if noted.get() {
            ibtn(Lucide::ChevronDown, "", "dev-state").size(BtnSize::Xs).no_tip()
        } else {
            btn(move || if tight.get() { state.with(|s| SharedString::from(s.as_ref().map(|s| s.brief.clone()).unwrap_or_default())) } else { full() }, "dev-state")
                .appearance(Appearance::Subtle)
                .size(BtnSize::Xs)
                .label_color(move || state.with(|s| s.as_ref().map_or(theme().hint(), state_color)))
                .icon(Lucide::ChevronDown)
                .icon_position(IconPosition::After)
        };
        let trigger = face.name(full).media(mark).popup(move || open.get()).face().tooltip(tip_live(move || SharedString::from(format!("{} · {}", full(), address.get()))));
        bar_menu(open, MENU_CARD_W, trigger, state_menu(w, n.clone(), conn))
    });
    let n = name.clone();
    // Cut with "…" while it shows.
    let addr = when(move || !no_addr.get(), move || {
        let n = n.clone();
        btn(move || SharedString::from(address.get()), "dev-addr")
            .appearance(Appearance::Subtle)
            .size(BtnSize::Xs)
            .cut()
            .label_color(|| theme().faint())
            .name(move || SharedString::from(format!("Copy the address: {}", address.get())))
            .tip("Copy the address")
            .on_press(move || super::copy_address(w, &n))
    });

    let n = name.clone();
    let shape = computed(move || devs.rt_with(&n, |rt| (rt.view, rt.dock, rt.panel)));
    let n = name.clone();
    let files = computed(move || devs.get(&n).is_some_and(|d| d.supported() && d.kind.has_files()));
    // The Transfers panel is on screen (or this Device has none): the bar says nothing of them.
    let listed = computed(move || {
        let (vw, dock_on, panel) = shape.get();
        !files.get() || (dock_on && !w.dock_hidden.get().1 && panel == DPanel::Transfers && vw != DView::Settings)
    });
    let n = name.clone();
    // In the corner where the dock's own hide button sits while it shows.
    let show_dock = when(
        move || {
            let (vw, dock_on, _) = shape.get();
            (!dock_on || w.dock_hidden.get().1) && vw != DView::Settings && files.get()
        },
        move || {
            let n = n.clone();
            dock_btn(Lucide::PanelRight, format!("Show the right dock: Files, Transfers  {}", key_label("mod+alt+b")), "dev-show-dock", false).on_press(move || {
                devs.update(&n, |rt| rt.dock = true);
                w.dock_front.set(Dock::Right);
            })
        },
    );
    let ssh = devs.get(&name).is_some_and(|d| d.kind == Kind::Ssh);
    let mut at_left = view().child(state_item).child(addr);
    if ssh {
        at_left = at_left.child(forwards_chip(w, name.clone(), no_addr));
    }
    let at_right = view().child(transfers_item(w, name, width, listed)).child(show_dock);
    let panels = [LeftPanel::Spaces, LeftPanel::Devices, LeftPanel::Commands];
    view().flex_none().child(status_frame("statusbar-device", left, panels, move || w.dock_hidden.get().0, width, Some(at_left), toast, Some(at_right)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar that speaks of all the Transfers of its run.
    fn progress<T: std::borrow::Borrow<Transfer>>(all: &[T], seen: &[u64], from: &Cell<Option<u64>>, now: u64) -> Option<Progress> {
        let all: Vec<&Transfer> = all.iter().map(std::borrow::Borrow::borrow).collect();
        super::progress(&all, &all, seen, from, now)
    }

    fn t(id: u64, up: bool, done: u64, total: u64) -> Transfer {
        Transfer { id, up, done, total, remote: format!("/var/log/{id}.log"), ..Transfer::default() }
    }
    fn ended(t: Transfer) -> Transfer {
        Transfer { finished: true, fresh: true, ..t }
    }

    #[test]
    fn one_file_is_named_and_many_are_counted() {
        let from = Cell::new(None);
        let one = progress(&[t(1, false, 62, 100)], &[], &from, 0).unwrap();
        assert_eq!((one.phase, one.up, one.what.as_str(), one.pct), (Phase::Running, Some(false), "1.log", 62));
        assert_eq!(one.said(), "Downloading 1.log");
        let folder = Transfer { files: Some((0, 3)), ..t(2, true, 0, 100) };
        let both = progress(&[t(1, false, 100, 100), folder], &[], &from, 0).unwrap();
        assert_eq!((both.up, both.what.as_str(), both.pct), (None, "4 files", 50));
    }

    #[test]
    fn the_percentage_does_not_fall_as_a_file_ends() {
        let from = Cell::new(None);
        let old = Transfer { fresh: false, ..ended(t(1, true, 900, 900)) };
        assert_eq!(progress(&[old.clone(), t(2, true, 90, 100), t(3, true, 0, 100)], &[], &from, 0).unwrap().pct, 45);
        let next = progress(&[old.clone(), ended(t(2, true, 100, 100)), t(3, true, 0, 100)], &[], &from, 0).unwrap();
        assert_eq!((next.pct, next.what.as_str()), (50, "2 files"), "the file that ended still counts, one of an earlier run does not");
        let done = progress(&[old.clone(), ended(t(2, true, 100, 100)), ended(t(3, true, 100, 100))], &[], &from, 0).unwrap();
        assert_eq!((done.phase, done.said().as_str()), (Phase::Done, "Uploaded 2 files"));
        assert_eq!(progress(&[old], &[], &from, 0), None);
        assert_eq!(from.get(), None, "the next run starts afresh");
    }

    #[test]
    fn a_failure_stays_until_seen_and_a_cancel_says_nothing() {
        let from = Cell::new(None);
        let bad = Transfer { finished: true, error: Some("No space".into()), ..t(1, true, 5, 10) };
        assert_eq!(progress(&[bad.clone()], &[], &from, 0).unwrap().what, "1 transfer failed");
        assert_eq!(progress(&[bad], &[1], &from, 0), None);
        assert_eq!(progress(&[Transfer { finished: true, cancelled: true, ..t(2, true, 5, 10) }], &[], &from, 0), None);
    }

    #[test]
    fn several_devices_are_one_sum() {
        let from = Cell::new(None);
        let (a, b) = (vec![t(1, false, 100, 100)], vec![t(2, false, 0, 300)]);
        let all: Vec<&Transfer> = a.iter().chain(&b).collect();
        let both = progress(&all, &[], &from, 0).unwrap();
        assert_eq!((both.what.as_str(), both.pct, both.ids), ("2 files", 25, vec![1, 2]));
        let bad = Transfer { finished: true, error: Some("No space".into()), ..t(3, true, 5, 10) };
        assert_eq!(progress(&[&bad], &[], &Cell::new(None), 0).unwrap().ids, vec![3]);
    }

    #[test]
    fn retrying_is_said_only_while_another_try_comes() {
        let d = Device::new("prod-2", Kind::Ssh);
        assert_eq!(state_of(&d, Conn::Lost, None, Retry::Waiting).full, "Connection lost · retrying");
        assert_eq!(state_of(&d, Conn::Lost, None, Retry::Stopped).full, "Connection lost · stopped retrying");
        assert_eq!(state_of(&d, Conn::On, None, Retry::default()).full, "Connected", "no round trip measured yet");
        assert_eq!(state_of(&d, Conn::On, Some(38), Retry::default()).full, "Connected · 38 ms");
    }
}
