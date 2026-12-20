//! The Settings tab: a left list of pages with "Search settings" on top, and
//! on the right the page (or every setting the search finds, each with its
//! page). A row has the setting's name, where it applies, one sentence of
//! help, ↺ back to the default, and its control: a switch, a number with its
//! unit, or a row of choices. Changes apply at once and are kept in the
//! config folder (`prefs`). Keymap lists every Command with its Shortcuts
//! (`log_core::keymap`); Log Formats lists the library with Edit…; Plugins
//! lists the Reader Plugins (`plugins_ui`); Terminal commands lists the
//! built-in / commands.

use nsh_icon_lucide::Lucide;
use crate::colors;
use crate::formats;
use crate::kit::*;
use nsh_base::theme;
use crate::prefs::{self, Def, Kind, Prefs, SetPage};
use crate::state::*;
use log_core::keymap::{Command, Keymap, Shortcut};
use nsh_core::element::input;
use nsh_core::keyboard::{KeyCapture, KeyEvent};
use nsh_core::prelude::*;
use crate::tokens::AppTheme;
use nsh_core::{AccessibilityRole, AccessibilityState, Checked};
use nsh_core::element::ElementRef;

/// The state of the Settings tab, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct SettingsState {
    pub prefs: Signal<Prefs>,
    pub page: Signal<SetPage>,
    pub q: Signal<String>,
    /// Number fields whose typed text was not a number: (setting, what was typed).
    pub bad: Signal<Vec<(String, String)>>,
    pub keymap: Signal<Keymap>,
    pub keys_q: Signal<String>,
    pub only_changed: Signal<bool>,
    /// The Command waiting for a key press, and what the last one did.
    pub recording: Signal<Option<Command>>,
    pub key_note: Signal<String>,
    pub recorder: ElementRef,
    pub keys_field: ElementRef,
    /// Log Formats page: what its Highlight Templates sections keep (`format_templates_ui`).
    pub tpl: crate::format_templates_ui::TemplatesState,
    /// The Data Font's list (`font_ui`).
    pub font: crate::font_ui::FontState,
    /// Plugins page: the plugin waiting to be installed, the Log Formats offered, the last reads (`plugins_ui`).
    pub plugins: crate::plugins_ui::PluginsState,
}

/// The page's column: a reading width for rows of name, help and control.
const PAGE_MAX_W: f32 = 780.0;
/// The page's margins: left and right, above the title, below the last row.
/// A page, not a panel: wider than any `sp` step.
const PAGE_PX: f32 = 40.0;
const PAGE_PT: f32 = 26.0;
const PAGE_PB: f32 = 48.0;
/// The left list of pages.
const NAV_W: f32 = 216.0;
/// The fields and buttons of these pages: as tall as a small bar, a size up
/// from `size::BTN`.
const CTRL_H: f32 = size::SMALL_BAR_H;
/// The blue dot of a changed value (a page in the list, a row), and its gap
/// to the row's name. The lines under the name start where the name does.
const CHANGED_DOT: f32 = 6.0;
const DOT_GAP: f32 = sp::SM;
const UNDER_NAME: f32 = CHANGED_DOT + DOT_GAP;
/// A row's room above and below; the room above a group's caption.
const ROW_PY: f32 = 13.0;
const GROUP_PT: f32 = 18.0;
/// The Settings switch is a size up from `kit::switch`'s track.
const SWITCH_W: f32 = 28.0;
const SWITCH_H: f32 = 16.0;
/// A number field, and the unit after it (wide enough for "lines").
const NUMBER_W: f32 = 110.0;
/// Points of a touchpad that count as one step of a number (a notch of a mouse wheel is one).
const WHEEL_STEP: f32 = 20.0; // token-ok: touchpad distance of one step
const UNIT_W: f32 = 38.0;
/// The Keymap table's Shortcut and Source columns.
const KEYS_W: f32 = 150.0;
const SOURCE_W: f32 = 70.0;

fn keymap_file() -> std::path::PathBuf {
    crate::picker::config_dir().join("keymap.json")
}

impl SettingsState {
    pub fn new() -> Self {
        SettingsState {
            prefs: signal(Prefs::load()),
            page: signal(SetPage::LogView),
            q: signal(String::new()),
            bad: signal(Vec::new()),
            keymap: signal(Keymap::load(&keymap_file()).unwrap_or_default()),
            keys_q: signal(String::new()),
            only_changed: signal(false),
            recording: signal(None),
            key_note: signal(String::new()),
            recorder: element_ref(),
            keys_field: element_ref(),
            tpl: crate::format_templates_ui::TemplatesState::new(),
            font: crate::font_ui::FontState::new(),
            plugins: crate::plugins_ui::PluginsState::new(),
        }
    }
}

/// What the saved settings set when the window opens: the SOURCE column
/// (unless the view shown switched SOURCE itself in Columns).
pub fn apply_at_start(w: Ws) {
    let p = w.set.prefs.get_untracked();
    crate::kit::data_font::apply(&p.data_font(), p.data_font_size());
    // Once, before the first build: the saved Appearance (System follows the OS).
    crate::theme_ui::set_appearance(&p.choice(prefs::APPEARANCE));
    w.cols.update(|c| {
        if !c.source_own {
            c.source = p.switch("sourceCol");
        }
    });
}

/// Sets `key`, keeps it, and does what it does now.
pub fn set_value(w: Ws, key: &str, value: String) {
    crate::activity::record_setting(key, &value);
    let mut p = w.set.prefs.get_untracked();
    p.set(key, value);
    apply(w, key, &p);
    p.save();
    w.set.prefs.set(p);
}

