//! Device Settings: Tags, Agents, Remove, Refresh and Save. Tags and Agents are also what the
//! name dialog of Add Device asks, under Name (`tags_and_agents`).

use crate::devices::settings::TAG_INPUT_W;
use crate::devices::settings::section;
use crate::devices::settings::section_help;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::kit::Appearance;
use crate::kit::overlay::tip_wrapped;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use log_core::device::Store;
use nsh_base::theme;
use super::form::ADDING;
use super::form::Mode;
use super::form::draft;
use super::form::check;
use super::form::edit;
use super::form::split_host;
use super::super::FormError;

/// Tags (no Device Group: the dock is flat): chips and a field to add one.
pub(super) fn tags(v: View, w: Ws, n: &str) -> View {
    tags_with(v, w, n, signal(String::new()))
}

/// Tags and Agents of the draft in Add Device, for the name dialog. `new_tag` is the field's text,
/// kept by the caller.
pub(in crate::devices) fn tags_and_agents(w: Ws, new_tag: Signal<String>) -> impl IntoElement {
    agents(tags_with(view().gap_1(), w, ADDING, new_tag), w, ADDING, Mode::Create)
}

/// Adds `text`, trimmed, to the tags: nothing when it is empty or there already.
pub(in crate::devices) fn add_tag(d: &mut Device, text: &str) {
    let t = text.trim();
    if !t.is_empty() && !d.tags.iter().any(|x| x == t) {
        d.tags.push(t.to_string());
    }
}

fn tags_with(v: View, w: Ws, n: &str, new_tag: Signal<String>) -> View {
    let nt = n.to_string();
    let listed = computed(move || draft(w, &nt).map(|d| d.tags).unwrap_or_default());
    let nc = n.to_string();
    // By tag, so adding or removing one keeps the rest, and the field with its focus.
    let chips = view().flex_row().flex_wrap().gap_1p5().items_center().child(each(listed, |t: &String| t.clone(), move |t, _| {
        let n = nc.clone();
        let t = t.get_untracked();
        let t2 = t.clone();
        removable_chip(ui(t.clone()).text_xs().text_color(theme().fg_2()), format!("Remove {t}"), format!("set-tag-x-{t}"), move || edit(w, &n, |d| d.tags.retain(|x| x != &t2)))
    }));
    let n4 = n.to_string();
    let chips = chips.child(
        // Small: as high as the chips it stands beside.
        view().flex_none().w(px(TAG_INPUT_W)).child(
            field()
                .sized(FieldSize::Small)
                .words()
                .placeholder("Add a tag")
                .value(new_tag)
                .on_change(move |s: &str| new_tag.set(s.to_string()))
                .on_submit(move |s: &str| {
                    new_tag.set(String::new());
                    edit(w, &n4, |d| add_tag(d, s));
                })
                .test_id("set-tag-new"),
        ),
    );
    v.child(section("Tags")).child(chips)
}

/// Agents: the "Agents may use this Device" box (off by default; an agent
/// over MCP cannot change it). It only counts while Settings › Agents ›
/// Allow devices is on, which the line under it says. On a Device's own
/// Settings "Settings › Agents" opens that page (the draft is kept); in the
/// name dialog of Add Device it is plain text: the dialog covers the window, and
/// leaving it would drop the draft.
pub(super) fn agents(v: View, w: Ws, n: &str, mode: Mode) -> View {
    let (n2, nc) = (n.to_string(), n.to_string());
    let checked = computed(move || draft(w, &nc).is_some_and(|d| d.agents));
    let allowed = computed(move || w.set.prefs().with(|p| p.switch(log_core::prefs::MCP_DEVICES)));
    let line = dynamic(move || {
        let lead = if allowed.get() { "Allow devices is on in" } else { "Agents will see it once Allow devices is on in" };
        if mode == Mode::Edit {
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .child(note(format!("{lead} "), NoteTone::Hint).flex_shrink(1.0).min_w(px(0.0)))
                .child(link_btn("Settings › Agents", "set-agents-link").on_press(move || w.open_settings(log_core::prefs::SetPage::Agents)))
                .child(note(".", NoteTone::Hint))
        } else {
            view().child(note(format!("{lead} Settings › Agents."), NoteTone::Hint))
        }
    });
    v.child(section("Agents"))
        .child(
            checkbox("Agents may use this Device", "set-agents")
                .checked(checked)
                .label(ui("Agents may use this Device").text_color(theme().foreground))
                .on_change(move |_| edit(w, &n2, |d| d.agents = !d.agents)),
        )
        .child(view().pt_1p5().test_id("set-agents-line").child(line))
}

/// A Device's name in the Remove question: a name with no space in it would not wrap.
const ASKED_NAME_CHARS: usize = 40;

/// Remove (asks first).
pub(super) fn remove(v: View, w: Ws, n: &str) -> View {
    let ask = signal(false);
    let n5 = n.to_string();
    v.child(section_help("Remove", "Log Spaces that read from this device keep the lines they already have.")).child(dynamic(move || {
        let n = n5.clone();
        if ask.get() {
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(note(format!("Delete {}? This cannot be undone.", cut_middle(&n, ASKED_NAME_CHARS)), NoteTone::Error).flex_shrink(1.0).min_w(px(0.0)).tooltip(tip_wrapped(n.clone())))
                .child(btn("Delete", "set-delete-go").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(move || crate::devices::remove(w, &n)))
                .child(btn("Cancel", "set-delete-cancel").on_press(move || ask.set(false)))
        } else {
            view().flex_row().child(btn("Delete Device…", "set-delete").on_press(move || ask.set(true)))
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
    split_host(w, name);
    let Some(d) = w.dev.drafts.with(|m| m.get(name).cloned()) else { return };
    if !check(w, name, &d) {
        return;
    }
    // Logcat defaults with an option refused: not saved, and why. Its apps are not on the form, so they never block a Save (following says why).
    if d.kind == Kind::Adb {
        if let Some(why) = crate::devices::logcat_advanced::blocked_by(&d.logcat_advanced, "", &[]) {
            return w.dev.form_error.set(Some(FormError::line(name, why)));
        }
    }
    // The same save as "Devices: Edit Device" (renamed: its tab follows the new name).
    match crate::devices::cmds::save_device(w, name, &d, false) {
        Ok(()) => {
            w.dev.drafts.update(|m| {
                m.remove(name);
            });
            w.say(format!("Saved {}", d.name));
            crate::devices::settings::keep_secret(w, &d.name);
        }
        Err(e) => w.dev.form_error.set(Some(FormError::line(name, e))),
    }
}
