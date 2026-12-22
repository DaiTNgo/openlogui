//! Highlight Templates in the Highlights panel (openspec change
//! `per-space-highlight-templates`, sections 4 and 5): the title's picker, the
//! ● and what it offers (Back to template, Save to template, Save as new
//! template), the "template changed" line with "See differences", copy and
//! paste of rules, and what a Log Space does when its format changes or a
//! Template is deleted. The pure logic is `hl_template`; the library of
//! Templates is `hl_template_store`; the list in force of the tab shown is
//! `crate::highlight::of_view::highlights_of` (see `agent_group`) and `Highlights::change_hl`.

use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use log_core::hl_template::{FormatKey, HlRule, Source, SpaceHighlights, Template, TemplateChanged, TemplateId, from_clipboard_text, to_clipboard_text};
use log_core::hl_template_store::{self as templates};
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use nsh_core::element::desktop::{MenuItem, popup_menu};
use nsh_core::element::input;
use nsh_core::keyboard::KeyEvent;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::highlight::paint::{RULE_COLOR_NAMES, Rule, RuleKind, rule_colors};
use nsh_core::keymap::When;
use nsh_core::{DragEvent, DragValue};

// ----- the format of a Log Space ---------------------------------------------------

/// The format key of the tab `view` shows (its Log Space's reading).
pub(crate) fn key_of_view(w: Ws, view: ViewId) -> FormatKey {
    let id = if view.is_user() { crate::highlight::of_view::user_space(w) } else { w.views.with_untracked(|vs| vs.iter().find(|v| v.id == view).map(|v| v.file)).and_then(|file| file.with_untracked(|f| f.as_ref().map(|f| f.id))) };
    id.and_then(|id| w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.format_key()))).unwrap_or(FormatKey::AutoDetect)
}

/// The name of the format `key` for a menu.
pub(crate) fn format_name(key: &FormatKey) -> String {
    match key {
        FormatKey::AutoDetect => "Auto-detect".to_string(),
        FormatKey::Format(id) => crate::formats::library().into_iter().find(|f| f.id == *id).map_or_else(|| id.clone(), |f| f.name),
    }
}

// ----- what the panel reads ----------------------------------------------------------

/// The Highlight state of the tab shown with the format key it reads with,
/// tracked (a panel using it is drawn again when it changes).
fn tracked_state(w: Ws) -> Option<(SpaceHighlights, FormatKey)> {
    let _ = w.groups.templates().get();
    let shown = w.shown.get();
    if shown.is_user() {
        let id = w.shown_key.get()?.0;
        return w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| (e.highlights.clone(), e.format_key())));
    }
    let v = w.views.with_untracked(|vs| vs.iter().find(|v| v.id == shown).copied())?;
    let h = v.highlights?.get();
    let id = v.file.with(|f| f.as_ref().map(|f| f.id))?;
    let key = w.spaces.with(|s| s.iter().find(|e| e.id == id).map(|e| e.format_key())).unwrap_or(FormatKey::AutoDetect);
    Some((h, key))
}

/// What the Highlights title and the rows under it say.
#[derive(Clone, PartialEq, Debug)]
pub struct Info {
    /// The picker's text: the Template's name, "● " when edited, "was deleted", or "No template".
    pub title: String,
    pub name: Option<String>,
    /// The ●: an own list copied from a Template that still exists.
    pub edited: bool,
    /// The Template followed or copied from was deleted.
    pub gone: bool,
    pub notice: Option<TemplateChanged>,
    /// The Template this list is tied to, if any.
    pub template: Option<TemplateId>,
    /// How many other Log Spaces follow that Template ("Save to template" changes them).
    pub followers: usize,
}

fn info(w: Ws) -> Info {
    let Some((h, _)) = tracked_state(w) else {
        return Info { title: "No template".into(), name: None, edited: false, gone: false, notice: None, template: None, followers: 0 };
    };
    let template = h.linked_template();
    let followers = template.map_or(0, |t| w.spaces.with(|v| v.iter().filter(|e| e.highlights.following_id() == Some(t)).count()));
    templates::with(|s| {
        let head = h.header(s);
        let title = match (&head.name, head.edited, head.gone) {
            (n, _, true) => format!("“{}” was deleted", n.as_deref().unwrap_or("Template")),
            (Some(n), true, _) => format!("{n} ●"),
            (Some(n), false, _) => n.clone(),
            (None, ..) => "No template".to_string(),
        };
        Info { title, name: head.name, edited: head.edited, gone: head.gone, notice: h.changed_notice(s), template, followers }
    })
}

/// Whether the tab shown has a "template changed" line: the Highlights
/// button of the dock's footer shows a dot while its panel does not (the
/// Log Space's row in the sidebar shows nothing).
pub fn has_notice(w: Ws) -> bool {
    info(w).notice.is_some()
}

// ----- the title ----------------------------------------------------------------------