pub(crate) fn reset(w: Ws, key: &str) {
    crate::activity::record("setting-changed", format!("{key} reset to default"));
    let mut p = w.set.prefs.get_untracked();
    p.reset(key);
    apply(w, key, &p);
    p.save();
    w.set.prefs.set(p);
    w.set.bad.update(|v| v.retain(|(k, _)| k != key));
}

fn apply(w: Ws, key: &str, p: &Prefs) {
    if key == crate::perf_monitor::KEY {
        crate::perf_monitor::apply(&p.choice(key));
    }
    if key == prefs::APPEARANCE {
        crate::theme_ui::set_appearance(&p.choice(prefs::APPEARANCE));
    }
    if key == "theme" {
        crate::theme_ui::chosen_changed(w, &p.choice("theme"));
    }
    // The Data Font: the windows build their content again, (a font is not a token, so it has its own signal).
    if key == prefs::DATA_FONT || key == prefs::DATA_FONT_SIZE {
        crate::kit::data_font::apply(&p.data_font(), p.data_font_size());
        w.theme.font_generation.update(|g| *g += 1);
    }
    // Source Column is the default of SOURCE: a new Log Space's, and the
    // one shown unless it switched SOURCE itself in Columns (the others
    // take it when shown again: `ViewState::apply`).
    if key == "sourceCol" {
        let on = p.switch("sourceCol");
        w.cols.update(|c| {
            if !c.source_own {
                c.source = on;
            }
        });
    }
}

/// Shows Settings on `page` (its tab opens if it is not open).
pub fn open(w: Ws, page: SetPage) {
    w.set.page.set(page);
    w.set.q.set(String::new());
    w.show_page(Page::Settings);
}

pub fn settings_page(w: Ws) -> View {
    let s = w.set;
    // A memo, so a keystroke while already searching does not run the body
    // again (the scroll, the title and `rows` keep their place; `rows` reads
    // the text itself).
    let searching_now = computed(move || s.q.with(|q| !q.trim().is_empty()));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .bg(theme().background)
        .test_id("page")
        .child(nav(w))
        .child(dynamic(move || {
            // Typing a search shows every match; else the page picked on the left.
            let searching = searching_now.get();
            let page = s.page.get();
            let (title, about) = if searching { ("Search".to_string(), "Settings of every page that match.".to_string()) } else { (page.label().to_string(), page.about()) };
            let body = if searching {
                rows(w, None)
            } else {
                match page {
                    SetPage::Keymap => keymap_page(w),
                    SetPage::Formats => formats_page(w),
                    SetPage::Plugins => crate::plugins_ui::page(w),
                    SetPage::Terminal => crate::terminal::settings_page(w),
                    SetPage::Appearance => view().child(rows(w, Some(SetPage::Appearance))).child(dynamic(move || crate::theme_ui::notes(w))).child(crate::diagnostics::settings_block(w)),
                    SetPage::Agents => view().child(rows(w, Some(SetPage::Agents))).child(dynamic(move || mcp_server(w))),
                    p => rows(w, Some(p)),
                }
            };
            scroll().flex_1().min_w(px(0.0)).child(
                view()
                    .w_full()
                    .max_w(px(PAGE_MAX_W))
                    .px(px(PAGE_PX))
                    .pt(px(PAGE_PT))
                    .pb(px(PAGE_PB))
                    .child(text(title).font_family(sans()).text_lg().font_weight(FontWeight::SEMIBOLD).test_id("settings-title"))
                    .child(ui(about).mt_1().mb_3p5().text_color(theme().hint()).whitespace_normal())
                    .child(body),
            )
        }))
}

/// The left list: Search settings, then one button per page (a blue dot when it has changed values).
fn nav(w: Ws) -> View {
    let s = w.set;
    let mut list = view()
        .w(px(NAV_W))
        .flex_none()
        .bg(theme().sunk())
        .border_r(px(1.0))
        .border_color(theme().line_soft())
        .px_2()
        .py_3()
        .gap_0p5()
        .child(
            view()
                .h(px(CTRL_H))
                .flex_row()
                .items_center()
                .gap_1p5()
                .px_2()
                .mb_2()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .child(icon(Lucide::Search, size::ICON_SM).text_color(theme().faint()))
                .child(
                    input()
                        .flex_1()
                        .min_w(px(0.0))
                        .font_family(sans())
                        .text_xs()
                        .placeholder("Search settings")
                        .label("Search settings")
                        .value(s.q)
                        .on_change(move |t: &str| s.q.set(t.to_string()))
                        .test_id("settings-search"),
                ),
        );
    for p in SetPage::ALL {
        list = list.child(
            row_btn()
                .h(px(CTRL_H))
                .px_2p5()
                .rounded_md()
                .bg(move || if s.q.with(|q| q.trim().is_empty()) && s.page.get() == p { theme().primary_row() } else { no_ground() })
                .test_id(&format!("set-page-{}", p.id()))
                .on_press(move || {
                    s.page.set(p);
                    s.q.set(String::new());
                    // Going to a page by hand drops the format a Log Space asked to see first.
                    s.tpl.focus.set(None);
                })
                .child(dynamic(move || {
                    let on = s.q.with(|q| q.trim().is_empty()) && s.page.get() == p;
                    // One weight chosen or not (ticket 25): the color and the ground say which.
                    ui(p.label()).text_color(if on { theme().primary_text() } else { theme().fg_2() })
                }))
                .child(spacer())
                .child(dot(theme().primary, CHANGED_DOT).opacity(move || if s.prefs.with(|v| v.page_changed(p)) { 1.0_f32 } else { 0.0 })),
        );
    }
    list.child(spacer()).child(
        ui("Changes apply at once and are kept across restarts. A blue dot marks a value you changed; ↺ puts the default back.")
            .whitespace_normal()
            .text_xs()
            .text_color(theme().faint())
            .px_2p5()
            .py_2(),
    )
}

