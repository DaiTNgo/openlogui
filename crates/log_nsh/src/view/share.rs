//! Copy and Paste View Settings (openspec change `share-view-settings`, ADR-0043):
//! the Log Space's looks — Filter and Time Range, Search, Highlight Rules and
//! hidden columns and the Scope — as a short TOML
//! text for a chat, and a text pasted back through a sheet that says what it
//! would change.
//!
//! The text, its limits and the plan of a paste are `log_core::view_settings`
//! (pure, unit-tested). This module reads the shown View into that model
//! ([`snapshot`]), applies a plan as one Undo step ([`apply`], the same
//! `crate::view::Undo::Applied` as "Apply to my view"), and has the menus, the Commands and
//! the two sheets. MCP's `get_view_settings` / `apply_view_settings` go
//! through [`snapshot`], [`plan_for`] and [`apply`] too (`mcp::view_settings`).
//!
//! The app never reads the clipboard by itself: only a paste (⌘V on the Main
//! View, "Paste View Settings…") does, and what it reads is data: the sheet
//! always comes first.

use log_core::view_cols::{Cols, ViewCol};
use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use nsh_base::theme;
use crate::view::agent_groups::{ViewLooks, put_user_looks, user_looks};
use crate::filter::compute::{ColInfo, parse_rule, time_check};
use log_core::hl_template::{FormatKey, SpaceHighlights, Source, from_clipboard_text, parse_color, to_clipboard_text};
use log_core::hl_template_store as templates;
use crate::kit::*;
use crate::command::Command;
use crate::ws::*;
use log_core::filter::{ColumnFilter, FilterState, TimeRange};
use log_core::view_settings::{self as vs, Choice, ColumnInfo, Current, Env, FilterPart, HighlightsPart, Mode, Part, PartResult, Plan, SearchPart, TemplateInfo, TemplateLink, ViewSettings};
use nsh_core::element::desktop::{MenuItem, popup_menu};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// Width of the sheets.
const SHEET_W: f32 = 560.0; // token-ok: one-of-a-kind sheet width
/// Gap between the window top and the sheet.
const SHEET_TOP: f32 = 80.0; // token-ok: sheet sits in the upper part
/// The sheet's padding.
const SHEET_PAD: f32 = 18.0; // token-ok: the sheet's own padding
/// Tallest the list of a sheet grows before it scrolls.
const LIST_MAX_H: f32 = 360.0; // token-ok: the sheet's own height

/// The Copy sheet: the parts ticked and the text each would write.
#[derive(Clone, PartialEq, Debug)]
pub struct CopySheet {
    pub settings: ViewSettings,
    pub ticked: Vec<Part>,
}

/// One row of the Paste sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tick {
    pub part: Part,
    pub on: bool,
    pub mode: Mode,
}

/// The Paste sheet: the text read and what is ticked.
#[derive(Clone, PartialEq, Debug)]
pub struct PasteSheet {
    pub pasted: ViewSettings,
    pub ticks: Vec<Tick>,
}

/// Every signal of the two sheets; one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct Share {
    pub(in crate::view) copy: Signal<Option<CopySheet>>,
    pub(in crate::view) paste: Signal<Option<PasteSheet>>,
    /// The Scope panel's name field: `Some(None)` is "Save current Scope…",
    /// `Some(Some(id))` renames Saved Scope `id`. Here so a toast's "Save as
    /// Saved Scope…" can open it.
    pub(in crate::view) scope_naming: Signal<Option<Option<log_core::saved_scope_store::ScopeId>>>,
    /// The parts ticked in the last Copy sheet, kept for the next one (this run).
    remembered: Signal<Option<Vec<Part>>>,
}

impl Default for Share {
    fn default() -> Self {
        Self::new()
    }
}

impl Share {
    /// The name field of the Scope panel that "Save current Scope…" / "Rename…" open (None: closed).
    pub fn scope_naming(self) -> ReadSignal<Option<Option<log_core::saved_scope_store::ScopeId>>> {
        self.scope_naming.read_only()
    }

    pub fn new() -> Self {
        Share { copy: signal(None), paste: signal(None), scope_naming: signal(None), remembered: signal(None) }
    }
}

