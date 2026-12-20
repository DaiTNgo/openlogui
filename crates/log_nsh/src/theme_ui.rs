//! The Theme in use, and how the user picks one: Settings › Appearance and
//! "Theme: Select" in the Command Palette, which opens a list of its own (a
//! field, the theme families, each with where it comes from). Moving through that list shows each theme on the whole window;
//! Esc puts the one before back, Enter keeps the one picked.
//!
//! The themes are `themes::Catalog`'s: the built-in nsh theme files (log_nsh, One, Ayu,
//! Gruvbox: `assets/themes/*.json`) and the `.json` files of `themes/` in the config folder, in
//! nsh's format or Zed's (read again each time the list opens). A Theme is a **family** (One, Ayu,
//! Gruvbox...) with a light and a dark variant; the choice is the `theme`
//! setting (a family's name; an old variant's name still works and is
//! rewritten to its family at start). Both variants go into the same nsh
//! Tokens (`tokens::apply`: `set_tokens` of the family's file) and the `appearance` setting (System, Light,
//! Dark) is `nsh_core::element::set_color_scheme`: with System the family
//! switches variant when the OS flips, with no restart.
//!
//! nsh reads a color when it builds an element, so a new Theme builds the
//! window's content again (`tokens::apply` sets the nsh Tokens, the window root reads them); this list and the
//! Command Palette stay out of that, so the field keeps the keys.

use crate::cmd_args::{Arg, ArgKind};
use crate::cmd_ctx::Ctx;
use crate::kit::*;
use nsh_base::theme;
use crate::tokens;
use crate::state::*;
use serde_json::{Value, json};
use crate::themes::{Appearances, Catalog, DEFAULT_THEME, Family, ThemeSource, Variant};
use nsh_core::platform::Appearance;
use nsh_core::element::ElementRef;
use nsh_core::element::input;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;

use crate::palette_ui::{DIALOG_MAX_H, FIELD_BAR_H, LIST_H, OVERLAY_TOP};

/// The theme list's width.
const THEME_W: f32 = 480.0; // token-ok: the theme list's own width
/// Settings › Appearance: the Theme control's least width, and the notes' room above.
const CONTROL_MIN_W: f32 = 180.0; // token-ok: the Theme control's least width
/// A variant row's left padding.
const INDENT: f32 = 28.0; // token-ok: a variant row sits under its family
const NOTES_TOP: f32 = 18.0; // token-ok: room between the rows and the notes

/// The Theme state: one field of `Ws`.
#[derive(Clone, Copy)]
pub struct ThemeState {
    /// Counts Data Font changes (family or size): the window root reads it and builds again.
    /// A font is not a color, so it is not a token (ticket 17).
    pub font_generation: Signal<u64>,
    /// Every theme on offer, as last read.
    pub catalog: Signal<Arc<Catalog>>,
    /// The name of the theme shown now (a preview, or the chosen one).
    pub shown: Signal<String>,
    pub open: Signal<bool>,
    pub q: Signal<String>,
    pub sel: Signal<usize>,
    /// What shows when the list opened: Esc goes back to it.
    pub before: Signal<String>,
    pub field: ElementRef,
}

impl ThemeState {
    pub fn new() -> Self {
        ThemeState {
            font_generation: signal(0),
            catalog: signal(Arc::new(Catalog::default())),
            // Empty until the first `show`, so the theme at start is always applied (the old guard needed `generation > 0` for this).
            shown: signal(String::new()),
            open: signal(false),
            q: signal(String::new()),
            sel: signal(0),
            before: signal(String::new()),
            field: element_ref(),
        }
    }
}

/// The user's themes: `.json` files in nsh's theme format or Zed's.
pub fn user_dir() -> PathBuf {
    crate::picker::config_dir().join("themes")
}

fn reload(w: Ws) -> Arc<Catalog> {
    let c = Arc::new(Catalog::load(Some(&user_dir())));
    w.theme.catalog.set(c.clone());
    c
}

/// The theme the `theme` setting names.
pub fn chosen(w: Ws) -> String {
    w.set.prefs.with_untracked(|p| p.choice("theme"))
}

/// What a theme name shows: the family and the light and the dark variant.
struct Shown<'a> {
    family: &'a Family,
    light: &'a Variant,
    dark: &'a Variant,
}