/// The rows of `page`, or (None) every setting the search finds.
fn rows(w: Ws, page: Option<SetPage>) -> View {
    let s = w.set;
    view().child(dynamic(move || {
        let q = s.q.get();
        let defs: Vec<&'static Def> = match page {
            Some(p) => prefs::DEFS.iter().filter(|d| d.page == p).collect(),
            None => prefs::search(&q),
        };
        let mut out = view().test_id("settings-rows");
        if defs.is_empty() {
            return out.child(
                ui(format!("No setting matches “{}”. Try a Keymap command name in the Keymap page.", q.trim()))
                    .whitespace_normal()
                    .py_6()
                    .text_color(theme().hint())
                    .test_id("settings-empty"),
            );
        }
        for d in defs {
            if page.is_some() && !d.group.is_empty() {
                out = out.child(cap(d.group).pt(px(GROUP_PT)).pb_1p5());
            }
            // A search names each setting's page where the page shows its place.
            let place = if page.is_none() { d.page.label() } else { d.place };
            out = out.child(row(w, d, place));
        }
        out
    }))
}

fn row(w: Ws, d: &'static Def, place: &'static str) -> View {
    let s = w.set;
    let key = d.key;
    let changed = move || s.prefs.with(|p| p.is_changed(key));
    let bad = move || s.bad.with(|v| v.iter().find(|(k, _)| k == key).map(|(_, t)| t.clone()));
    // A number that was not one is said in place of the help, on one line
    // laid over it: the help keeps its room, so nothing moves (ticket 22).
    let help = view()
        .relative()
        .mt_1()
        .pl(px(UNDER_NAME))
        .child(view().opacity(move || if bad().is_some() { 0.0_f32 } else { 1.0 }).child(ui(d.help).whitespace_normal().text_xs().text_color(theme().hint())))
        .child(dynamic(move || match bad() {
            Some(t) => view()
                .absolute()
                .top(px(0.0))
                .left(px(UNDER_NAME))
                .right(px(0.0))
                .child(ui(match prefs::range(key) {
                    Some(r) => format!("“{t}” is not a whole number from {} to {} — kept the value before.", r.start(), r.end()),
                    None => format!("“{t}” is not a whole number — kept the value before."),
                }).truncate().text_xs().text_color(theme().destructive).test_id(&format!("set-{key}-error"))),
            None => view(),
        }));
    let mut info = view()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(DOT_GAP))
                .child(dot(theme().primary, CHANGED_DOT).opacity(move || if changed() { 1.0_f32 } else { 0.0 }))
                .child(ui(d.label).text_sm().font_weight(FontWeight::MEDIUM))
                .child(mono(place).text_xs().text_color(theme().ghost())),
        )
        .child(help);
    if !d.live {
        info = info.child(ui("Kept now; this build does not use it yet.").text_xs().text_color(theme().warn_text()).mt_0p5().pl(px(UNDER_NAME)));
    }
    if key == prefs::MCP_DEVICES {
        info = info.child(devices_for_agents(w));
    }
    let control: View = match d.kind {
        Kind::Switch(_) => {
            let on = move || s.prefs.with(|p| p.switch(key));
            // Allow devices can only be turned on while Allow control is on.
            let blocked = move || key == prefs::MCP_DEVICES && !on() && !s.prefs.with(|p| p.switch(prefs::MCP_CONTROL));
            let lbl = d.label;
            let flip = press_of(move || {
                if !blocked() {
                    set_value(w, key, (!on()).to_string())
                }
            });
            view()
                .cursor(move || if blocked() { Cursor::Default } else { Cursor::Pointer })
                .opacity(move || if blocked() { alpha::DISABLED } else { 1.0_f32 })
                .label(d.label)
                .role(AccessibilityRole::Switch)
                .accessibility_state(move || AccessibilityState { checked: Some(if on() { Checked::True } else { Checked::False }), ..AccessibilityState::default() })
                // `accessibility_state` keeps `disabled` from here, not its own.
                .disabled(blocked)
                .test_id(&format!("set-{key}"))
                .on_press(run_of(&flip))
                .child(dynamic(move || switch_in_row(on(), lbl, &flip).w(px(SWITCH_W)).h(px(SWITCH_H))))
        }
        // The adb server port while an environment variable decides it: shown, greyed, and said.
        Kind::Number { .. } if key == prefs::ADB_PORT && log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).is_some() => {
            let var = log_core::adb::AdbServer::deciding_variable(s.prefs.with_untracked(|p| p.is_changed(key))).unwrap_or_default();
            let port = log_core::adb::AdbServer::local(None).port();
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .opacity(alpha::DISABLED)
                .label(format!("{}, set by {var}", d.label))
                .accessibility_state(AccessibilityState { disabled: true, ..AccessibilityState::default() })
                .child(mono(port.to_string()).text_xs().text_color(theme().fg_2()).test_id(&format!("set-{key}-value")))
                .child(ui(format!("Set by {var}")).text_xs().text_color(theme().hint()).test_id(&format!("set-{key}-env")))
        }
        // A number with a step (the Data Font size) is a `NumberInput`.
        Kind::Number { unit, .. } if prefs::step(key).is_some() => stepper_number(w, key, d.label, unit),
        Kind::Number { unit, .. } => {
            let typed = signal(prefs::shown(key, s.prefs.get_untracked().number(key)));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(prefs::shown(key, s.prefs.with(|p| p.number(key)))));
            let line = view().flex_row().items_center().gap_1p5();
            line.child(
                    input()
                        .w(px(NUMBER_W))
                        .h(px(size::ROW_H))
                        .px_2()
                        .rounded_md()
                        .border_1()
                        .border_color(move || if s.bad.with(|v| v.iter().any(|(k, _)| k == key)) { theme().error_edge() } else { theme().border })
                        .font_family(crate::kit::mono_family())
                        .text_xs()
                        .label(d.label)
                        .value(typed)
                        .on_change(move |t: &str| typed.set(t.to_string()))
                        .on_submit(move |t: &str| commit_number(w, key, t, typed))
                        .on_blur(move || commit_number(w, key, &typed.get_untracked(), typed))
                        .test_id(&format!("set-{key}-input")),
                )
                .child(ui(unit).w(px(UNIT_W)).text_xs().text_color(theme().hint()))
        }
        Kind::Theme => crate::theme_ui::control(w),
        // The Data Font is picked from the fonts of this computer.
        Kind::Text { .. } if key == prefs::DATA_FONT => crate::font_ui::control(w),
        Kind::Text { default } => {
            let typed = signal(s.prefs.get_untracked().choice(key));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(s.prefs.with(|p| p.choice(key))));
            let commit = move |t: &str| {
                let t = t.trim().to_string();
                if t != s.prefs.with_untracked(|p| p.choice(key)) {
                    set_value(w, key, t);
                }
            };
            view().flex_row().items_center().gap_1p5().child(
                input()
                    .w(px(NUMBER_W * 2.0))
                    .h(px(size::ROW_H))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme().border)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(d.label)
                    .placeholder(default)
                    .value(typed)
                    .on_change(move |t: &str| typed.set(t.to_string()))
                    .on_submit(move |t: &str| commit(t))
                    .on_blur(move || commit(&typed.get_untracked()))
                    .test_id(&format!("set-{key}-input")),
            )
        }
        Kind::Folder { default } => view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                mono(move || {
                    let v = s.prefs.with(|p| p.choice(key));
                    SharedString::from(if v.is_empty() { default.to_string() } else { v })
                })
                .max_w(px(NUMBER_W * 2.0))
                .truncate()
                .text_xs()
                .text_color(theme().fg_2())
                .test_id(&format!("set-{key}-path")),
            )
            .child(crate::devices::tab::button("Choose…", &format!("set-{key}-choose"), false, move || {
                w.root.run(|| {
                    spawn(async move {
                        let dialog = nsh_core::file_dialog::OpenDialog::folders().title("Download folder").button_label("Choose");
                        if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                            if let Some(p) = paths.pop() {
                                set_value(w, key, p.display().to_string());
                            }
                        }
                    })
                });
            })),
        Kind::Command { default } => {
            let typed = signal(s.prefs.get_untracked().choice(key));
            // The field follows the value (a reset, another window's change).
            effect(move || typed.set(s.prefs.with(|p| p.choice(key))));
            let commit = move |t: &str| {
                let t = t.trim().to_string();
                if t != s.prefs.with_untracked(|p| p.choice(key)) {
                    set_value(w, key, t);
                }
            };
            view().flex_row().items_center().gap_1p5().child(
                input()
                    .w(px(NUMBER_W * 2.0))
                    .h(px(size::ROW_H))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme().border)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(d.label)
                    .placeholder(default)
                    .value(typed)
                    .on_change(move |t: &str| typed.set(t.to_string()))
                    .on_submit(move |t: &str| commit(t))
                    .on_blur(move || commit(&typed.get_untracked()))
                    .test_id(&format!("set-{key}-input")),
            )
        }
        Kind::Path { default } => {
            let found = signal(String::new());
            // What is found now: the program, and the server running (read from it, nothing run).
            let refresh: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
                w.root.run(|| {
                    spawn(async move {
                        let line = blocking(|| crate::device::remote().adb_status_line(&crate::device::AdbHost::Local)).await.unwrap_or_default();
                        found.set(line);
                    })
                });
            });
            refresh();
            view()
                .flex_col()
                .gap_0p5()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            mono(move || {
                                let v = s.prefs.with(|p| p.choice(key));
                                SharedString::from(if v.is_empty() { default.to_string() } else { v })
                            })
                            .max_w(px(NUMBER_W * 2.0))
                            .truncate()
                            .text_xs()
                            .text_color(theme().fg_2())
                            .test_id(&format!("set-{key}-path")),
                        )
                        .child(crate::devices::tab::button("Choose…", &format!("set-{key}-choose"), false, move || {
                            w.root.run(|| {
                                spawn(async move {
                                    let dialog = nsh_core::file_dialog::OpenDialog::files().title("ADB program").button_label("Choose");
                                    if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                                        if let Some(p) = paths.pop() {
                                            set_value(w, key, p.display().to_string());
                                        }
                                    }
                                })
                            });
                        })),
                )
                .child(mono(move || SharedString::from(found.get())).text_xs().text_color(theme().hint()).test_id(&format!("set-{key}-found")))
                .child(crate::devices::adb_server_ui::controls(w, std::rc::Rc::new(|| crate::device::AdbHost::Local), "set-adb", refresh))
        }
        Kind::Choice { opts, .. } => {
            let mut seg = view().flex_row().p_0p5().rounded_md().bg(theme().muted);
            for &(id, label) in opts {
                let on = move || s.prefs.with(|p| p.choice(key) == id);
                seg = seg.child(
                    view()
                        .h(px(size::BTN_SM))
                        .px_2p5()
                        .rounded_md()
                        .justify_center()
                        .cursor_pointer()
                        .bg(move || if on() { theme().background } else { no_ground() })
                        .test_id(&format!("set-{key}-{id}"))
                        .on_press(move || set_value(w, key, id.to_string()))
                        .child(ui(label).text_xs().text_color(move || if on() { theme().foreground } else { theme().muted_foreground })),
                );
            }
            seg
        }
    };
    let tip = prefs::default_text(d);
    view()
        .flex_row()
        .items_center()
        .gap_5()
        .py(px(ROW_PY))
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .test_id(&format!("row-{key}"))
        .child(info)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
                        .opacity(move || if changed() { 1.0_f32 } else { 0.0 })
                        .label("Reset to default")
                        .tooltip(crate::overlay_kit::tip(tip))
                        .test_id(&format!("reset-{key}"))
                        .on_press(move || {
                            if changed() {
                                reset(w, key)
                            }
                        })
                        .child(ui("↺").text_sm().text_color(theme().muted_foreground)),
                )
                .child(control),
        )
}