/// Opens the Scope panel's name field (`Some(None)`: save the current Scope, `Some(Some(id))`: rename Saved Scope `id`) or closes it (`None`).
pub fn name_scope(w: Ws, naming: Option<Option<log_core::saved_scope_store::ScopeId>>) {
    w.share.scope_naming.set(naming);
}

// ----- the View as the plan sees it ---------------------------------------------------

/// What the user's shown View holds, read once: the looks, and everything the
/// plan and the apply need to read them against.
pub(crate) struct Snap {
    pub at: (u64, Option<usize>),
    pub looks: ViewLooks,
    /// The Log Format name of the View.
    pub format: String,
    pub key: FormatKey,
    pub fields: Vec<String>,
    pub merged: bool,
    /// The Scope's conditions, SOURCE left out (a text never carries it).
    pub scope: Vec<ColumnFilter>,
    /// The Scope's SOURCE conditions (the Sources ticks), put back whatever the paste does.
    pub kept_scope_source: Vec<ColumnFilter>,
    /// The columns a Scope can hold: the Filter's and MESSAGE.
    pub scope_columns: Vec<ColumnInfo>,
    /// The Filter columns, SOURCE left out (a text never carries it).
    pub filter_cols: Vec<ColInfo>,
    /// The Filter as the plan sees it: no SOURCE condition, the Time Range in it.
    pub filter: FilterState,
    /// The SOURCE conditions, put back whatever the paste does.
    pub kept_source: Vec<ColumnFilter>,
    pub columns: Vec<ColumnInfo>,
    pub view_columns: Vec<ColumnInfo>,
    /// The Highlight Rules as lines (`off ` before a switched-off one).
    pub rule_lines: Vec<String>,
    pub followed: Option<String>,
    pub templates: Vec<TemplateInfo>,
    /// The Column Header names switched off.
    pub hidden: Vec<String>,
}

/// Why nothing can be copied or pasted now.
fn no_view(w: Ws) -> Option<String> {
    if !w.shown.get_untracked().is_user() {
        return Some("View settings work on your own tab: an Agent Tab shows now".to_string());
    }
    if w.page.get_untracked().is_some() || crate::spaces::show::view_key(w).is_none() {
        return Some(crate::command::ctx::NO_LOG.to_string());
    }
    None
}

/// Reads the user's shown View. Not tracked.
pub(crate) fn snapshot(w: Ws) -> Result<Snap, String> {
    if let Some(why) = no_view(w) {
        return Err(why);
    }
    let at = crate::spaces::show::view_key(w).ok_or_else(|| crate::command::ctx::NO_LOG.to_string())?;
    let looks = user_looks(w, at);
    let key = crate::highlight::panel::key_of_view(w, ViewId::USER);
    let format = crate::highlight::panel::format_name(&key);
    let fields = crate::view::actions::fmt_fields(w);
    let merged = crate::view::actions::merged(w);
    let filter_cols: Vec<ColInfo> = w.hl.columns().get_untracked().into_iter().filter(|c| c.key != "source").collect();
    let mut filter = looks.filter.clone();
    let (source, rest): (Vec<ColumnFilter>, Vec<ColumnFilter>) = filter.columns.drain(..).partition(|c| c.condition.column == "source");
    filter.columns = rest;
    filter.time_range = TimeRange { from: looks.time_from.clone(), to: looks.time_to.clone() };
    let columns: Vec<ColumnInfo> = filter_cols
        .iter()
        .map(|c| ColumnInfo { key: c.key.clone(), header: c.name.clone(), filterable: !c.overflow, known: c.values.iter().map(|v| v.1.clone()).collect(), can_hide: false })
        .collect();
    let mut scope_columns = columns.clone();
    scope_columns.push(ColumnInfo { key: "message".into(), header: "MESSAGE".into(), filterable: false, known: Default::default(), can_hide: false });
    let (kept_scope_source, scope): (Vec<ColumnFilter>, Vec<ColumnFilter>) = crate::live::scope::scope_of(w, at.0).columns.into_iter().partition(|c| c.condition.column == log_core::scope::SOURCE_COLUMN);
    let listed = Cols::listed(&fields, merged);
    let view_columns = listed.iter().map(|c| ColumnInfo { key: c.key().to_string(), header: c.name(), filterable: false, known: Default::default(), can_hide: *c != ViewCol::Time }).collect();
    let hidden = listed
        .iter()
        .filter(|c| match c {
            ViewCol::Time => false,
            ViewCol::Source => !looks.cols.source,
            c => !looks.cols.on(c.key()),
        })
        .map(ViewCol::name)
        .collect();
    let line = |r: &log_core::hl_template::HlRule| to_clipboard_text(std::slice::from_ref(r));
    let (rule_lines, followed, templates_info) = templates::with(|s| {
        let h = &looks.highlights;
        let lines = h.rules(s).iter().map(|r| if h.off.contains(&r.id) { format!("off {}", line(r)) } else { line(r) }).collect();
        let followed = h.linked_template().and_then(|id| s.get(id)).map(|t| t.name.clone());
        let infos = s.templates(&key).iter().map(|t| TemplateInfo { name: t.name.clone(), rules: t.rules.iter().map(line).collect() }).collect();
        (lines, followed, infos)
    });
    Ok(Snap { at, looks, format, key, fields, merged, scope, kept_scope_source, scope_columns, filter_cols, filter, kept_source: source, columns, view_columns, rule_lines, followed, templates: templates_info, hidden })
}