/// The picker in the Highlights title: the Template followed (with ●), and
/// the menu of the Templates of the format.
pub fn picker_button(w: Ws, put: crate::highlight::of_view::Put) -> View {
    let info = computed(move || info(w));
    row_btn()
        .h(px(size::BTN_SM))
        .gap_1()
        .px_1p5()
        .rounded_md()
        .min_w(px(0.0))
        .max_w(px(150.0))  // token-ok: the widest the name takes
        .label("Highlight Template: the list this Log Space follows")
        .test_id("hl-template")
        .on_press(move || pick_menu(w, put))
        .child(ui(move || SharedString::from(info.get().title)).truncate().text_xs().text_color(theme().foreground).test_id("hl-template-title"))
        .child(icon(Lucide::ChevronDown, size::ICON_XS).text_color(theme().muted_foreground))
}

/// The picker's menu: the Templates of the format (★ the default, ✓ the one
/// followed), "Only this Log Space", "Save as new template…" and "Manage
/// templates of ‹format›…".
fn pick_menu(w: Ws, put: crate::highlight::of_view::Put) {
    let view = w.shown.get_untracked();
    let Some(h) = crate::highlight::of_view::highlights_of(w, view) else { return };
    let key = key_of_view(w, view);
    let following = h.following_id();
    let mut items: Vec<MenuItem> = templates::with(|s| {
        s.templates(&key)
            .iter()
            .map(|t| {
                let (id, star) = (t.id, s.default_id(&key) == Some(t.id));
                MenuItem::new(format!("{}{}", if star { "★ " } else { "" }, t.name)).checked(following == Some(id)).on_select(move || choose_template(w, put, id))
            })
            .collect()
    });
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    let own_only = matches!(&h.source, Source::Own { from: None, .. });
    items.push(MenuItem::new("Only this Log Space").checked(own_only).on_select(move || choose_none(w, put)));
    items.push(MenuItem::new("Save as new template…").on_select(move || open_save_box(w)));
    items.push(MenuItem::separator());
    let name = format_name(&key);
    let k = key.clone();
    items.push(MenuItem::new(format!("Manage templates of {name}…")).on_select(move || manage_templates(w, k.clone())));
    let _ = popup_menu(items);
}

/// "Manage templates of ‹format›…": Settings ▸ Log Formats, at that format
/// (it reads `Ws::fh.manage`, the key to show, and sets it back to None).
pub fn manage_templates(w: Ws, key: FormatKey) {
    w.hl.manage.set(Some(key));
    w.open_settings(log_core::prefs::SetPage::Formats);
}

/// A pick in the menu: the tab follows Template `id`, its own list dropped. One Undo step.
fn choose_template(w: Ws, put: crate::highlight::of_view::Put, id: TemplateId) {
    let name = templates::with(|s| s.get(id).map(|t| t.name.clone())).unwrap_or_default();
    w.hl.change_hl(w, put, &format!("Follows the Highlight Template “{name}”"), |s, h| h.choose_template(s, id));
}

/// "Only this Log Space": an empty list of its own. One Undo step.
fn choose_none(w: Ws, put: crate::highlight::of_view::Put) {
    w.hl.change_hl(w, put, "Highlight Rules of this Log Space only", |_, h| {
        h.choose_none();
        true
    });
}

// ----- the rows under the title --------------------------------------------------------

/// Under the Highlights title: what a ● offers, the "template changed" line,
/// the differences, the name box of "Save as new template", and what the last paste skipped.
pub fn extras(w: Ws, put: crate::highlight::of_view::Put) -> View {
    let fh = w.hl;
    let info = computed(move || info(w));
    view()
        .child(dynamic(move || actions_row(w, put, info.get())))
        .child(dynamic(move || match info.get().notice {
            Some(n) => notice_row(w, put, n),
            None => view(),
        }))
        .child(dynamic(move || if fh.diff_open.get() { diff_panel(w, put) } else { view() }))
        .child(when(move || fh.save_open.get(), move || untracked(|| save_card(w, put))))
        .child(dynamic(move || {
            let n = fh.paste_note.get();
            if n.is_empty() {
                return view();
            }
            view().child(ui(n).pl_3().pb_1().text_xs().text_color(theme().warn_text()).test_id("hl-paste-note"))
        }))
}

fn caption(text: impl IntoReactive<SharedString>) -> Text {
    ui(text).text_xs().text_color(theme().faint())
}

/// While the list left its Template (●) or its Template is gone: Back to template, Save to template, Save as new template.
fn actions_row(w: Ws, put: crate::highlight::of_view::Put, i: Info) -> View {
    if !i.edited && !i.gone {
        return view();
    }
    let mut row = view().flex_row().flex_wrap().items_center().gap_1().px_2().pt_1().test_id("hl-template-actions");
    if i.edited {
        row = row.child(text_btn("Back to template", "hl-back", move || revert(w, put, "Went back to the template")));
        row = row.child(text_btn("Save to template", "hl-save-into", move || save_into(w, put)));
    }
    row = row.child(text_btn("Save as new template", "hl-save-new", move || open_save_box(w)));
    let mut col = view().child(row);
    if i.edited && i.followers > 0 {
        col = col.child(caption(format!("Save to template changes {} other {}", i.followers, if i.followers == 1 { "Log Space" } else { "Log Spaces" })).pl_3p5().pt_0p5().test_id("hl-followers"));
    }
    col
}