/// The family `value` names, else the variant it names (then that variant fills its side, the
/// family's default the other). "log_nsh Light" (the setting's default) is the log_nsh family.
fn resolve<'a>(c: &'a Catalog, value: &str) -> Option<Shown<'a>> {
    let family = c.family(value).or_else(|| if value == DEFAULT_THEME { c.family("log_nsh") } else { None });
    if let Some(f) = family {
        return Some(Shown { family: f, light: f.pick(false), dark: f.pick(true) });
    }
    for f in c.families() {
        if let Some(v) = f.light.iter().find(|v| v.name == value) {
            return Some(Shown { family: f, light: v, dark: f.pick(true) });
        }
        if let Some(v) = f.dark.iter().find(|v| v.name == value) {
            return Some(Shown { family: f, light: f.pick(false), dark: v });
        }
    }
    None
}

/// `name` (any case) as the setting keeps it: a family's name, or a variant's when it is not the
/// default of its side ("Gruvbox Dark Hard"); an old single theme name ("One Dark") becomes its
/// family ("One"). `None`: there is no such theme.
fn canonical(c: &Catalog, name: &str) -> Option<String> {
    let exact = |n: &str| -> Option<String> {
        if let Some(f) = c.family(n) {
            return Some(value_of(f));
        }
        if n == DEFAULT_THEME {
            return Some(n.to_string());
        }
        c.families().iter().find_map(|f| {
            let side = if f.light.iter().any(|v| v.name == n) { &f.light } else { &f.dark };
            let v = side.iter().position(|v| v.name == n)?;
            Some(if v == 0 { value_of(f) } else { n.to_string() })
        })
    };
    exact(name).or_else(|| {
        let lower = name.to_lowercase();
        let hit = c.families().iter().map(|f| f.name.clone()).chain(c.families().iter().flat_map(|f| f.light.iter().chain(&f.dark).map(|v| v.name.clone()))).find(|n| n.to_lowercase() == lower)?;
        exact(&hit)
    })
}

/// What the `theme` setting holds for family `f`: its name ("log_nsh Light" for log_nsh, the
/// setting's default).
fn value_of(f: &Family) -> String {
    if f.name == "log_nsh" { DEFAULT_THEME.to_string() } else { f.name.clone() }
}

/// Shows theme `name` on every window; false (nothing changes) when there is none by that name.
fn show(w: Ws, name: &str) -> bool {
    let c = w.theme.catalog.get_untracked();
    let Some(t) = resolve(&c, name) else { return false };
    if w.theme.shown.with_untracked(|s| s == name) {
        return true;
    }
    // Both variants go into the Tokens (a family with one appearance only: the same one twice); the rebuild is
    // driven by `tokens::apply` (`set_tokens`), which the window root reads, and an OS flip by `dark()`.
    crate::tokens::apply(t.family.tokens(t.light, t.dark));
    w.theme.shown.set(name.to_string());
    true
}

/// The `appearance` setting's id as nsh's `Appearance`.
fn scheme(id: &str) -> Appearance {
    match id {
        "light" => Appearance::Light,
        "dark" => Appearance::Dark,
        _ => Appearance::System,
    }
}

/// Tells nsh the Appearance (`system`, `light`, `dark`): with System the surface follows the OS and
/// `dark()` flips with it; Light and Dark ignore the OS. Called once at start (before the first build)
/// and at each change of the setting.
pub fn set_appearance(id: &str) {
    nsh_core::element::set_color_scheme(scheme(id));
}

/// Keeps Appearance `id` (the setting) and applies it.
pub fn choose_appearance(w: Ws, id: &str) {
    crate::settings::set_value(w, crate::prefs::APPEARANCE, id.to_string());
}

/// At start: the chosen theme, or "log_nsh Light" and a word when it is gone
/// (the setting keeps its name, so it comes back with its file).
pub fn apply_at_start(w: Ws) {
    let c = reload(w);
    let mut name = chosen(w);
    // An old single theme name ("One Dark") becomes its family ("One"): kept, Appearance stays System.
    if let Some(family) = canonical(&c, &name).filter(|n| *n != name && c.family(&name).is_none()) {
        let mut p = w.set.prefs.get_untracked();
        p.set("theme", family.clone());
        p.save();
        w.set.prefs.set(p);
        name = family;
    }
    if !show(w, &name) {
        show(w, DEFAULT_THEME);
        // After the toasts of the start (the Log Spaces opening), so it is seen.
        set_timeout(std::time::Duration::from_millis(1200), move || w.say(gone_note(&name)));
    }
}

fn gone_note(name: &str) -> String {
    format!("Theme “{name}” not found — using {DEFAULT_THEME}.")
}