/// Under Allow devices: how many Devices are marked for agents, and where
/// that box is when none is.
fn devices_for_agents(w: Ws) -> View {
    view().mt_0p5().pl(px(UNDER_NAME)).child(dynamic(move || {
        let n = w.dev.list.with(|l| l.iter().filter(|d| d.agents).count());
        let t = match n {
            0 => "0 Devices marked for agents. Tick \"Agents may use this Device\" in each Device's Settings.".to_string(),
            1 => "1 Device marked for agents.".to_string(),
            n => format!("{n} Devices marked for agents."),
        };
        ui(t).whitespace_normal().text_xs().text_color(theme().hint()).test_id("set-mcpDevices-count")
    }))
}

/// Under the Agents settings: the MCP Server's address while it runs, with
/// a button that copies the config an agent needs (the token goes to the
/// clipboard only, never on the page); why it could not start; or, when it
/// is off, a hint.
fn mcp_server(w: Ws) -> View {
    use crate::mcp::status::{self, Status};
    let note = |t: String, color: AdaptiveColor, id: &str| ui(t).whitespace_normal().text_xs().text_color(color).test_id(id);
    let v = view().pt_2().border_t(px(1.0)).border_color(theme().line_soft()).test_id("mcp-server");
    match status::status(w) {
        Status::Off => v.child(note("The MCP Server is off. Turn it on to see its address and copy the config for your agent.".to_string(), theme().hint(), "mcp-server-off")),
        Status::Failed(why) => v.child(note(format!("The MCP Server is not running: {why}"), theme().warn_text(), "mcp-server-failed")),
        Status::Running { port } => v.child(
            view()
                .flex_row()
                .items_center()
                .gap_5()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(ui("Server:").text_sm().font_weight(FontWeight::MEDIUM))
                        .child(mono(format!("http://127.0.0.1:{port}/mcp")).selectable(true).text_xs().test_id("mcp-server-url")),
                )
                .child(action_btn("Copy connection config", "mcp-copy-config", false, move || {
                    if let Some(config) = status::connect_config(w) {
                        let _ = set_clipboard_text(config);
                        w.say("Copied the MCP connection config (with its token)".to_string());
                    }
                })),
        ),
    }
}