/// "Back to template" and "Take template": the own list is dropped and the Template followed again. One Undo step.
fn revert(w: Ws, put: crate::highlight::of_view::Put, toast: &str) {
    w.hl.diff_open.set(false);
    w.hl.change_hl(w, put, toast, |s, h| h.revert(s));
}

/// "Template changed": See differences, Take template, Dismiss.
fn notice_row(w: Ws, put: crate::highlight::of_view::Put, n: TemplateChanged) -> View {
    let fh = w.hl;
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1()
        .mx_2p5()
        .mt_1p5()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(colors::tint(theme().primary, 0.12))
        .test_id("hl-template-changed")
        .child(ui(format!("“{}” changed", n.name)).text_xs().text_color(theme().foreground).mr_1p5())
        .child(text_btn(move || SharedString::from(if fh.diff_open.get() { "Hide differences" } else { "See differences" }), "hl-diff", move || fh.diff_open.set(!fh.diff_open.get_untracked())))
        .child(text_btn("Take template", "hl-take-template", move || revert(w, put, "Took the template")))
        .child(text_btn("Dismiss", "hl-dismiss", move || dismiss(w, put)))
}

/// "Dismiss": the line is hidden until the Template changes again (kept across starts). Not an Undo step.
fn dismiss(w: Ws, put: crate::highlight::of_view::Put) {
    let view = w.shown.get_untracked();
    let Some(mut h) = crate::highlight::of_view::highlights_of(w, view) else { return };
    if templates::with(|s| h.dismiss(s)) {
        w.hl.diff_open.set(false);
        let _ = crate::highlight::of_view::set_highlights_of(w, put, view, h);
    }
}

// ----- See differences ------------------------------------------------------------------

/// The rules that differ between the own list and the Template it came from: those only the Template has ("Add"), those with another color or condition ("Take"), those only here.
fn diff_panel(w: Ws, put: crate::highlight::of_view::Put) -> View {
    let Some((h, _)) = tracked_state(w) else { return view() };
    let Some(d) = templates::with(|s| h.diff_from_template(s)) else { return view() };
    let mut panel = view().mx_2p5().my_1p5().py_1().rounded_md().border_1().border_color(theme().border).test_id("hl-diff-panel");
    if d.is_empty() {
        return panel.child(caption("No differences").px_2().py_1());
    }
    let head = |t: &'static str| caption(t).pl_2().pt_1p5();
    if !d.only_template.is_empty() {
        panel = panel.child(head("Only in the template"));
        for r in &d.only_template {
            panel = panel.child(diff_row(w, put, r, Some("Add"), None));
        }
    }
    if !d.changed.is_empty() {
        panel = panel.child(head("Different here"));
        for (own, tpl) in &d.changed {
            panel = panel.child(diff_row(w, put, tpl, Some("Take"), Some(own.text.clone())));
        }
    }
    if !d.only_own.is_empty() {
        panel = panel.child(head("Only in this Log Space"));
        for r in &d.only_own {
            panel = panel.child(diff_row(w, put, r, None, None));
        }
    }
    panel
}

/// A rule of the template in the differences, with its color; `button` takes it into this list.
/// `here` is what this Log Space has for it, in its tooltip.
fn diff_row(w: Ws, put: crate::highlight::of_view::Put, r: &HlRule, button: Option<&'static str>, here: Option<String>) -> View {
    let id = r.id;
    let mut row = view()
        .h(px(size::ROW_H))
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_2()
        .test_id(&format!("hl-diff-{id}"))
        .child(view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).rounded_sm().flex_none().bg(rgb(r.color.to_rgb(colors::tone()))))
        .child(mono(r.text.clone()).flex_1().min_w(px(0.0)).truncate().text_color(theme().foreground));
    if let Some(h) = here {
        row = row.label(format!("Here: {h}"));
    }
    if let Some(label) = button {
        row = row.child(text_btn(label, format!("hl-take-{id}"), move || take_rule(w, put, id, label)));
    }
    row
}

/// "Add" / "Take": the Template's rule `id` goes into the own list (replacing the rule with its id, else at the end). One Undo step.
fn take_rule(w: Ws, put: crate::highlight::of_view::Put, id: u64, label: &str) {
    let toast = if label == "Add" { "Added a rule from the template" } else { "Took a rule from the template" };
    w.hl.change_hl(w, put, toast, |s, h| h.take_rule(s, id));
}

// ----- Save to template, Save as new template ---------------------------------------------

/// Closes the "See differences" panel (a Command changed the list under it).
pub fn close_diff(w: Ws) {
    w.hl.diff_open.set(false);
}

/// What an Undo of a change to the library puts back, with the Highlight state of the tab.
#[derive(Clone, PartialEq)]
pub enum TemplateUndo {
    /// "Save to template": the Template's rules as they were (written back with a newer `rev`, so another Log Space that dismissed the line stays right).
    Rules { id: TemplateId, rules: Vec<HlRule> },
    /// "Save as new template": the Template made (deleted again).
    Created { id: TemplateId },
}