/// The View as a View Settings model: every part that holds something (Copy
/// writes the ticked ones).
pub(crate) fn current_settings(snap: &Snap) -> ViewSettings {
    let header_of = |key: &str| snap.filter_cols.iter().find(|c| c.key == key).map_or_else(|| key.to_uppercase(), |c| c.name.clone());
    let display = |key: &str, folded: &str| snap.filter_cols.iter().find(|c| c.key == key).map_or_else(|| folded.to_string(), |c| c.display(folded));
    let mut s = ViewSettings::new(&snap.format);
    s.scope = Some(FilterPart::from_state(&FilterState { columns: snap.scope.clone(), ..FilterState::default() }, &header_of, &display).columns);
    s.filter = Some(FilterPart::from_state(&snap.filter, &header_of, &display));
    s.search = Some(SearchPart { text: snap.looks.query.trim().to_string(), regex: snap.looks.regex, colors: Vec::new() });
    s.highlights = Some(HighlightsPart { template: snap.followed.clone(), rules: snap.rule_lines.clone() });
    s.columns = Some(snap.hidden.clone());
    s
}

/// Whether the Highlight Rule line `line` (`color condition`) reads against `cols`.
fn check_rule(line: &str, cols: &[ColInfo]) -> Result<(), String> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(a, b)| (a, b.trim()));
    if parse_color(word).is_none() {
        return Err(format!("`{word}` is not a color"));
    }
    parse_rule(1, rest, 0, cols).map(|_| ())
}

/// What pasting `pasted` with `choices` would do to the View `snap` read.
pub(crate) fn plan_for(snap: &Snap, pasted: &ViewSettings, choices: &[Choice]) -> Plan {
    let cur = Current {
        format: &snap.format,
        scope: &snap.scope,
        scope_columns: &snap.scope_columns,
        filter: &snap.filter,
        search_text: &snap.looks.query,
        search_regex: snap.looks.regex,
        highlight_rules: &snap.rule_lines,
        followed_template: snap.followed.as_deref(),
        templates: &snap.templates,
        hidden_columns: &snap.hidden,
        columns: &snap.columns,
        view_columns: &snap.view_columns,
    };
    let display = |key: &str, folded: &str| snap.filter_cols.iter().find(|c| c.key == key).map_or_else(|| folded.to_string(), |c| c.display(folded));
    let rule = |line: &str| check_rule(line, &snap.filter_cols);
    vs::plan(&cur, pasted, choices, &Env { check_time: &time_check, check_rule: &rule, display: &display })
}

// ----- applying a plan -----------------------------------------------------------------

/// What an [`apply`] did.
pub(crate) struct Applied {
    pub changed: bool,
    pub skipped: usize,
}