/// The `theme` setting changed (Settings, the list, ↺): show it.
pub fn chosen_changed(w: Ws, name: &str) {
    if w.theme.catalog.with_untracked(|c| resolve(c, name).is_none()) {
        reload(w);
    }
    if !show(w, name) {
        show(w, DEFAULT_THEME);
    }
}

/// Keeps `name` as the theme.
pub fn choose(w: Ws, name: &str) {
    crate::settings::set_value(w, "theme", name.to_string());
}

/// What "Theme: Select…" takes instead of its list.
pub const SELECT_ARGS: &[Arg] = &[Arg::required("name", ArgKind::Text, "The theme family's name, as Settings > Appearance lists it (\"One\", \"Gruvbox\", a family of the themes folder); a variant's name (\"Gruvbox Dark Hard\") works too.")];

/// Theme: Select…: keeps theme `name` (the `theme` setting) on every
/// window. Without it (a Shortcut, the Command Palette) the list opens on
/// the window; its Enter calls this again with the theme picked. A setting:
/// whatever the View.
pub fn select(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some(name) = cx.text("name").map(str::trim) else {
        open(cx.window()?);
        return Ok(Value::Null);
    };
    // The themes folder may have a new file since the list was read.
    let c = if w.theme.catalog.with_untracked(|c| canonical(c, name).is_none()) { reload(w) } else { w.theme.catalog.get_untracked() };
    // Its name as the setting keeps it (any case typed; an old variant name gives its family).
    let Some(found) = canonical(&c, name) else {
        return Err(format!("there is no theme \"{name}\" (Settings > Appearance lists them)"));
    };
    choose(w, &found);
    Ok(json!({ "theme": found }))
}

// ----- the list ---------------------------------------------------------------

/// A row of the list: a family (or one extra variant of it), where it comes from.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// What the `theme` setting keeps for it.
    pub value: String,
    /// What the row says: the family's name, or the variant's.
    pub name: String,
    /// "Light only" / "Dark only" for a family with one appearance only.
    pub note: &'static str,
    /// An extra variant under its family (Gruvbox Dark Hard).
    pub variant: bool,
    pub from: String,
}

/// The families whose name (or a variant's) has every word of `q` (any case), as the catalog lists them,
/// each followed by its extra variants (not the default of a side) that match.
pub fn items(c: &Catalog, q: &str) -> Vec<Item> {
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    let has = |text: &str| {
        let n = text.to_lowercase();
        words.iter().all(|wd| n.contains(wd))
    };
    let from = |variant: &str| match c.find(variant).map(|t| &t.source) {
        Some(ThemeSource::File(p)) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        _ => "Built in".to_string(),
    };
    let mut out = Vec::new();
    for f in c.families() {
        let all = f.light.iter().chain(&f.dark).map(|v| v.name.as_str()).collect::<Vec<_>>().join(" ");
        if has(&format!("{} {all}", f.name)) {
            out.push(Item {
                value: value_of(f),
                name: f.name.clone(),
                note: match f.appearances() {
                    Appearances::Both => "",
                    Appearances::LightOnly => "Light only",
                    Appearances::DarkOnly => "Dark only",
                },
                variant: false,
                from: from(&f.pick(false).name),
            });
        }
        for side in [&f.light, &f.dark] {
            for v in side.iter().skip(1).filter(|v| has(&v.name)) {
                out.push(Item { value: v.name.clone(), name: v.name.clone(), note: "", variant: true, from: from(&v.name) });
            }
        }
    }
    out
}

/// Opens the list on the theme in use.
pub fn open(w: Ws) {
    let t = w.theme;
    crate::palette_ui::close(w);
    let c = reload(w);
    let now = t.shown.get_untracked();
    t.before.set(now.clone());
    t.q.set(String::new());
    t.sel.set(items(&c, "").iter().position(|i| i.value == now).unwrap_or(0));
    t.open.set(true);
    set_timeout(std::time::Duration::from_millis(30), move || t.field.focus());
}

/// Closes the list: `keep` keeps the theme picked, else the one before shows again.
fn close(w: Ws, keep: bool) {
    let t = w.theme;
    if !t.open.get_untracked() {
        return;
    }
    t.open.set(false);
    if keep {
        let pick = t.catalog.with_untracked(|c| items(c, &t.q.get_untracked()).get(t.sel.get_untracked()).map(|i| i.value.clone()));
        if let Some(name) = pick {
            // The same run as "Theme: Select…" with the theme picked.
            if select(&Ctx::shown(w).with_args(json!({ "name": name }))).is_ok() {
                return;
            }
        }
    }
    show(w, &t.before.get_untracked());
}