/// A number field was left or Enter pressed: a whole number applies; anything else is kept out and said.
/// A number with a step on nsh-base's `NumberInput`: − field +, Up/Down/PageUp/PageDown, a value held to the range on Enter or blur. The look is the app's (the − / + are the slots, the field is `input_style`).
/// Gaps in `NumberInput` 0.10.1: it has no wheel stepping, so the row keeps the app's `on_wheel`; it holds a typed number to the range instead of marking it wrong, so a stepper number never shows the error edge.
fn stepper_number(w: Ws, key: &'static str, label: &'static str, unit: &'static str) -> View {
    let s = w.set;
    let by = prefs::step(key).unwrap_or(1);
    let range = prefs::range(key);
    let bump = move |up: bool| {
        let now = s.prefs.get_untracked().number(key);
        let next = if up { now.saturating_add(by) } else { now.saturating_sub(by) };
        let next = range.as_ref().map_or(next, |r| next.clamp(*r.start(), *r.end()));
        if next != now {
            s.bad.update(|v| v.retain(|(k, _)| k != key));
            set_value(w, key, next.to_string());
        }
    };
    let at_limit = move |up: bool| {
        let now = s.prefs.with(|p| p.number(key));
        prefs::range(key).is_some_and(|r| if up { now >= *r.end() } else { now <= *r.start() })
    };
    // The button itself is NumberInput's (it steps and is disabled at a limit); this is what is drawn in it.
    let face = move |up: bool| {
        box_btn(size::BTN_SM, size::BTN_SM)
            .rounded_md()
            .opacity(move || if at_limit(up) { alpha::DISABLED } else { 1.0 })
            .hover_bg()
            .test_id(&format!("set-{key}-{}", if up { "plus" } else { "minus" }))
            .child(ui(if up { "+" } else { "−" }).text_xs().text_color(theme().fg_2()))
    };
    let mut field = nsh_base::number_input()
        .value(move || Some(s.prefs.with(|p| p.number(key)) as f64))
        .step(by as f64)
        .accessibility_label(label)
        .decrement_button(face(false))
        .increment_button(face(true))
        .input_style(|st| {
            st.w(px(NUMBER_W))
                .h(px(size::ROW_H))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .font_family(crate::kit::mono_family())
                .text_xs()
        })
        // Typing reports numbers on the way (`1` on the way to `16`); only one in range is a value (Enter or blur holds the rest to it).
        .on_change(move |v: &Option<f64>| {
            let Some(n) = v.filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u64) else { return };
            if range.as_ref().is_none_or(|r| r.contains(&n)) && n != s.prefs.get_untracked().number(key) {
                s.bad.update(|v| v.retain(|(k, _)| k != key));
                set_value(w, key, n.to_string());
            }
        });
    if let Some(r) = prefs::range(key) {
        field = field.min(*r.start() as f64).max(*r.end() as f64);
    }
    // A notch of a mouse wheel is a step; a touchpad adds up to one every WHEEL_STEP points.
    let rest = signal(0.0_f32);
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .on_wheel(move |e: &nsh_core::WheelEvent| {
            let y = e.delta.points(Points(WHEEL_STEP)).y.0;
            let mut acc = rest.get_untracked() + y;
            // Up (negative) is more, as a spin box's.
            while acc <= -WHEEL_STEP {
                bump(true);
                acc += WHEEL_STEP;
            }
            while acc >= WHEEL_STEP {
                bump(false);
                acc -= WHEEL_STEP;
            }
            rest.set(acc);
        })
        .child(field.test_id(&format!("set-{key}-input")))
        .child(ui(unit).w(px(UNIT_W)).text_xs().text_color(theme().hint()))
}