/// The columns `hidden` (Column Header names) off in `cols`, every other
/// column of the format on.
fn put_hidden(cols: &mut Cols, hidden: &[String], fields: &[String], merged: bool) {
    for c in Cols::listed(fields, merged) {
        let off = c != ViewCol::Time && hidden.iter().any(|h| h.eq_ignore_ascii_case(&c.name()));
        match c {
            ViewCol::Time => {}
            ViewCol::Source => {
                if cols.source == off {
                    cols.source = !off;
                    cols.source_own = true;
                }
            }
            c => {
                if cols.on(c.key()) == off {
                    cols.flip(c.key());
                }
            }
        }
    }
}

/// The Highlight state after the paste of a Highlights part: the pasted rules
/// join or replace the list (`SpaceHighlights::paste`: leaves the Template it
/// followed), on/off as the text says, and the list follows the Template the
/// plan found identical.
fn put_highlights(snap: &Snap, h: &mut SpaceHighlights, replace: bool, pasted: &[String], result: &[String], link: &TemplateLink) {
    let bare: Vec<String> = pasted.iter().map(|l| split_off(l).1.to_string()).collect();
    // Outside the library's lock: its counter is the library's.
    let parsed = from_clipboard_text(&bare.join("\n"), &snap.filter_cols, colors::tone(), &mut || templates::next_rule_id());
    let off: Vec<String> = result.iter().filter_map(|l| split_off(l).0.then(|| condition_of(split_off(l).1).to_ascii_lowercase())).collect();
    templates::with(|s| {
        h.paste(s, parsed.rules, replace);
        h.off = h.rules(s).iter().filter(|r| off.contains(&r.text.to_ascii_lowercase())).map(|r| r.id).collect();
        if let TemplateLink::Follow(name) = link {
            if let Some(t) = s.templates(&snap.key).iter().find(|t| t.name == *name) {
                if h.following_id() != Some(t.id) {
                    let rules = h.rules(s);
                    h.source = Source::Own { rules, from: Some((t.id, t.rev)) };
                }
                h.follow_if_identical(s);
            }
        }
    });
}

/// `(off, rest)` of a rule line.
fn split_off(line: &str) -> (bool, &str) {
    let l = line.trim();
    match l.split_once(char::is_whitespace) {
        Some(("off", rest)) => (true, rest.trim()),
        _ => (false, l),
    }
}

/// The condition of `color condition`.
fn condition_of(bare: &str) -> &str {
    bare.split_once(char::is_whitespace).map_or("", |(_, c)| c.trim())
}