/// "Save to template": the own list is written into the Template it came from, which is followed again; the Log Spaces that follow it change with it. One Undo step that also puts the Template back.
fn save_into(w: Ws, put: crate::highlight::of_view::Put) {
    let view = w.shown.get_untracked();
    let Some(before) = crate::highlight::of_view::highlights_of(w, view) else { return };
    let Some((id, _)) = before.from() else { return };
    let Some((old, name)) = templates::with(|s| s.get(id).map(|t| (t.rules.clone(), t.name.clone()))) else { return };
    let mut h = before.clone();
    // The library is changed here (and tells the windows): not inside `with`.
    if templates::update(|s| h.save_into_template(s)).is_none() {
        return;
    }
    let space = crate::highlight::of_view::user_space(w).unwrap_or(0);
    if crate::highlight::of_view::set_highlights_of(w, put, view, h).is_err() {
        return;
    }
    w.hl.diff_open.set(false);
    w.did(format!("Saved the list into the template “{name}”"), crate::highlight::Undo::TemplateHighlights { view, space, before: Box::new(before), template: TemplateUndo::Rules { id, rules: old } });
}

/// The Undo of Save to template / Save as new template: the library as it was, and the tab's Highlight state.
pub fn put_template_back(w: Ws, put: crate::highlight::of_view::Put, view: ViewId, space: u64, before: SpaceHighlights, template: TemplateUndo) {
    let mut before = before;
    match template {
        TemplateUndo::Rules { id, rules } => {
            if let Some(rev) = templates::update(|s| s.save_into(id, rules)) {
                // The list it came from is the Template as it is now (its old rules): no "changed" line.
                if let Source::Own { from: Some(f), .. } = &mut before.source {
                    if f.0 == id {
                        f.1 = rev;
                    }
                }
            }
        }
        TemplateUndo::Created { id } => {
            if let Some(d) = templates::update(|s| s.delete(id)) {
                crate::highlight::of_view::forget_template(w, put, &d.template);
            }
        }
    }
    crate::highlight::of_view::put_highlights_back(w, put, view, space, before);
}

/// The name box of "Save as new template…", with a name to start from: the Template's with a number ("Crash 2").
fn open_save_box(w: Ws) {
    let fh = w.hl;
    let view = w.shown.get_untracked();
    let Some(h) = crate::highlight::of_view::highlights_of(w, view) else { return };
    let key = key_of_view(w, view);
    let name = templates::with(|s| match h.header(s).name {
        Some(n) => s.suggest_name(&key, &n),
        None if s.name_is_free(&key, "Template", None) => "Template".to_string(),
        None => s.suggest_name(&key, "Template"),
    });
    fh.save_name.set(name);
    fh.save_err.set(String::new());
    fh.save_open.set(true);
}

fn close_save_box(w: Ws) {
    w.hl.save_open.set(false);
    w.hl.save_err.set(String::new());
}

/// Enter in the name box: a new Template with the list in force (the switches are not written) under the format of the Log Space, followed from now on. A name taken or empty is said and the box stays.
fn commit_save(w: Ws, put: crate::highlight::of_view::Put) {
    let fh = w.hl;
    let view = w.shown.get_untracked();
    let Some(before) = crate::highlight::of_view::highlights_of(w, view) else { return close_save_box(w) };
    let key = key_of_view(w, view);
    let name = fh.save_name.get_untracked();
    let mut h = before.clone();
    match templates::update(|s| h.save_as_new(s, &key, &name)) {
        Err(e) => fh.save_err.set(e.to_string()),
        Ok(id) => {
            let space = crate::highlight::of_view::user_space(w).unwrap_or(0);
            if crate::highlight::of_view::set_highlights_of(w, put, view, h).is_ok() {
                close_save_box(w);
                w.did(format!("Saved the list as the template “{}”", name.trim()), crate::highlight::Undo::TemplateHighlights { view, space, before: Box::new(before), template: TemplateUndo::Created { id } });
            }
        }
    }
}

fn save_card(w: Ws, put: crate::highlight::of_view::Put) -> View {
    let fh = w.hl;
    view()
        .mx_2p5()
        .my_2()
        .p_2()
        .gap_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .test_id("hl-save-card")
        .child(caption("Save as a new Highlight Template"))
        .child(
            input()
                .h(px(size::BTN))
                .px_1p5()
                .rounded_md()
                .border_1()
                .border_color(move || if fh.save_err.get().is_empty() { theme().border } else { theme().destructive })
                .font_family(sans())
                .text_xs()
                .label("The name of the new Highlight Template")
                .value(fh.save_name)
                .auto_focus(true)
                .select_text_on_focus(true)
                .on_change(move |s: &str| {
                    fh.save_name.set(s.to_string());
                    fh.save_err.set(String::new());
                })
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |_: &str| commit_save(w, put))
                .on_key_press(move |k: &str| {
                    if k == "Escape" {
                        close_save_box(w);
                    }
                })
                .test_id("hl-save-name"),
        )
        .child(dynamic(move || {
            let e = fh.save_err.get();
            if e.is_empty() {
                return view();
            }
            view().child(ui(e).text_xs().text_color(theme().destructive).test_id("hl-save-error"))
        }))
        .child(view().flex_row().items_center().child(spacer()).child(text_btn("Cancel", "hl-save-cancel", move || close_save_box(w))).child(text_btn("Save", "hl-save-ok", move || commit_save(w, put))))
}

