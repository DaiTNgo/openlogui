//! Device Settings: the Logcat defaults and Default app.

use crate::devices::settings::REVEAL_WAIT_MS;
use crate::devices::settings::chip_pill;
use crate::devices::settings::chip_x;
use crate::devices::settings::section_help;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_icon_lucide::Lucide;
use super::form::draft;
use super::form::edit;
use super::form::form_shown;

thread_local! {
    /// "Logcat settings…" of Files asked for the form to show its Logcat part when it is built.
    pub(super) static REVEAL_LOGCAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The next form built scrolls to its Logcat part ("Logcat settings…" of the Logcat row in Files).
pub(in crate::devices) fn reveal_logcat_when_built() {
    REVEAL_LOGCAT.with(|r| r.set(true));
}

/// The Logcat's defaults: the buffers a Logcat reads when none are chosen
/// (at least one ticked), and the default app.
pub(super) fn logcat_defaults(v: View, w: Ws, n: &str) -> View {
    use crate::devices::adb_app::BUFFERS;
    let name = n.to_string();
    let ticks = dynamic(move || {
        let d = draft(w, &name).unwrap_or_else(|| Device::new(&name, Kind::Adb));
        let now: Vec<String> = if d.logcat_buffers.is_empty() { log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect() } else { d.logcat_buffers.clone() };
        let mut row = view().flex_row().flex_wrap().gap_1p5().test_id("set-adb-buffers");
        for b in BUFFERS {
            let on = now.iter().any(|x| x == b);
            let (n, now) = (name.clone(), now.clone());
            let flip = press_of(move || {
                        let mut next = now.clone();
                        if let Some(i) = next.iter().position(|x| x == b) {
                            if next.len() == 1 {
                                return;
                            }
                            next.remove(i);
                        } else {
                            next.push(b.to_string());
                        }
                        let ordered: Vec<String> = BUFFERS.iter().filter(|x| next.iter().any(|y| y == *x)).map(|s| s.to_string()).collect();
                        let defaults: Vec<String> = log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect();
                        edit(w, &n, move |d| d.logcat_buffers = if ordered == defaults { Vec::new() } else { ordered });
            });
            row = row.child(
                row_btn()
                    .gap_1()
                    .px_1p5()
                    .py_1()
                    .label(format!("Read the {b} buffer"))
                    .test_id(&format!("set-adb-buffer-{b}"))
                    .on_press(run_of(&flip))
                    .child(checkbox_in_row(on, size::ICON, theme().primary, Lucide::Check, format!("Read the {b} buffer"), &flip))
                    .child(mono(b).text_xs().text_color(theme().fg_2())),
            );
        }
        row
    });
    // Where "Logcat settings…" of Files brings the page to.
    let at = element_ref();
    if REVEAL_LOGCAT.with(|r| r.replace(false)) {
        let at = at.clone();
        set_timeout(std::time::Duration::from_millis(REVEAL_WAIT_MS), move || at.reveal(nsh_core::RevealOptions::default().vertical(nsh_core::ScrollAlignment::Nearest).animated(false)));
    }
    // Advanced… (folded unless the Device has options): what a new Logcat of it starts with.
    use crate::devices::logcat_advanced as adv_ui;
    let adv = adv_ui::AdvState::new();
    if let Some(d) = draft(w, n) {
        adv.load(&d.logcat_advanced);
        adv.open.set(!d.logcat_advanced.is_default());
    }
    // The fields follow the draft (a Revert puts the saved options back); what is typed stays while the draft says the same.
    let nf = n.to_string();
    effect(move || {
        let Some(d) = draft(w, &nf) else { return };
        if d.logcat_advanced != adv.get_untracked() {
            adv.load(&d.logcat_advanced);
        }
    });
    // The Default app is greyed, never hidden, while the layout has no pid on its lines.
    let na = n.to_string();
    let app = adv_ui::app_greyed(adv, "set-adb-app", move || default_app(w, &na));
    let nb = n.to_string();
    let blocked = dynamic(move || {
        let apps = draft(w, &nb).map(|d| d.apps()).unwrap_or_default();
        match adv_ui::apps_need_pid(&adv.get(), &apps) {
            Some(why) => view().pt_1().test_id("set-adb-blocked").child(text(why).font_family(sans()).text_xs().text_color(theme().destructive)),
            None => view(),
        }
    });
    let nr = n.to_string();
    let window = w.set.prefs().with_untracked(|p| p.live_window()).min(u32::MAX as usize) as u32;
    let nc = n.to_string();
    let advanced = adv_ui::part(
        adv,
        "set-adb-adv",
        adv_ui::Reads::of(w, n),
        move |a: &log_core::adb::advanced::LogcatAdvanced| {
            let buffers = draft(w, &nr).map(|d| d.logcat().buffers_arg()).unwrap_or_else(|| log_core::device::LogcatSpec::default().buffers_arg());
            adv_ui::runs_line(&buffers, window, a)
        },
        move || {
            let a = adv.get_untracked();
            edit(w, &nc, move |d| d.logcat_advanced = a);
        },
    );
    v.child(section_help("Logcat", "Logcat shows only these apps' lines when opened. Leave empty for every app.").element_ref(&at).test_id("set-adb-logcat"))
        .child(ticks)
        .child(view().pt_2().child(app))
        .child(blocked)
        .child(view().pt_1p5().child(advanced))
}

/// How many of the device's apps the Default app field offers at once.
pub(super) const APPS_SUGGESTED: usize = 8;

/// What the Default app field knows of the apps on the device the form points at.
#[derive(Clone, PartialEq)]
pub(super) enum Apps {
    /// Not asked yet: the field asks when it is focused or typed in.
    Idle,
    Asking,
    Found(Vec<String>),
    Failed(String),
}

/// The Default app field: the apps chosen as chips (stored as the Device Variable `package`,
/// comma-separated, the first one used by the Android commands), a field to type one more (a
/// comma, a space or Enter takes it), and the device's apps, third-party first, filtered as typed.
/// The apps are read from the device the form points at (its serial or address), once per
/// target: an unreachable device says so quietly and typing still works.
pub(super) fn default_app(w: Ws, n: &str) -> View {
    use log_core::device::adb::parse_packages;
    let name = n.to_string();
    let typed = signal(String::new());
    let lookup: Signal<(String, Apps)> = signal((String::new(), Apps::Idle));
    let add = {
        let name = name.clone();
        move |apps: Vec<String>| {
            edit(w, &name, move |d| {
                let mut all = d.apps();
                for a in apps {
                    if !all.contains(&a) {
                        all.push(a);
                    }
                }
                d.set_app(&all.join(", "));
            })
        }
    };
    let ask = {
        let name = name.clone();
        move |retry: bool| {
            let Some(d) = draft(w, &name) else { return };
            let at = format!("{}|{}|{}", d.adb_serial.trim(), d.host.trim(), d.port);
            let (was, state) = lookup.get_untracked();
            if was == at && state != Apps::Idle && (!retry || !matches!(state, Apps::Failed(_))) {
                return;
            }
            lookup.set((at.clone(), Apps::Asking));
            let name = name.clone();
            w.root.run(|| {
                spawn(async move {
                    let r = blocking(move || log_core::device::remote().draft_packages(&d)).await.unwrap_or_else(|e| Err(e.to_string()));
                    if !form_shown(w, &name) || lookup.with_untracked(|l| l.0 != at) {
                        return;
                    }
                    lookup.set((at, match r {
                        Ok(apps) => Apps::Found(apps),
                        Err(e) => Apps::Failed(e),
                    }));
                })
            });
        }
    };
    let chips = {
        let name = name.clone();
        dynamic(move || {
            let d = draft(w, &name).unwrap_or_else(|| Device::new(&name, Kind::Adb));
            let mut row = view().flex_row().flex_wrap().gap_1p5().items_center().test_id("set-adb-apps");
            for a in d.apps() {
                let (n, gone) = (name.clone(), a.clone());
                row = row.child(chip_pill(view()).test_id(&format!("set-adb-app-chip-{a}")).child(mono(a.clone()).text_xs().text_color(theme().fg_2())).child(chip_x(
                    &format!("Remove {a}"),
                    &format!("set-adb-app-x-{a}"),
                    move || {
                        edit(w, &n, |d| {
                            let rest: Vec<String> = d.apps().into_iter().filter(|x| x != &gone).collect();
                            d.set_app(&rest.join(", "));
                        })
                    },
                )));
            }
            row
        })
    };
    let (add_typed, add_submit, add_pick) = (add.clone(), add.clone(), add);
    let (ask_focus, ask_typed) = (ask.clone(), ask);
    let field = input()
        .flex_1()
        .h(px(size::SMALL_BAR_H))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .font_family(crate::kit::mono_family())
        .text_xs()
        .placeholder("Add an app")
        .label("Default app")
        .value(typed)
        .on_focus(move || ask_focus(true))
        .on_change(move |s: &str| {
            if s.ends_with(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
                let apps = parse_packages(s);
                if !apps.is_empty() {
                    add_typed(apps);
                    typed.set(String::new());
                    return;
                }
            }
            typed.set(s.to_string());
            ask_typed(false);
        })
        .on_submit(move |s: &str| {
            let apps = parse_packages(s);
            if !apps.is_empty() {
                add_submit(apps);
            }
            typed.set(String::new());
        })
        .test_id("set-adb-app");
    let hints = {
        let name = name.clone();
        dynamic(move || {
            let note = |t: String| text(t).font_family(sans()).text_xs().text_color(theme().hint());
            match lookup.get().1 {
                Apps::Idle => view(),
                Apps::Asking => view().child(note("Looking for its apps…".to_string())),
                Apps::Failed(e) => view().test_id("set-adb-app-unreachable").child(note(format!("Its apps could not be listed: {e}. Type a package name."))),
                Apps::Found(all) => {
                    let have = draft(w, &name).map(|d| d.apps()).unwrap_or_default();
                    let rest: Vec<String> = all.into_iter().filter(|a| !have.contains(a)).collect();
                    let mut found = view().flex_row().flex_wrap().gap_1().test_id("set-adb-app-found");
                    for app in crate::devices::adb_app::suggestions(&rest, &typed.get(), APPS_SUGGESTED) {
                        let (add, a) = (add_pick.clone(), app.clone());
                        found = found.child(
                            row_btn()
                                .h(px(size::BTN_SM))
                                .px_2()
                                .rounded_md()
                                .bg(soft_ground(false))
                                .label(format!("Add {app}"))
                                .test_id(&format!("set-adb-app-pick-{app}"))
                                .on_press(move || {
                                    add(vec![a.clone()]);
                                    typed.set(String::new());
                                })
                                .child(mono(app).text_xs().text_color(theme().fg_2())),
                        );
                    }
                    found
                }
            }
        })
    };
    view().gap_1().child(ui("Default app").text_xs().text_color(theme().muted_foreground)).child(chips).child(field).child(hints)
}