/// Applies every part of `plan` that has something to apply to the View
/// `snap` read, as one Undo step with a toast ("Applied view settings · 2
/// skipped"). `agent`: an agent's `apply_view_settings`, whose toast says so.
pub(crate) fn apply(w: Ws, snap: &Snap, plan: &Plan, agent: bool) -> Applied {
    let skipped = plan.skipped_count();
    let before = snap.looks.clone();
    let mut looks = before.clone();
    let (mut narrowed, mut suggest) = (false, None);
    let mut scope_new: Option<Vec<ColumnFilter>> = None;
    for p in &plan.parts {
        match &p.result {
            PartResult::Filter { filter } => {
                let mut f = filter.clone();
                looks.time_from = f.time_range.from.clone();
                looks.time_to = f.time_range.to.clone();
                f.time_range = TimeRange::default();
                f.columns.extend(snap.kept_source.iter().cloned());
                for c in f.columns.iter().filter(|c| c.is_active()) {
                    if !looks.filter_columns.contains(&c.condition.column) {
                        looks.filter_columns.push(c.condition.column.clone());
                    }
                }
                narrowed |= p.changes_view();
                looks.filter = f;
            }
            PartResult::Search { text, regex, .. } => {
                narrowed |= p.changes_view();
                looks.query = text.clone();
                looks.regex = *regex;
            }
            PartResult::Columns { hidden } => put_hidden(&mut looks.cols, hidden, &snap.fields, snap.merged),
            PartResult::Highlights { pasted, result, link } => {
                put_highlights(snap, &mut looks.highlights, p.mode == Mode::Replace, pasted, result, link);
                if let TemplateLink::Own { suggest: Some(name) } = link {
                    suggest = Some(name.clone());
                }
            }
            PartResult::Scope { columns } => {
                if p.changes_view() {
                    scope_new = Some(columns.clone());
                }
            }
            PartResult::None => {}
        }
    }
    // The Scope first: the lines it drops are read again before the rest is shown.
    let id = snap.at.0;
    let kept = &snap.kept_scope_source;
    let scope_step = scope_new.and_then(|cols| {
        crate::live::scope::change_quiet(w, id, |s| {
            s.columns = cols.into_iter().chain(kept.iter().cloned()).collect();
            s.off = false;
        })
    });
    let looks_changed = looks != before;
    if !looks_changed && scope_step.is_none() {
        return Applied { changed: false, skipped };
    }
    let searched = looks.query != before.query || looks.regex != before.regex;
    if looks_changed {
        batch(|| {
            put_user_looks(w, snap.at, looks);
            // Pre-fills "Save as new template" with the pasted Template's name.
            if let Some(name) = suggest {
                w.hl.set_save_name(name);
            }
            // The Bottom View lists what the Filter and Search found: it opens when they were applied.
            if narrowed && !w.focus_open.get_untracked() {
                crate::bottom::set_open(w, true);
            }
        });
    }
    if searched {
        crate::search::history::note(w, crate::search::history::Which::Search);
    }
    let by = crate::ws::by_agent(String::new());
    let mut text = if agent && by.is_empty() { "An agent applied view settings".to_string() } else if agent { "applied view settings".to_string() } else { "Applied view settings".to_string() };
    if skipped > 0 {
        text.push_str(&format!(" · {skipped} skipped"));
    }
    if let Some((_, outside)) = &scope_step {
        if *outside > 0 {
            text.push_str(&format!(" · {} held stay", crate::kit::plural(*outside as usize, "line")));
        }
    }
    let looks_step = looks_changed.then(|| crate::view::Undo::Applied { at: snap.at, before: Box::new(before) }.into());
    match (scope_step, looks_step) {
        // Paste never saves a Saved Scope itself: the toast offers it.
        (Some((b, _)), None) => w.did_and(text, crate::live::Undo::Scope { id, before: b }, save_scope_action()),
        (Some((b, _)), Some(l)) => w.did_and(text, Undo::Group(vec![crate::live::Undo::Scope { id, before: b }.into(), l]), save_scope_action()),
        (None, Some(l)) => w.did(text, l),
        (None, None) => {}
    }
    Applied { changed: true, skipped }
}

// ----- Copy -------------------------------------------------------------------------------

/// The text of the one part `part`, on the clipboard, with a toast.
pub fn copy_part(w: Ws, part: Part) {
    let snap = match snapshot(w) {
        Ok(s) => s,
        Err(e) => return w.say(e),
    };
    let settings = current_settings(&snap);
    if !settings.has(part) {
        return w.say(format!("Nothing to copy: the {} is empty", part.label()));
    }
    let _ = set_clipboard_text(settings.to_text(&[part]));
    w.say(format!("Copied the {} as View Settings", part.label()));
}

/// "Copy View Settings…": opens the sheet with a tick per part that holds something.
pub fn open_copy(w: Ws) {
    let snap = match snapshot(w) {
        Ok(s) => s,
        Err(e) => return w.say(e),
    };
    let settings = current_settings(&snap);
    let present = settings.present();
    if present.is_empty() {
        return w.say("Nothing to copy: no Scope, Filter, Search, Highlight Rule or hidden column".to_string());
    }
    let ticked = match w.share.remembered.get_untracked() {
        Some(r) => present.iter().copied().filter(|p| r.contains(p)).collect(),
        None => present,
    };
    w.share.copy.set(Some(CopySheet { settings, ticked }));
}

fn copy_text(sheet: &CopySheet) -> String {
    sheet.settings.to_text(&sheet.ticked)
}

fn confirm_copy(w: Ws) {
    let Some(sheet) = w.share.copy.get_untracked() else { return };
    if sheet.ticked.is_empty() {
        return;
    }
    let _ = set_clipboard_text(copy_text(&sheet));
    w.share.remembered.set(Some(sheet.ticked.clone()));
    w.share.copy.set(None);
    w.say("Copied the view settings".to_string());
}

// ----- Paste ------------------------------------------------------------------------------