/// Picks row `i` and shows its theme.
fn pick(w: Ws, i: usize) {
    let t = w.theme;
    t.sel.set(i);
    if let Some(name) = t.catalog.with_untracked(|c| items(c, &t.q.get_untracked()).get(i).map(|i| i.value.clone())) {
        show(w, &name);
    }
}

pub fn theme_overlay(w: Ws) -> impl IntoElement {
    let t = w.theme;
    when(move || t.open.get(), move || {
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("escape", always, move |_| close(w, false));
        on_key_with("down", always, move |_| {
            let n = t.catalog.with(|c| items(c, &t.q.get_untracked()).len());
            if n > 0 {
                pick(w, (t.sel.get_untracked() + 1).min(n - 1));
            }
        });
        on_key_with("up", always, move |_| pick(w, t.sel.get_untracked().saturating_sub(1)));

        let list = dynamic(move || {
            let rows = t.catalog.with(|c| items(c, &t.q.get()));
            // The picked row is read by each row's own bindings, so an arrow key
            // does not make the whole list again.
            // Colors of the theme shown, as it changes under the list.
            crate::tokens::track();
            let mut v = view().p_1().test_id("theme-list");
            if rows.is_empty() {
                return v.child(ui(format!("No theme matches “{}”.", t.q.get().trim())).p_3().text_color(theme().color("fg-2").unwrap()).test_id("theme-none"));
            }
            for (k, it) in rows.into_iter().enumerate() {
                let on_row = move || t.sel.get() == k;
                let name = it.value.clone();
                let id = it.name.to_lowercase().replace(' ', "-");
                v = v.child(
                    view()
                        .h(px(size::FIELD_H))
                        .flex_none()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2p5()
                        .pl(px(if it.variant { INDENT } else { 10.0 })) // token-ok: a variant row sits under its family
                        .rounded_md()
                        .cursor_pointer()
                        .bg(move || if on_row() { theme().color("primary-row").unwrap() } else { theme().background })
                        .hover(move |s| s.bg(move || if on_row() { theme().color("primary-row").unwrap() } else { theme().accent }))
                        .label(it.name.clone())
                        .test_id(&format!("theme-{id}"))
                        .on_press(move || {
                            choose(w, &name);
                            t.open.set(false);
                        })
                        .child(ui(it.name).flex_1().min_w(px(0.0)).truncate().text_sm())
                        .child(ui(it.note).text_xs().text_color(theme().color("faint").unwrap()))
                        .child(ui(it.from).text_xs().text_color(theme().color("faint").unwrap())),
                );
            }
            v
        });
        let hint = |k: &'static str, s: &'static str| view().flex_row().gap_1().child(mono(k).text_xs().text_color(move || theme().color("faint").unwrap())).child(ui(s).text_xs().text_color(move || theme().color("faint").unwrap()));
        let dialog = view()
            .w(px(THEME_W))
            .max_h(px(DIALOG_MAX_H))
            .rounded_lg()
            .border_1()
            .border_color(move || theme().color("sep").unwrap())
            .bg(move || theme().background)
            .overflow_hidden()
            .label("Select a theme")
            .test_id("theme-picker")
            .on_press(|| {})
            .child(
                view().h(px(FIELD_BAR_H)).flex_none().flex_row().items_center().px_3p5().border_b(px(1.0)).border_color(move || theme().color("line-soft").unwrap()).child(
                    input()
                        .flex_1()
                        .font_family(sans())
                        .text_sm()
                        .placeholder("Select a theme…")
                        .label("Select a theme")
                        .value(t.q)
                        .on_change(move |s: &str| {
                            t.q.set(s.to_string());
                            pick(w, 0);
                        })
                        .on_submit(move |_: &str| close(w, true))
                        .element_ref(&t.field)
                        .test_id("theme-input"),
                ),
            )
            // One height whatever is typed: the foot and the bottom edge stay put (ticket 21).
            .child(scroll().flex_none().h(px(LIST_H)).test_id("theme-scroll").child(list))
            .child(
                view()
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .gap_3p5()
                    .px_3()
                    .py_1p5()
                    .border_t(px(1.0))
                    .border_color(move || theme().color("line-soft").unwrap())
                    .child(hint("↑↓", "preview"))
                    .child(hint("↵", "use"))
                    .child(hint("Esc", "back")),
            );
        view()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .items_center()
            .pt(px(OVERLAY_TOP))
            .test_id("theme-overlay")
            .child(view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).bg(move || theme().color("backdrop").unwrap()).on_press(move || close(w, false)))
            .child(dialog)
    })
}

