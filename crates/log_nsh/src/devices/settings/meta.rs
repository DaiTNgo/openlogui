//! Device Settings: Default Logs, Variables, Tags, Agents, Remove, Refresh and Save.

use crate::devices::settings::TAG_INPUT_W;
use crate::devices::settings::TAG_X;
use crate::devices::settings::VARS_MIN_H;
use crate::devices::settings::field;
use crate::devices::settings::section;
use crate::devices::settings::section_help;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use log_core::device::Store;
use log_core::device::not_kept_text;
use log_core::device::parse_vars;
use log_core::device::vars_text;
use nsh_base::theme;
use nsh_core::AccessibilityRole;
use nsh_core::AccessibilityState;
use nsh_core::Checked;
use nsh_core::element::input;
use nsh_icon_lucide::Lucide;
use super::form::Mode;
use super::form::check;
use super::form::draft;
use super::form::edit;
use super::super::FormError;

/// Default Logs: paths or globs ticked when the Device is opened without a path.
pub(super) fn default_logs(v: View, w: Ws, n: &str) -> View {
    v.child(section("Default Logs"))
        .child(field(w, n, "Paths or globs, comma-separated", "set-default-logs", true, |d| d.default_logs.clone(), |d, s| d.default_logs = s.to_string()))
}

/// Variables: the Device Variables, one `name = value` a line. A Terminal
/// Command run on this Device gets `{name}` filled with the value instead of
/// asking for it. What is typed stays in the field; the draft takes the good
/// lines, and every line not kept is named under it (the first three, then
/// how many more), so reopening shows nothing the user was not warned of.
/// The text follows the draft: what another part of the form writes to the
/// Variables (the Default app chips set `package`), a Revert and a Refresh
/// show here; while the draft already holds what the text says, the text is
/// left alone (a typed comment or a line not kept stays).
pub(super) fn variables(v: View, w: Ws, n: &str) -> View {
    let typed = signal(draft(w, n).map(|d| vars_text(&d.variables)).unwrap_or_default());
    let nf = n.to_string();
    effect(move || {
        let Some(d) = draft(w, &nf) else { return };
        if parse_vars(&typed.get_untracked()).0 != d.variables {
            typed.set(vars_text(&d.variables));
        }
    });
    let n2 = n.to_string();
    let field = input()
        .multiline(true)
        .w_full()
        .min_h(px(VARS_MIN_H))
        .px_2()
        .py_1p5()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .font_family(crate::kit::mono_family())
        .text_xs()
        .placeholder("name = value")
        .label("Variables, one name = value a line")
        .value(typed)
        .on_change(move |s: &str| {
            typed.set(s.to_string());
            let (vars, _) = parse_vars(s);
            edit(w, &n2, move |d| d.variables = vars);
        })
        .test_id("set-vars");
    let line = dynamic(move || {
        let said = not_kept_text(&parse_vars(&typed.get()).1);
        let mut v = view().test_id("set-vars-line");
        if said.is_empty() {
            return v;
        }
        v = v.pt_1p5();
        for (i, s) in said.into_iter().enumerate() {
            v = v.child(view().test_id(&format!("set-vars-not-kept-{i}")).child(text(s).font_family(sans()).text_xs().text_color(theme().warn_text())));
        }
        v
    });
    v.child(section_help("Variables", "A Terminal Command run on this Device fills {name} with its value. For example: log_dir = /srv/api/logs")).child(field).child(line)
}

/// A chip: `base` (a plain view, or a pressable one) as the pill the form's chips share (Tags,
/// the Default apps, the `~/.ssh/config` Hosts).
pub(in crate::devices) fn chip_pill(base: View) -> View {
    base.flex_row().items_center().gap_1().h(px(size::BTN_SM)).px_2().rounded_full().bg(theme().muted)
}

/// The close mark at the end of a chip.
pub(super) fn chip_x(label: &str, id: &str, go: impl Fn() + 'static) -> View {
    view().cursor_pointer().label(label.to_string()).test_id(id).on_press(go).child(icon(Lucide::X, TAG_X).text_color(theme().muted_foreground))
}

/// Tags (no Device Group: the dock is flat): chips and a field to add one.
pub(super) fn tags(v: View, w: Ws, n: &str, d: &Device) -> View {
    let mut chips = view().flex_row().flex_wrap().gap_1p5().items_center();
    for t in d.tags.clone() {
        let n = n.to_string();
        let t2 = t.clone();
        chips = chips.child(chip_pill(view()).child(ui(t.clone()).text_xs().text_color(theme().fg_2())).child(chip_x(&format!("Remove {t}"), &format!("set-tag-x-{t}"), move || edit(w, &n, |d| d.tags.retain(|x| x != &t2)))));
    }
    let new_tag = signal(String::new());
    let n4 = n.to_string();
    chips = chips.child(
        input()
            .w(px(TAG_INPUT_W))
            .h(px(size::BTN_SM))
            .px_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme().border)
            .font_family(sans())
            .text_xs()
            .placeholder("Add a tag")
            .value(new_tag)
            .on_change(move |s: &str| new_tag.set(s.to_string()))
            .on_submit(move |s: &str| {
                let t = s.trim().to_string();
                if !t.is_empty() {
                    edit(w, &n4, |d| {
                        if !d.tags.contains(&t) {
                            d.tags.push(t.clone())
                        }
                    });
                }
            })
            .test_id("set-tag-new"),
    );
    v.child(section("Tags")).child(chips)
}

