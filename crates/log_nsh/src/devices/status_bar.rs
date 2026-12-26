//! The status bar of a Device's tab: what the user looks at and presses often while working in it.
//! At the left the connection (its state, with a menu: Connect, Reconnect, Disconnect, Settings), the
//! address (a press copies it) and its Port Forward rules (a menu of switches with the state of each); at the far
//! end the Transfers with their progress and, while the right dock is hidden, the button that shows it.
//!
//! It gives way by its own width (ADR-0050): under `Full` the speed goes; under `Medium` the address,
//! and a Transfer is its icon and percentage; at `Tight` the state is in short words (no latency).
//! While the note has a button the state is its dot.

use super::dock::dot_color;
use super::progress::{Phase, Progress, progress};
use super::transfers_chip::{chip_label, chip_mark, show_transfers, transfers_chip};
use super::{Conn, DPanel, Retry, Transfer, View as DView};
use crate::files::paths::now_ms;
use crate::kit::overlay::{MENU_CARD_W, menu_check_row, menu_list, menu_popup_style, menu_row, menu_row_with, menu_sep, tip_live, tip_wrapped};
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::kit::{Appearance, key_label};
use crate::ws::*;
use log_core::device::Device;
use log_core::remote::RuleState;
use nsh_base::{MenuEvent, menu, theme};
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::cell::Cell;
use std::time::Duration;

/// The status bar's connection dot, a notch bigger than `size::DOT` so its color reads at a glance.
const STATE_DOT: f32 = 8.0;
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
        (Some(any), Conn::On) => log_core::device::remote().android(d).and_then(|a| a.adb_info(d)).and_then(|i| i.phone).map(|p| (any, p)),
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
                Conn::On => v.child(menu_row("Reconnect", "", false, false, "dev-m-reconnect", act(|w, n| super::end_shell(w, n, super::End::Reconnect, super::EndFrom::State)))),
                Conn::Connecting => v,
            };
            if conn != Conn::Off {
                let label = if conn == Conn::Connecting { "Cancel" } else { "Disconnect" };
                let rules = devs.rt_with(&name, |rt| rt.rules.len());
                let go = act(|w, n| super::end_shell(w, n, super::End::Disconnect, super::EndFrom::State));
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
    let words = computed(move || now.with(|p| p.as_ref().map(Progress::said).unwrap_or_default()));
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
        let label = move || get(&|p| chip_label(p, short));
        let said = move || get(&|p| p.said());
        let mut chip = btn(label, "dev-xchip").size(BtnSize::Xs);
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
        transfers_chip(chip, phase, chip_mark, now, words, move || show_transfers(w, &n))
    }))
}

/// `here`: the window it is in (None: the main one, whose left dock it has the buttons of).
pub fn status_bar(w: Ws, name: String, here: Option<u32>, toast: AnyElement) -> View {
    let Ws { left, dev: devs, .. } = w;
    let width = BarWidth::new(w.toast_has_button(here));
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
        let Some(ms) = devs.get(&n).and_then(|d| log_core::device::remote().connection(&d).and_then(|c| c.latency(&d))) else { return };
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
    let n = name.clone();
    let yields = computed(move || super::conn::dock_yields(w, &n));
    let listed = computed(move || {
        let (vw, dock_on, panel) = shape.get();
        !files.get() || (dock_on && !yields.get() && panel == DPanel::Transfers && vw != DView::Settings)
    });
    let n = name.clone();
    // In the corner where the dock's own hide button sits while it shows.
    let show_dock = when(
        move || {
            let (vw, dock_on, _) = shape.get();
            (!dock_on || yields.get()) && vw != DView::Settings && files.get()
        },
        move || {
            let n = n.clone();
            dock_btn(Lucide::PanelRight, format!("Show the right dock: Files, Transfers  {}", key_label("mod+alt+b")), "dev-show-dock", false).on_press(move || {
                devs.update(&n, |rt| rt.dock = true);
                super::conn::dock_asked(w, &n);
            })
        },
    );
    let ssh = devs.get(&name).is_some_and(|d| d.kind.has_forwards());
    // Disconnect and Reconnect ask above the state, whose menu held them.
    let state_at = element_ref();
    let mut at_left = view().child(view().flex_none().element_ref(&state_at).child(state_item).child(super::ending_at(w, &name, super::EndFrom::State, state_at))).child(addr);
    if ssh {
        at_left = at_left.child(forwards_chip(w, name.clone(), no_addr));
    }
    let at_right = view().child(transfers_item(w, name, width, listed)).child(show_dock);
    let panels = here.is_none().then_some([LeftPanel::Spaces, LeftPanel::Devices, LeftPanel::Commands]);
    view().flex_none().child(status_frame("statusbar-device", left, panels, move || w.dock_hidden.get().0, w.palette.keymap(), width, Some(at_left), toast, Some(at_right)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::Kind;

    #[test]
    fn retrying_is_said_only_while_another_try_comes() {
        let d = Device::new("prod-2", Kind::Ssh);
        assert_eq!(state_of(&d, Conn::Lost, None, Retry::Waiting).full, "Connection lost · retrying");
        assert_eq!(state_of(&d, Conn::Lost, None, Retry::Stopped).full, "Connection lost · stopped retrying");
        assert_eq!(state_of(&d, Conn::On, None, Retry::default()).full, "Connected", "no round trip measured yet");
        assert_eq!(state_of(&d, Conn::On, Some(38), Retry::default()).full, "Connected · 38 ms");
    }
}