// ----- a Template deleted --------------------------------------------------------------------

/// Deletes Highlight Template `id` (Settings ▸ Log Formats): the Log Spaces and Agent Tabs that followed it keep its rules as their own lists, and the status bar says so with an Undo that gives the Template back and has them follow it again. Whether there was such a Template.
pub fn delete_template(w: Ws, put: crate::highlight::of_view::Put, id: TemplateId) -> bool {
    let Some(d) = templates::update(|s| s.delete(id)) else { return false };
    let followers = crate::highlight::of_view::forget_template(w, put, &d.template);
    let name = d.template.name.clone();
    w.did(format!("Deleted the Highlight Template “{name}”"), crate::highlight::Undo::TemplateDeleted { deleted: Box::new(d), followers });
    true
}

// ----- Copy and Paste ----------------------------------------------------------------------------

/// "Copy" (rule `only`) or "Copy all": the rules in force, one a line, on the clipboard (no switches).
pub fn copy_rules(w: Ws, only: Option<u64>) {
    let Some(h) = crate::highlight::of_view::highlights_of(w, w.shown.get_untracked()) else { return };
    let mut rules = templates::with(|s| h.rules(s));
    if let Some(id) = only {
        rules.retain(|r| r.id == id);
    }
    if rules.is_empty() {
        return;
    }
    let _ = set_clipboard_text(to_clipboard_text(&rules));
    w.say(format!("Copied {}", plural(rules.len(), "Highlight Rule")));
}

/// "Paste" (the rules join the end of the list; a condition already there takes the pasted color) or "Paste and replace all". Lines that cannot be read are skipped and counted under the title. One Undo step, and an edit away from the Template.
pub fn paste(w: Ws, put: crate::highlight::of_view::Put, replace: bool) {
    let fh = w.hl;
    let text = clipboard_text();
    spawn(async move {
        let text = text.await;
        let cols = fh.columns.get_untracked();
        let pasted = from_clipboard_text(&text, &cols, colors::tone(), &mut || templates::next_rule_id());
        let skipped = pasted.skipped;
        let note = if skipped > 0 { format!("{} skipped", plural(skipped, "line")) } else { String::new() };
        if pasted.rules.is_empty() {
            fh.paste_note.set(note);
            w.say(if skipped > 0 { "Nothing to paste: no line was a Highlight Rule".to_string() } else { "Nothing to paste".to_string() });
            return;
        }
        let rules = pasted.rules;
        let toast = if replace { "Replaced the Highlight Rules with the pasted ones" } else { "Pasted Highlight Rules" };
        fh.change_hl(w, put, toast, |s, h| h.paste(s, rules, replace));
        fh.paste_note.set(note);
    });
}

fn section_items(w: Ws, put: crate::highlight::of_view::Put) -> Vec<MenuItem> {
    let empty = crate::highlight::of_view::highlights_of(w, w.shown.get_untracked()).is_none_or(|h| templates::with(|s| h.rules(s).is_empty()));
    vec![
        MenuItem::new("Copy all").disabled(empty).on_select(move || copy_rules(w, None)),
        MenuItem::new("Paste").on_select(move || paste(w, put, false)),
        MenuItem::new("Paste and replace all").on_select(move || paste(w, put, true)),
    ]
}

/// The menu of the Highlights section (right click on its empty places): Copy all, Paste, Paste and replace all, then the View Settings items of every Side Panel (`view_settings`, handed in by the shell: `view/` is above `highlight/`).
pub fn section_menu(w: Ws, put: crate::highlight::of_view::Put, view_settings: Vec<MenuItem>) {
    let mut items = section_items(w, put);
    items.push(MenuItem::separator());
    items.extend(view_settings);
    let _ = popup_menu(items);
}

/// The menu of rule `id` (right click on it): Copy, then the section's.
pub fn rule_menu(w: Ws, put: crate::highlight::of_view::Put, id: u64, view_settings: Vec<MenuItem>) {
    let mut items = vec![MenuItem::new("Copy").on_select(move || copy_rules(w, Some(id))), MenuItem::separator()];
    items.extend(section_items(w, put));
    items.push(MenuItem::separator());
    items.extend(view_settings);
    let _ = popup_menu(items);
}

/// What the panel gets from folders above this one, passed in by the dock.
#[derive(Clone, Copy)]
pub(crate) struct Up {
    /// The "Copy as View Settings" items of the panel's menus (`view/`).
    pub share_items: fn(Ws) -> Vec<MenuItem>,
    /// Whether a rule on this column matches nothing here (shown dimmed, `view/`).
    pub column_gone: fn(Ws, &str) -> bool,
    /// The Text Highlights section (`marks/`).
    pub text_highlights: fn(Ws) -> AnyElement,
    /// The write of the Highlight state the Log Spaces keep (`spaces/`).
    pub put: crate::highlight::of_view::Put,
}

// ----- the Highlights panel of the right dock ----------------------------------------
// (`shell/right_dock.rs` keeps the dock and calls `highlights_panel`.)