/// "Paste View Settings…" and ⌘V: reads the clipboard (only now) and opens the
/// Paste sheet when it holds a View Settings Text. `say_no`: say so when it
/// does not (the menu and the Command; ⌘V stays silent and pastes as before).
pub fn paste_clipboard(w: Ws, say_no: bool) {
    let text = clipboard_text();
    spawn(async move {
        let text = text.await;
        match open_paste(w, &text) {
            Ok(()) => {}
            Err(vs::ReadError::NotViewSettings) if !say_no => {}
            Err(e) => w.say(e.message()),
        }
    });
}

/// Reads `text` and opens the Paste sheet on it.
pub(crate) fn open_paste(w: Ws, text: &str) -> Result<(), vs::ReadError> {
    if !vs::looks_like(text) {
        return Err(vs::ReadError::NotViewSettings);
    }
    if let Some(why) = no_view(w) {
        return Err(vs::ReadError::Invalid(why));
    }
    let pasted = vs::from_text(text)?;
    let ticks = vs::default_choices(&pasted).into_iter().map(|c| Tick { part: c.part, on: true, mode: c.mode }).collect::<Vec<_>>();
    if ticks.is_empty() && pasted.unknown.is_empty() {
        return Err(vs::ReadError::Invalid("These view settings hold nothing to apply".to_string()));
    }
    w.share.paste.set(Some(PasteSheet { pasted, ticks }));
    Ok(())
}

/// ⌘V on the Main View or the Bottom View rows (never in a text field, where
/// it pastes text: the default of `on_key`): reads the clipboard and opens
/// the Paste sheet only when it holds View Settings Text; otherwise nothing,
/// as before.
pub fn keys(w: Ws) -> impl IntoElement {
    dynamic(move || {
        on_key("mod+v", move |_| paste_clipboard(w, false));
        view()
    })
}

fn confirm_paste(w: Ws) {
    let Some(sheet) = w.share.paste.get_untracked() else { return };
    w.share.paste.set(None);
    let snap = match snapshot(w) {
        Ok(s) => s,
        Err(e) => return w.say(e),
    };
    let choices: Vec<Choice> = sheet.ticks.iter().filter(|t| t.on).map(|t| Choice { part: t.part, mode: t.mode }).collect();
    if choices.is_empty() {
        return;
    }
    let plan = plan_for(&snap, &sheet.pasted, &choices);
    if !apply(w, &snap, &plan, false).changed {
        w.say("The view settings change nothing here".to_string());
    }
}

// ----- menus and Commands ---------------------------------------------------------------

/// The three items of every Side Panel's empty-place menu: copy this panel's
/// part, copy with the sheet, paste.
pub fn items(w: Ws, part: Part) -> Vec<MenuItem> {
    vec![
        MenuItem::new(format!("Copy {} as View Settings", part.label())).on_select(move || copy_part(w, part)),
        MenuItem::new("Copy View Settings…").on_select(move || open_copy(w)),
        MenuItem::new("Paste View Settings…").on_select(move || paste_clipboard(w, true)),
    ]
}

/// The menu of a Side Panel's empty places (Filter, Columns).
pub fn panel_menu(w: Ws, part: Part) {
    let _ = popup_menu(items(w, part));
}

/// The Commands: the sheets, and one part at a time.
pub fn install(w: Ws) {
    w.palette.add(Command { log_only: true, ..Command::window("view_settings.copy", "View", "Copy View Settings…", open_copy) });
    w.palette.add(Command { log_only: true, ..Command::window("view_settings.paste", "View", "Paste View Settings…", |w| paste_clipboard(w, true)) });
    const ONE: [(&str, &str, Part); 4] = [
        ("view_settings.copy_filter", "Copy Filter as View Settings", Part::Filter),
        ("view_settings.copy_search", "Copy Search as View Settings", Part::Search),
        ("view_settings.copy_highlights", "Copy Highlights as View Settings", Part::Highlights),
        ("view_settings.copy_columns", "Copy Columns as View Settings", Part::Columns),
    ];
    for (id, title, part) in ONE {
        w.palette.add(Command { log_only: true, ..Command::window(id, "View", title, move |w| copy_part(w, part)) });
    }
    w.palette.add(Command { log_only: true, ..Command::window("view_settings.copy_scope", "View", "Copy Scope as View Settings", |w| copy_part(w, Part::Scope)) });
}