fn commit_number(w: Ws, key: &'static str, typed: &str, field: Signal<String>) {
    let s = w.set;
    // The field still shows the value it has: nothing was typed (a blur after a wrong number).
    if typed.trim() == prefs::shown(key, s.prefs.get_untracked().number(key)) {
        return;
    }
    match prefs::parse_number(typed).filter(|n| prefs::range(key).is_none_or(|r| r.contains(n))) {
        Some(n) => {
            s.bad.update(|v| v.retain(|(k, _)| k != key));
            if n != s.prefs.get_untracked().number(key) {
                set_value(w, key, n.to_string());
            }
        }
        None => {
            let t = typed.trim().to_string();
            s.bad.update(|v| {
                v.retain(|(k, _)| k != key);
                v.push((key.to_string(), t));
            });
            // The field shows the value that stays.
            field.set(prefs::shown(key, s.prefs.get_untracked().number(key)));
        }
    }
}

// ----- Keymap ---------------------------------------------------------------

/// `cmd-shift-f` as the design writes it: ⌘⇧F on macOS (the modifiers as
/// ⌥⇧⌘), Ctrl+Shift+F on Windows and Linux.
pub fn glyphs(sc: &Shortcut) -> String {
    use crate::palette_ui::Mod;
    let mut mods = Vec::new();
    if sc.alt {
        mods.push(Mod::Alt);
    }
    if sc.shift {
        mods.push(Mod::Shift);
    }
    if sc.cmd {
        mods.push(Mod::Cmd);
    }
    crate::palette_ui::shortcut_label(&mods, &sc.key, crate::picker::Platform::current())
}

/// A key press as a Shortcut (Control counts as ⌘, as the Keymap reads it).
fn shortcut_of(e: &KeyEvent) -> Shortcut {
    let m = e.modifiers;
    Shortcut { cmd: m.cmd || m.ctrl, alt: m.alt, shift: m.shift, key: log_core::keymap::normalize_key(&e.key.to_lowercase()) }
}

fn record(w: Ws, e: &KeyEvent) {
    let s = w.set;
    let Some(cmd) = s.recording.get_untracked() else { return };
    let sc = shortcut_of(e);
    if sc.key == "escape" && !sc.cmd && !sc.alt && !sc.shift {
        s.recording.set(None);
        s.key_note.set(String::new());
        return;
    }
    if sc.is_modifier_only() {
        return;
    }
    match set_shortcut(w, cmd, sc) {
        Ok(note) => {
            s.recording.set(None);
            s.key_note.set(note);
        }
        Err(e) => s.key_note.set(e),
    }
}

/// Gives Shortcut `sc` to `cmd` (a Command that had it loses it), keeps it
/// in `keymap.json` and binds it at once; what it did, as the Keymap page
/// says it. The Keymap page's recording and "Settings: Set Shortcut"
/// (`settings_cmds`) both end here.
pub(crate) fn set_shortcut(w: Ws, cmd: Command, sc: Shortcut) -> Result<String, String> {
    let mut km = w.set.keymap.get_untracked();
    match km.add(cmd, sc.clone()) {
        Ok(moved) => {
            let file = keymap_file();
            if let Err(e) = km.save_to(&file) {
                log::warn!("save keymap failed: {} ({}): {}", log_core::fail::file_name(&file), file.display(), log_core::fail::describe(&e));
            }
            w.set.keymap.set(km.clone());
            // The Command Palette shows and binds the Shortcuts from its own copy.
            w.palette.keymap.set(km);
            Ok(match moved {
                Some(other) => format!("{} now runs {} — {} no longer has it.", glyphs(&sc), cmd.name(), other.name()),
                None => format!("{} now runs {}.", glyphs(&sc), cmd.name()),
            })
        }
        Err(log_core::keymap::AssignError::ModifierOnly) => Err(format!("{} is only a modifier: a Shortcut needs a key too.", glyphs(&sc))),
        Err(log_core::keymap::AssignError::Fixed) => Err(format!("{} is a Fixed Key and cannot be given to a command.", glyphs(&sc))),
    }
}