// ----- Settings › Appearance ----------------------------------------------------

/// The Theme row's control: the theme's name; a press opens the list.
pub fn control(w: Ws) -> View {
    let s = w.set;
    row_btn()
        .h(px(size::ROW_H))
        .min_w(px(CONTROL_MIN_W))
        .gap_2()
        .px_2p5()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .label("Theme")
        .test_id("set-theme")
        .on_press(move || open(w))
        .child(ui(move || SharedString::from(s.prefs.with(|p| p.choice("theme")))).flex_1().text_xs().test_id("set-theme-name"))
        // A family with one appearance only shows it in both.
        .child(
            ui(move || {
                let name = s.prefs.with(|p| p.choice("theme"));
                SharedString::from(w.theme.catalog.with(|c| resolve(c, &name).map(|t| match t.family.appearances() {
                    Appearances::Both => "",
                    Appearances::LightOnly => "Light only",
                    Appearances::DarkOnly => "Dark only",
                })).unwrap_or(""))
            })
            .text_xs()
            .text_color(theme().color("faint").unwrap())
            .test_id("set-theme-only"),
        )
        .child(ui("▾").text_xs().text_color(theme().color("hint").unwrap()))
}

/// Under the rows of Appearance: where to put themes, and the files that could not be read.
pub fn notes(w: Ws) -> View {
    let c = w.theme.catalog.get();
    let mut v = view().pt(px(NOTES_TOP)).gap_1p5().test_id("theme-notes");
    v = v.child(
        ui(format!("Add a theme: put a theme file (.json, nsh's theme format or a Zed theme) in {}. It shows the next time the list opens.", user_dir().display()))
            .whitespace_normal()
            .text_xs()
            .text_color(theme().color("hint").unwrap()),
    );
    let name = chosen(w);
    if resolve(&c, &name).is_none() {
        v = v.child(ui(gone_note(&name)).whitespace_normal().text_xs().text_color(theme().color("warn-text").unwrap()).test_id("theme-gone"));
    }
    for (file, why) in &c.errors {
        v = v.child(ui(format!("{file} could not be read: {why}")).whitespace_normal().text_xs().text_color(theme().destructive).test_id("theme-file-error"));
    }
    for (name, file) in &c.shadowed {
        v = v.child(ui(format!("“{name}” in {file} is hidden by the built-in theme of the same name.")).whitespace_normal().text_xs().text_color(theme().color("warn-text").unwrap()).test_id("theme-shadowed"));
    }
    v.child(ui("Bundled themes from Zed (One, Ayu, Gruvbox) are under the MIT license of their authors.").text_xs().text_color(theme().color("faint").unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_families_and_filters_by_words() {
        let c = Catalog::load(None);
        let all = items(&c, "");
        assert_eq!(all[0].name, "log_nsh");
        assert_eq!(all[0].value, DEFAULT_THEME);
        assert_eq!(all[0].note, "Light only");
        assert_eq!(all[0].from, "Built in");
        let one = all.iter().find(|i| i.name == "One").unwrap();
        assert_eq!(one.note, "");
        assert!(!all.iter().any(|i| i.name == "One Dark"), "the variants of a side are not rows of their own");
        let hits: Vec<String> = items(&c, "GRUV dark").into_iter().map(|i| i.value).collect();
        assert_eq!(hits, ["Gruvbox", "Gruvbox Dark Hard", "Gruvbox Dark Soft"]);
        assert!(items(&c, "nothing like this").is_empty());
    }

    #[test]
    fn an_old_theme_name_becomes_its_family() {
        let c = Catalog::load(None);
        assert_eq!(canonical(&c, "One Dark").as_deref(), Some("One"));
        assert_eq!(canonical(&c, "one light").as_deref(), Some("One"));
        assert_eq!(canonical(&c, "Gruvbox Dark Hard").as_deref(), Some("Gruvbox Dark Hard"));
        assert_eq!(canonical(&c, DEFAULT_THEME).as_deref(), Some(DEFAULT_THEME));
        assert_eq!(canonical(&c, "Nope"), None);
        let t = resolve(&c, "One").unwrap();
        assert!(!t.light.dark && t.dark.dark);
        // A variant name keeps its variant on its side.
        let h = resolve(&c, "Gruvbox Dark Hard").unwrap();
        assert!(h.dark.dark && h.dark.name == "Gruvbox Dark Hard" && h.dark.name != c.family("Gruvbox").unwrap().pick(true).name);
    }
}