// ----- the sheets ---------------------------------------------------------------------------

fn tick_row(label: String, on: bool, id: String, press: impl Fn() + 'static) -> View {
    let press = press_of(press);
    let cb = checkbox_in_row(on, size::ICON, theme().primary, Lucide::Check, label.clone(), &press);
    view()
        .h(px(size::ROW_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .test_id(&id)
        .on_press(run_of(&press))
        .child(cb)
        .child(ui(label).text_xs().text_color(theme().foreground))
}

fn sheet_title(t: &str) -> Text {
    ui(t.to_string()).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground)
}

fn buttons(cancel: impl Fn() + 'static, cancel_id: &str, go_label: &str, go_id: &str, go: impl Fn() + 'static) -> View {
    view()
        .flex_row()
        .gap_2()
        .pt_1()
        .child(spacer())
        .child(crate::devices::tab::button("Cancel", cancel_id, false, cancel))
        .child(crate::devices::tab::button(go_label.to_string(), go_id, true, go))
}

/// The Copy sheet: a tick per part, the text that will be copied, its size.
pub fn copy_overlay(w: Ws) -> impl IntoElement {
    let s = w.share;
    when(move || s.copy.with(|c| c.is_some()), move || {
        let card = dialog_surface(SHEET_W)
            .p(px(SHEET_PAD))
            .gap_2p5()
            .test_id("vs-copy-sheet")
            .on_press(|| {})
            .child(sheet_title("Copy View Settings"))
            .child(dynamic(move || copy_body(w)))
            .child(dynamic(move || {
                let n = s.copy.with(|c| c.as_ref().map_or(0, |c| copy_text(c).chars().count()));
                let none = s.copy.with(|c| c.as_ref().is_none_or(|c| c.ticked.is_empty()));
                let warn = n > vs::CHAT_WARN;
                view()
                    .gap_2()
                    .child(ui(format!("{n} characters{}", if warn { " — long for chat; untick a part" } else { "" })).text_xs().text_color(if warn { theme().warn() } else { theme().faint() }).test_id("vs-copy-size"))
                    .child(buttons(move || s.copy.set(None), "vs-copy-cancel", "Copy", "vs-copy-go", move || if !none { confirm_copy(w) }))
            }));
        dialog(SHEET_TOP, Scrim::new().backdrop_id("vs-copy-backdrop"), move || s.copy.set(None), card)
    })
}

fn copy_body(w: Ws) -> View {
    let s = w.share;
    let Some(sheet) = s.copy.get() else { return view() };
    let mut body = view().gap_1();
    for part in sheet.settings.present() {
        let on = sheet.ticked.contains(&part);
        body = body.child(tick_row(part.label().to_string(), on, format!("vs-copy-tick-{}", part.name()), move || {
            s.copy.update(|c| {
                if let Some(c) = c {
                    match c.ticked.iter().position(|p| *p == part) {
                        Some(i) => {
                            c.ticked.remove(i);
                        }
                        None => c.ticked.push(part),
                    }
                }
            })
        }));
    }
    let text = copy_text(&sheet);
    let mut lines = view().p_2().rounded_md().bg(theme().muted).test_id("vs-copy-preview");
    for l in text.lines() {
        lines = lines.child(mono(l.to_string()).text_xs().text_color(theme().fg_2()));
    }
    body.child(scroll().max_h(px(LIST_MAX_H)).child(lines))
}

/// The Paste sheet: per part a tick, Replace or Add, and what changes.
pub fn paste_overlay(w: Ws) -> impl IntoElement {
    let s = w.share;
    when(move || s.paste.with(|p| p.is_some()), move || {
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("enter", always, move |_| confirm_paste(w));
        let card = dialog_surface(SHEET_W)
            .p(px(SHEET_PAD))
            .gap_2p5()
            .test_id("vs-paste-sheet")
            .on_press(|| {})
            .child(sheet_title("Paste View Settings"))
            .child(dynamic(move || paste_body(w)))
            .child(buttons(move || s.paste.set(None), "vs-paste-cancel", "Apply", "vs-paste-go", move || confirm_paste(w)));
        dialog(SHEET_TOP, Scrim::new().backdrop_id("vs-paste-backdrop"), move || s.paste.set(None), card)
    })
}

fn paste_body(w: Ws) -> View {
    let s = w.share;
    let Some(sheet) = s.paste.get() else { return view() };
    let snap = match snapshot(w) {
        Ok(snap) => snap,
        Err(e) => return view().child(ui(e).text_color(theme().destructive)),
    };
    // Every part is planned (ticked or not) so each row shows what it would do.
    let choices: Vec<Choice> = sheet.ticks.iter().map(|t| Choice { part: t.part, mode: t.mode }).collect();
    let plan = plan_for(&snap, &sheet.pasted, &choices);
    let dim = |t: String, id: String| ui(t).text_xs().text_color(theme().faint()).test_id(&id);
    let mut list = view().gap_2();
    if let Some(n) = &plan.format_note {
        list = list.child(ui(n.clone()).text_xs().text_color(theme().warn()).test_id("vs-paste-format"));
    }
    for t in &sheet.ticks {
        let part = t.part;
        let pp = plan.part(part);
        let mut row = view().gap_0p5().test_id(&format!("vs-paste-row-{}", part.name()));
        let head = view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(tick_row(part.label().to_string(), t.on, format!("vs-paste-tick-{}", part.name()), move || {
                s.paste.update(|p| {
                    if let Some(x) = p.as_mut().and_then(|p| p.ticks.iter_mut().find(|t| t.part == part)) {
                        x.on = !x.on;
                    }
                })
            }))
            .child(spacer())
            .child(mode_bar(w, *t));
        row = row.child(head);
        match pp {
            Some(pp) => {
                for (i, l) in pp.changes.iter().enumerate() {
                    row = row.child(mono(l.clone()).text_xs().text_color(theme().fg_2()).test_id(&format!("vs-paste-change-{}-{i}", part.name())));
                }
                for (i, l) in pp.notes.iter().enumerate() {
                    row = row.child(dim(l.clone(), format!("vs-paste-note-{}-{i}", part.name())));
                }
                for (i, l) in pp.skipped.iter().enumerate() {
                    row = row.child(ui(format!("Skipped: {l}")).text_xs().text_color(theme().warn()).test_id(&format!("vs-paste-skip-{}-{i}", part.name())));
                }
                if pp.changes.is_empty() && pp.skipped.is_empty() {
                    row = row.child(dim("Changes nothing here".to_string(), format!("vs-paste-same-{}", part.name())));
                }
            }
            None => row = row.child(dim("Nothing to apply".to_string(), format!("vs-paste-same-{}", part.name()))),
        }
        list = list.child(row);
    }
    if !plan.not_understood.is_empty() {
        let items: Vec<String> = plan.not_understood.iter().map(|k| format!("`{}`", vs::escape_display(k))).collect();
        list = list.child(dim(format!("Not understood: {}", items.join(", ")), "vs-paste-unknown".to_string()));
    }
    view().child(scroll().max_h(px(LIST_MAX_H)).child(list))
}

/// The Replace / Add choice of a row (Search has Replace only).
fn mode_bar(w: Ws, t: Tick) -> View {
    let s = w.share;
    let part = t.part;
    let seg = move |mode: Mode, label: &'static str| {
        Seg::new(label, format!("vs-paste-mode-{}-{}", part.name(), label.to_lowercase()), t.mode == mode, move || {
            s.paste.update(|p| {
                if let Some(x) = p.as_mut().and_then(|p| p.ticks.iter_mut().find(|t| t.part == part)) {
                    x.mode = mode;
                }
            })
        })
    };
    let mut items = vec![seg(Mode::Replace, "Replace")];
    if Mode::Add.allowed_for(part) {
        items.push(seg(Mode::Add, "Add"));
    }
    segments("Paste mode", SegSize::Small, items)
}

/// The toast's "Save as Saved Scope…" after View Settings with a Scope were
/// pasted: the Scope panel, with its name field open.
fn save_scope_action() -> ToastAction {
    ToastAction::Call {
        label: "Save as Saved Scope…",
        arg: String::new(),
        run: |w, _| {
            crate::spaces::show::show_panel(w, Panel::Scope);
            name_scope(w, Some(None));
        },
    }
}