/// Agents: the "Agents may use this Device" box (off by default; an agent
/// over MCP cannot change it). It only counts while Settings › Agents ›
/// Allow devices is on, which the line under it says. On a Device's own
/// Settings "Settings › Agents" opens that page (the draft is kept); in the
/// Add Device dialog it is plain text: the dialog covers the window, and
/// leaving it would drop the draft.
pub(super) fn agents(v: View, w: Ws, n: &str, d: &Device, mode: Mode) -> View {
    let n2 = n.to_string();
    let allowed = w.set.prefs().with(|p| p.switch(log_core::prefs::MCP_DEVICES));
    let lead = if allowed { "Allow devices is on in" } else { "Agents will see it once Allow devices is on in" };
    let note = |t: String| text(t).font_family(sans()).text_xs().text_color(theme().hint());
    let line = if mode == Mode::Edit {
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .child(note(format!("{lead} ")))
            .child(text_btn("Settings › Agents", "set-agents-link", move || w.open_settings(log_core::prefs::SetPage::Agents)))
            .child(note(".".to_string()))
    } else {
        view().child(note(format!("{lead} Settings › Agents.")))
    };
    let flip = press_of(move || edit(w, &n2, |d| d.agents = !d.agents));
    v.child(section("Agents"))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .label("Agents may use this Device")
                .role(AccessibilityRole::Checkbox)
                .accessibility_state(AccessibilityState { checked: Some(if d.agents { Checked::True } else { Checked::False }), ..AccessibilityState::default() })
                .test_id("set-agents")
                .on_press(run_of(&flip))
                .child(checkbox_in_row(d.agents, size::ICON, theme().primary, Lucide::Check, "Agents may use this Device", &flip))
                .child(ui("Agents may use this Device").text_color(theme().foreground)),
        )
        .child(line.pt_1p5().test_id("set-agents-line"))
}

/// Remove (asks first).
pub(super) fn remove(v: View, w: Ws, n: &str) -> View {
    let ask = signal(false);
    let n5 = n.to_string();
    v.child(section_help("Remove", "Log Spaces that read from this device keep the lines they already have.")).child(dynamic(move || {
        let n = n5.clone();
        if ask.get() {
            view()
                .flex_row()
                .gap_2()
                .items_center()
                .child(ui(format!("Delete {n}? This cannot be undone.")).text_color(theme().destructive))
                .child(crate::devices::tab::button("Delete", "set-delete-go", true, move || crate::devices::remove(w, &n)))
                .child(crate::devices::tab::button("Cancel", "set-delete-cancel", false, move || ask.set(false)))
        } else {
            view().flex_row().child(crate::devices::tab::button("Delete Device…", "set-delete", false, move || ask.set(true)))
        }
    }))
}

/// Refresh from config: the Device takes what its Host says now; the form shows it.
pub(super) fn refresh(w: Ws, name: &str) {
    let mut store = Store::load();
    match store.refresh_from_config(name) {
        Ok(ch) if ch.is_empty() => w.say(format!("{name} is the same as ~/.ssh/config")),
        Ok(ch) => {
            w.dev.reload();
            w.dev.drafts.update(|m| {
                m.remove(name);
            });
            w.say(format!("Refreshed {name} from ~/.ssh/config: {}", ch.join(", ")));
        }
        Err(e) => w.say(e),
    }
}

pub(super) fn save(w: Ws, name: &str) {
    let Some(d) = w.dev.drafts.with(|m| m.get(name).cloned()) else { return };
    if !check(w, name, &d) {
        return;
    }
    // Logcat defaults with an option refused, or apps with a layout that has no pid: not saved, and why.
    if d.kind == Kind::Adb {
        if let Some(why) = crate::devices::logcat_advanced::blocked_by(&d.logcat_advanced, "", &d.apps()) {
            return w.dev.form_error.set(Some(FormError { key: name.to_string(), text: why, field: None }));
        }
    }
    // The same save as "Devices: Edit Device" (renamed: its tab follows the new name).
    match crate::devices::cmds::save_device(w, name, &d, false) {
        Ok(()) => {
            w.dev.drafts.update(|m| {
                m.remove(name);
            });
            w.say(format!("Saved {}", d.name));
        }
        Err(e) => w.dev.form_error.set(Some(FormError { key: name.to_string(), text: e, field: None })),
    }
}