/// Payload carried when dragging a Highlight Rule row (`nsh 0.10.0`).
#[derive(Clone, Copy)]
struct RuleDrag(u64);

/// The empty Highlights panel's hint inset (its own).
const HINT_X: f32 = 18.0;
/// A Highlight Palette swatch to pick (new rule, recolor).
const SWATCH: f32 = 18.0;
/// The swatches under a rule being recolored: past its grip, under its color.
const RECOLOR_X: f32 = 30.0;
/// Why a rule being edited was not taken: under its condition field.
const EDIT_ERR_X: f32 = 42.0;

/// The Highlights panel: New rule, then the rules with their switch and remove button.
pub(crate) fn highlights_panel(w: Ws, up: Up) -> View {
    let fh = w.hl;
    let sum = move || {
        let off = w.marks.hl_off().get();
        let texts = w.marks.kept().with(|k| k.highlights.iter().filter(|h| !off.contains(&h.key())).count());
        SharedString::from(format!("{} on", fh.rules.with(|r| r.iter().filter(|r| r.on).count()) + texts))
    };
    let new_btn = row_btn()
        .h(px(size::BTN_SM))
        .gap_1()
        .px_1p5()
        .rounded_md()
        .label("New Highlight Rule")
        .test_id("hl-new")
        .on_press(move || {
            fh.new_open.set(!fh.new_open.get_untracked());
            fh.new_err.set(String::new());
        })
        .child(icon(Lucide::Plus, size::ICON_XS).text_color(theme().primary))
        .child(ui("New rule").text_xs().text_color(theme().primary));
    // Focus goes to a neighbor when the focused rule's × removes it (or Undo takes its add back).
    let rf = crate::kit::row_focus::RowFocus::new(move || fh.rules.with(|v| v.iter().map(|r| r.id).collect()));
    // The picker of the Highlight Template this Log Space follows sits in the title, before New rule.
    let actions = view().flex_row().items_center().gap_1().child(crate::highlight::panel::picker_button(w, up.put)).child(new_btn);
    view()
        .on_context_menu(move |_: &ContextMenuEvent| section_menu(w, up.put, (up.share_items)(w)))
        .child(panel_head(Panel::Highlights.label(), sum, Some(actions)))
        .child(untracked(|| crate::highlight::panel::extras(w, up.put)))
        .child(when(move || fh.new_open.get(), move || untracked(|| new_rule(w, up.put))))
        .child(dynamic(move || {
            let rules = fh.rules.get();
            if rules.is_empty() {
                return view().pt_2p5().px(px(HINT_X)).child(text("A Highlight Rule paints every row that matches it.").font_family(sans()).text_xs().text_color(theme().hint()));
            }
            // Built again when a rule starts or ends being edited or recolored,
            // not while its field is typed in.
            let (editing, recolor) = (fh.editing.get(), fh.recolor.get());
            let mut list = view().pt_1().test_id("hl-rules");
            for r in rules {
                let id = r.id;
                list = list.child(rule_row(w, r, editing == Some(id), up, &rf));
                if recolor == Some(id) {
                    list = list.child(recolor_row(w, up.put, id));
                }
            }
            list
        }))
        // Esc closes the field of a rule being edited, or its swatches.
        .child(when(move || fh.editing.get().is_some() || fh.recolor.get().is_some(), move || {
            let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
            on_key_with("escape", always, move |_| {
                fh.cancel_edit();
                fh.recolor.set(None);
            });
            view()
        }))
        // The Text Highlights (H): drawn by `marks/`, which writes them.
        .child((up.text_highlights)(w))
}

fn new_rule(w: Ws, put: crate::highlight::of_view::Put) -> View {
    let fh = w.hl;
    let add = move || fh.add_rule(w, put);
    let swatches = swatch_row(&rule_colors(), &RULE_COLOR_NAMES, SWATCH, move || Some(fh.new_color.get()), "hl-color", move |c| fh.new_color.set(c));
    view()
        .mx_2p5()
        .my_2()
        .p_2()
        .gap_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .child(
            input()
                .h(px(size::BTN))
                .px_1p5()
                .rounded_md()
                .border_1()
                .border_color(move || if fh.new_err.get().is_empty() { theme().border } else { theme().destructive })
                .font_family(crate::kit::mono_family())
                .text_xs()
                .placeholder("LEVEL = ERROR, or timeout && payment")
                .label("A column value (LEVEL = ERROR) or words to find in the line")
                .value(fh.new_text)
                .on_change(move |s: &str| {
                    fh.new_text.set(s.to_string());
                    fh.new_err.set(String::new());
                })
                .on_submit(move |_: &str| add())
                .test_id("hl-new-input"),
        )
        .child(swatches.child(spacer()).child(accent_link("Add", "hl-add".to_string(), add)))
        .child(why_line(fh.new_err, "hl-error"))
}

/// How tall a rule's row is, and the max width of its drag preview.
const RULE_ROW: f32 = size::ROW_H;
const RULE_PREVIEW_MAX_W: f32 = 220.0;