fn keymap_page(w: Ws) -> View {
    let s = w.set;
    let head = |t: &'static str| ui(t).text_xs().text_color(theme().faint());
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_2p5()
                .child(
                    input()
                        .flex_1()
                        .h(px(CTRL_H))
                        .px_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme().border)
                        .font_family(sans())
                        .text_xs()
                        .placeholder(format!("Search commands, or a shortcut like {}", crate::palette_ui::key_label("mod+o")))
                        .label("Search commands")
                        .value(s.keys_q)
                        .on_change(move |t: &str| s.keys_q.set(t.to_string()))
                        .element_ref(&s.keys_field)
                        .test_id("keys-search"),
                )
                .child(
                    view()
                        .h(px(CTRL_H))
                        .px_3()
                        .rounded_md()
                        .justify_center()
                        .border_1()
                        .border_color(move || if s.only_changed.get() { theme().primary } else { theme().border })
                        .bg(move || soft_ground(s.only_changed.get()))
                        .cursor_pointer()
                        .test_id("keys-only-changed")
                        .on_press(move || s.only_changed.set(!s.only_changed.get_untracked()))
                        .child(ui("Only changed").text_color(theme().fg_2())),
                ),
        )
        // Takes the key presses while a row waits for its new Shortcut.
        .child(
            view()
                .focusable(true)
                .capture_keys(move || if s.recording.get().is_some() { KeyCapture::All } else { KeyCapture::None })
                .element_ref(&s.recorder)
                .on_key_down(move |e: &KeyEvent| record(w, e))
                .test_id("keys-recorder")
                // The note keeps its one line while empty, so the table never
                // moves under the pointer as a row is clicked (ticket 22).
                .child(view().py_1().test_id("keys-note-line").child(dynamic(move || {
                    let note = s.key_note.get();
                    if note.is_empty() { ui(" ") } else { ui(note).truncate().text_color(theme().primary).test_id("keys-note") }
                }))),
        )
        .child(
            view()
                .flex_row()
                .px_2()
                .py_1p5()
                .border_b(px(1.0))
                .border_color(theme().line_soft())
                .test_id("keys-head")
                .child(head("Command").flex_1())
                .child(head("Shortcut").w(px(KEYS_W)))
                .child(head("Source").w(px(SOURCE_W))),
        )
        .child(dynamic(move || {
            let km = s.keymap.get();
            let q = s.keys_q.get().trim().to_lowercase();
            let only = s.only_changed.get();
            // The recording state is read by leaf bindings in each row, not here:
            // starting or stopping a recording must not make every row again
            // (the pressed one included).
            let mut list = view().test_id("keys-list");
            let mut n = 0;
            for c in Command::ALL {
                let keys: Vec<String> = km.shortcuts(c).iter().map(glyphs).collect();
                let user = !km.is_default(c);
                let hay = format!("{} {} {}", c.name(), c.id(), keys.join(" ")).to_lowercase();
                if (only && !user) || (!q.is_empty() && !hay.contains(&q)) {
                    continue;
                }
                n += 1;
                let editing = move || s.recording.with(|r| *r == Some(c));
                let no_keys = keys.is_empty();
                let keys_text = if no_keys { "none".to_string() } else { keys.join(", ") };
                list = list.child(
                    view()
                        .flex_row()
                        .items_center()
                        .px_2()
                        .py_1p5()
                        .border_b(px(1.0))
                        .border_color(theme().line_faint())
                        .bg(move || if editing() { theme().primary_row() } else { theme().background })
                        .hover(move |st| st.bg(move || if editing() { colors::hovered(theme().primary_row()) } else { colors::fg_over(alpha::SOFT_HOVER_OVERLAY) }))
                        .cursor_pointer()
                        .test_id(&format!("key-{}", c.id()))
                        .on_press(move || {
                            if s.recording.get_untracked() == Some(c) {
                                s.recording.set(None);
                            } else {
                                s.recording.set(Some(c));
                                s.key_note.set(String::new());
                                // After the press settles, the recorder takes the keys.
                                // After the press settles, the recorder takes the keys (under the
                                // window's owner: this row is drawn anew as the recording starts).
                                let (r, f) = (s.recorder, s.keys_field);
                                w.root.run(|| {
                                    set_timeout(std::time::Duration::from_millis(30), move || {
                                        f.blur();
                                        r.focus();
                                    })
                                });
                            }
                        })
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui(c.name()))
                                .child(mono(c.id()).text_xs().text_color(theme().ghost()).truncate()),
                        )
                        .child(view().w(px(KEYS_W)).child(dynamic(move || {
                            if editing() {
                                ui("Press keys…  Esc cancels").text_xs().text_color(theme().primary)
                            } else {
                                mono(keys_text.clone()).text_xs().text_color(if no_keys { theme().ghost() } else { theme().fg_2() })
                            }
                        })))
                        .child(ui(if user { "User" } else { "Default" }).w(px(SOURCE_W)).text_xs().text_color(if user { theme().primary } else { theme().faint() })),
                );
            }
            if n == 0 {
                list = list.child(ui("No command matches.").py_4().text_color(theme().hint()));
            }
            list
        }))
        .child(
            ui(format!("Click a row, then press the new shortcut. Giving a shortcut another command has moves it, and that command shows the change. Only changed commands are kept, in keymap.json. This build still runs its own fixed keys ({}, {}, {}).", crate::palette_ui::key_label("mod+o"), crate::palette_ui::key_label("ctrl+g"), crate::palette_ui::key_label("mod+,")))
                .whitespace_normal()
                .mt_2p5()
                .text_xs()
                .text_color(theme().faint()),
        )
}