fn rule_preview(color: u32, condition: String) -> View {
    view()
        .h(px(RULE_ROW))
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().primary)
        .bg(theme().background)
        .test_id("hl-drag-preview")
        .child(view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).rounded_sm().flex_none().bg(rgb(color)))
        .child(mono(condition).max_w(px(RULE_PREVIEW_MAX_W)).truncate().text_color(theme().foreground))
}

/// A Highlight Rule in the list: its grip (while the pointer is on the row),
/// its color (pressed: the swatches to pick another), its condition (a
/// double click edits it in place), its switch and its ×. No count of the
/// rows it paints. One on a column the Log Space shown has not is dimmed.
fn rule_row(w: Ws, r: Rule, editing: bool, up: Up, rf: &crate::kit::row_focus::RowFocus<u64>) -> View {
    let fh = w.hl;
    let id = r.id;
    // Read in the row's own bindings (opacity, tooltip), not here: `column_gone`
    // reads `w.file`, which every Live batch sets, and the list is built tracked.
    // (column, its name as typed) of a rule on a column.
    let on_column = match &r.kind {
        RuleKind::Column(h) => Some((h.condition.column.clone(), r.text.split(" = ").next().unwrap_or(&h.condition.column).to_string())),
        _ => None,
    };
    let gone_name = {
        let on_column = on_column.clone();
        move || on_column.as_ref().filter(|(c, _)| (up.column_gone)(w, c)).map(|(_, name)| name.clone())
    };
    let is_gone = move || on_column.as_ref().is_some_and(|(c, _)| (up.column_gone)(w, c));
    let on = r.on;
    let pinned = r.pinned;
    let grip = view()
        .w(px(size::ICON_XS))
        .h(px(size::BTN_XS))
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        // Keyboard: Alt+↑ / Alt+↓ (Option on macOS) moves the rule (highlight/reorder.rs).
        .focusable(true)
        .on_focus(move || fh.hover.set(Some(id)))
        .on_blur(move || {
            if fh.hover.get_untracked() == Some(id) {
                fh.hover.set(None);
            }
        })
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if let Some(step) = crate::highlight::reorder::step_of(&e.key, m.alt, m.ctrl, m.shift, m.cmd) {
                fh.move_rule_by(w, up.put, id, step);
            }
        })
        .label("Drag to reorder: the rule on top wins")
        .test_id(&format!("hl-grip-{id}"))
        .drag_value(DragValue::new(RuleDrag(id)))
        .drag_preview(rule_preview(r.color, r.text.clone()))
        .child(icon(Lucide::GripVertical, size::ICON_XS).text_color(move || if fh.hover.get() == Some(id) { theme().faint() } else { theme().faint().opacity(0.0) }));
    let grip = if fh.moved.get_untracked() == Some(id) { grip.element_ref(&fh.moved_ref) } else { grip };
    let swatch = view()
        .w(px(size::ICON_SM))
        .h(px(size::ICON_SM))
        .rounded_sm()
        .flex_none()
        .cursor_pointer()
        .bg(rgb(r.color))
        .label("Change the color")
        .test_id(&format!("hl-swatch-{id}"))
        .on_press(move || {
            fh.cancel_edit();
            fh.recolor.set(if fh.recolor.get_untracked() == Some(id) { None } else { Some(id) });
        });
    let condition = if editing {
        view()
            .flex_1()
            .min_w(px(0.0))
            .child(
                input()
                    .h(px(size::BTN_SM))
                    .px_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(move || if fh.edit_err.get().is_empty() { theme().ring } else { theme().destructive })
                    .bg(theme().background)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label("The rule's condition: Enter keeps it, Esc leaves it as it was")
                    .value(fh.edit_text)
                    .auto_focus(true)
                    .select_text_on_focus(true)
                    .on_change(move |s: &str| {
                        fh.edit_text.set(s.to_string());
                        fh.edit_err.set(String::new());
                    })
                    // Enter keeps the focus: a condition it cannot take leaves the field open.
                    .submit_behavior(nsh_core::SubmitBehavior::Submit)
                    .on_submit(move |_: &str| fh.commit_edit(w, up.put))
                    .on_key_press(move |k: &str| {
                        if k == "Escape" {
                            fh.cancel_edit();
                        }
                    })
                    // A press elsewhere: as Esc.
                    .on_blur(move || {
                        if fh.editing.get_untracked() == Some(id) {
                            fh.cancel_edit();
                        }
                    })
                    .test_id("hl-edit-input"),
            )
    } else {
        view()
            .flex_1()
            .min_w(px(0.0))
            .h(px(size::BTN_XS))
            .justify_center()
            .label("Double-click to edit")
            .test_id(&format!("hl-text-{id}"))
            .drag_value(DragValue::new(RuleDrag(id)))
            .drag_preview(rule_preview(r.color, r.text.clone()))
            .on_press(move |e: &PressEvent| {
                if e.clicks >= 2 {
                    fh.start_edit(id);
                }
            })
            .child(mono(r.text.clone()).truncate().text_color(theme().foreground))
    };
    let row = view()
        .relative()
        .h(px(RULE_ROW))
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_1()
        .pr_1p5()
        .mx_1p5()
        .rounded_md()
        .hover_bg()
        // Off, or on a column the Log Space shown has not (it paints nothing there): dimmed.
        .opacity(move || if is_gone() { alpha::DIM } else if !on { alpha::INACTIVE } else { 1.0_f32 })
        .label(move || match gone_name() {
            Some(c) => SharedString::from(format!("This Log Space has no column {c}")),
            None => SharedString::from("Highlight Rule — tints the rows"),
        })
        .test_id(&format!("hl-row-{id}"))
        .can_drop(move |val: &DragValue| val.downcast_ref::<RuleDrag>().is_some_and(|d| d.0 != id))
        .on_drag_over(move |ev: &DragEvent| {
            let Some(&RuleDrag(from_id)) = ev.value.downcast_ref::<RuleDrag>() else { return };
            let below = fh.rules.with_untracked(|v| {
                let from = v.iter().position(|x| x.id == from_id)?;
                let to = v.iter().position(|x| x.id == id)?;
                (from != to).then_some(from < to)
            });
            if let Some(below) = below
                && fh.drop_over.get_untracked() != Some((id, below))
            {
                fh.drop_over.set(Some((id, below)));
            }
        })
        .on_drag_leave(move |_: &DragEvent| {
            if fh.drop_over.get_untracked().is_some_and(|(t, _)| t == id) {
                fh.drop_over.set(None);
            }
        })
        .on_drop(move |ev: &DragEvent| {
            fh.drop_over.set(None);
            let Some(&RuleDrag(from_id)) = ev.value.downcast_ref::<RuleDrag>() else { return };
            if let Some(to) = fh.rules.with_untracked(|v| v.iter().position(|x| x.id == id)) {
                fh.move_rule(w, up.put, from_id, to);
            }
        })
        .on_context_menu(move |_: &ContextMenuEvent| rule_menu(w, up.put, id, (up.share_items)(w)))
        .on_mouse_enter(move |_: &MouseEvent| fh.hover.set(Some(id)))
        .on_mouse_leave(move |_: &MouseEvent| {
            if fh.hover.get_untracked() == Some(id) {
                fh.hover.set(None);
            }
        })
        .child(grip)
        .child(swatch)
        .child(condition)
        .child(switch_btn(r.on, "Highlight rule", &format!("hl-rule-{id}"), move || fh.flip_rule(w, up.put, id)))
        .child(
            inner_box_btn(size::BTN_XS, size::BTN_XS).rounded_md()
                .label(if pinned { "Unpin from the ruler" } else { "Pin to the ruler: its rows show on the overview ruler" })
                .test_id(&format!("hl-pin-{id}"))
                .on_press(move || fh.pin_rule(w, up.put, id))
                .child(icon(Lucide::Pin, size::ICON_XS).text_color(if pinned { theme().primary } else { theme().faint() })),
        )
        .child(
            inner_box_btn(size::BTN_XS, size::BTN_XS).rounded_md()
                .label("Remove the rule")
                .test_id(&format!("hl-remove-{id}"))
                .element_ref(&rf.item(&id))
                .on_focus(rf.on_focus(&id))
                .on_blur(rf.on_blur(&id))
                .on_press(move || fh.remove_rule(w, up.put, id))
                .child(icon(Lucide::X, size::ICON_XS).text_color(theme().muted_foreground)),
        )
        .child(when(
            move || fh.drop_over.get().is_some_and(|(t, _)| t == id),
            move || {
                let below = fh.drop_over.get().is_some_and(|(_, b)| b);
                let line = view()
                    .absolute()
                    .left_1()
                    .right_1()
                    .h_0p5()
                    .bg(theme().primary)
                    .test_id(&format!("hl-drop-{id}"));
                if below { line.bottom(px(0.0)) } else { line.top(px(0.0)) }
            },
        ));
    if !editing {
        return row;
    }
    // Why Enter could not take what is typed, under the field.
    view().child(row).child(why_line(fh.edit_err, "hl-edit-error").pl(px(EDIT_ERR_X)).pr_3().pb_1())
}

/// Why a Highlight Rule could not be taken, under its field. Its line is kept
/// while the field is open (a no-break space while there is nothing to say), so the
/// rules below do not move as the message comes and goes (ticket 18).
fn why_line(err: Signal<String>, id: &'static str) -> View {
    view().child(dynamic(move || {
        let e = err.get();
        if e.is_empty() {
            // A no-break space: a line of text, but not a blank "text" to tests.
            return ui("\u{a0}").text_xs();
        }
        ui(e).text_xs().text_color(theme().destructive).test_id(id)
    }))
}

/// The swatches under a rule whose color was pressed: its color outlined;
/// one pressed paints the rule with it.
fn recolor_row(w: Ws, put: crate::highlight::of_view::Put, id: u64) -> View {
    let fh = w.hl;
    let now = fh.rules.with_untracked(|v| v.iter().find(|r| r.id == id).map(|r| r.color));
    swatch_row(&rule_colors(), &RULE_COLOR_NAMES, SWATCH, move || now, &format!("hl-recolor-{id}"), move |c| fh.set_rule_color(w, put, id, c))
        .pl(px(RECOLOR_X))
        .pt_0p5()
        .pb_1p5()
        .test_id(&format!("hl-recolor-{id}"))
}