// ----- Log Formats ----------------------------------------------------------

fn formats_page(w: Ws) -> View {
    // "Manage templates of ‹format›…" in a Log Space's Highlights (`hl_ui::manage_templates`)
    // leaves the format to show in `fh.manage`: its entry goes first, and the key is taken.
    effect(move || {
        if let Some(key) = w.fh.manage.get() {
            untracked(|| {
                w.set.tpl.focus.set(Some(key));
                w.fh.manage.set(None);
            });
        }
    });
    // Who uses each format, as a memo: `w.spaces` is written by every Live
    // batch, but this only changes when a Log Space starts or stops using one.
    let users_of = computed(move || {
        w.fmt.lib.get();
        let spaces = w.loaded();
        formats::library().into_iter().map(|f| (crate::log_format_ui::users(&spaces, &f.id), f.id)).collect::<Vec<(Vec<(String, usize)>, String)>>()
    });
    view()
        .child(
            view().flex_row().child(spacer()).mb_2().child(
                view()
                    .h(px(CTRL_H))
                    .px_3()
                    .rounded_md()
                    .justify_center()
                    .bg(theme().primary)
                    .cursor_pointer()
                    .test_id("format-new")
                    .on_press(move || crate::log_format_ui::new_format(w))
                    .child(ui("+ New Log Format").text_color(theme().background).font_weight(FontWeight::MEDIUM)),
            ),
        )
        .child(dynamic(move || {
            use crate::format_templates_ui as tpl;
            use crate::hl_template::FormatKey;
            w.fmt.lib.get();
            // A Template deleted from its last Log Format entry leaves or keeps an orphan entry.
            w.set.tpl.tick.get();
            let _ = w.groups.templates.get();
            // Esc leaves a Highlight Template's rename.
            tpl::escape_cancels(w);
            let by_format = users_of.get();
            // Every entry with its key; the one a Log Space asked to see goes first.
            let mut entries: Vec<(FormatKey, View)> = Vec::new();
            // Auto-detect: not editable, it only holds Highlight Templates.
            let (auto_name, auto_tag, auto_help) = tpl::auto_detect_text();
            let auto_head = view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(ui(auto_name).text_sm().font_weight(FontWeight::MEDIUM))
                                .child(view().px_1p5().py(px(1.0)).rounded_md().bg(theme().muted).child(ui(auto_tag).text_xs().text_color(theme().muted_foreground))),
                        )
                        .child(ui(auto_help).whitespace_normal().mt_1().text_xs().text_color(theme().faint())),
                );
            entries.push((FormatKey::AutoDetect, tpl::entry(w, FormatKey::AutoDetect, auto_name.to_string(), auto_head)));
            for f in formats::library() {
                let users = by_format.iter().find(|(_, id)| *id == f.id).map(|(u, _)| u.clone()).unwrap_or_default();
                let files: usize = users.iter().map(|u| u.1).sum();
                let (tag, tag_c, tag_bg) = match users.first() {
                    Some((name, _)) => (format!("used by {name}"), theme().ok_text(), theme().ok_soft()),
                    None if formats::is_built_in(&f.id) => ("built-in".to_string(), theme().muted_foreground, theme().muted),
                    None => ("yours".to_string(), theme().muted_foreground, theme().muted),
                };
                let used = match files {
                    0 => "not used now".to_string(),
                    1 => "1 file open".to_string(),
                    n => format!("{n} files open"),
                };
                let globs = if f.globs.is_empty() { "no file names".to_string() } else { f.globs.join(", ") };
                let name = f.name.clone();
                let head = view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(ui(f.name.clone()).text_sm().font_weight(FontWeight::MEDIUM))
                                    .child(view().px_1p5().py(px(1.0)).rounded_md().bg(tag_bg).child(ui(tag).text_xs().text_color(tag_c))),
                            )
                            .child(mono(f.template.clone()).truncate().mt_1().text_xs().text_color(theme().hint()))
                            .child(ui(format!("Applies to {globs} · {used}")).mt_0p5().text_xs().text_color(theme().faint())),
                    )
                    .child(
                        view()
                            .h(px(size::ROW_H))
                            .px_2p5()
                            .rounded_md()
                            .justify_center()
                            .border_1()
                            .border_color(theme().primary_border())
                            .cursor_pointer()
                            .test_id(&format!("format-edit-{}", f.id))
                            .on_press(move || crate::log_format_ui::open(w, &name))
                            .child(ui("Edit…").text_color(theme().primary)),
                    );
                let key = FormatKey::Format(f.id.clone());
                entries.push((key.clone(), tpl::entry(w, key, f.name.clone(), head)));
            }
            // Highlight Templates under a Log Format that is no longer in the library stay findable (and deletable).
            for key in tpl::orphan_keys() {
                let head = view().child(ui("Log Format not found").text_sm().font_weight(FontWeight::MEDIUM)).child(
                    ui(format!("“{}” is not in the library now. Its Highlight Templates are kept in case it comes back.", key.as_str())).whitespace_normal().mt_1().text_xs().text_color(theme().faint()),
                );
                entries.push((key.clone(), tpl::entry(w, key.clone(), key.as_str().to_string(), head)));
            }
            if let Some(at) = w.set.tpl.focus.get().and_then(|k| entries.iter().position(|(e, _)| *e == k)) {
                let first = entries.remove(at);
                entries.insert(0, first);
            }
            let mut list = view().test_id("formats-list");
            for (_, e) in entries {
                list = list.child(e);
            }
            list
        }))
}

