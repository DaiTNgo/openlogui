//! The Open picker (⌘O), over the workspace: one input, one list, one
//! sentence. The sentence says what Enter does; each of its accent words is
//! a choice (Open or Follow, which Device, from when, into which Log Space).
//! Options (⌘.) lays the same choices out, with the rarer ones: names, the
//! folder and files apart, rotated files, a command instead.

use nsh_icon_lucide::Lucide;
use crate::device::SignIn;
use crate::kit::*;
use nsh_base::theme;
use nsh_base::{MenuEvent, MenuItemElement, menu, menu_item};
use crate::overlay_kit::{menu_list, menu_popup_style};
use nsh_core::overlay::{Align, Placement};
use crate::picker::{self, Recent, Verb};
use crate::saved::SpaceKind;
use crate::space::{file_names, numbered, space_name};
use crate::state::*;
use nsh_core::element::input;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::tokens::AppTheme;
use std::path::PathBuf;
use std::rc::Rc;


// ----- the picker's own lengths ---------------------------------------------------
// One of a kind to the picker; each says why it is not a `kit` token.

/// The dialog: wide enough for a long path and the sentence.
pub(crate) const DIALOG_W: f32 = 680.0; // token-ok: the picker's own dialog width
/// A fixed height: the list takes what the field, Options and the foot leave.
const DIALOG_H: f32 = 480.0; // token-ok: the picker's own fixed dialog height
/// From the window's top to the dialog.
pub(crate) const DIALOG_TOP: f32 = 72.0; // token-ok: the picker's own place in the window
/// The field bar: a field with `sp::LG` above and below it.
const FIELD_BAR_H: f32 = size::FIELD_H + 2.0 * sp::LG;
/// The foot: a go button with `sp::LG` above and below it.
const FOOT_H: f32 = size::SMALL_BAR_H + 2.0 * sp::LG;
/// A choice's menu: its width, and its bottom just over the foot's buttons.
const MENU_W: f32 = 300.0; // token-ok: wide enough for a choice and its hint
/// The label column of Options' rows ("Read", "Into", "File names").
const LABEL_W: f32 = 96.0; // token-ok: the widest Options label
/// The Name fields: the new Log Space's, and each file's.
const SPACE_NAME_W: f32 = 220.0; // token-ok: a Log Space name field
const FILE_NAME_W: f32 = 170.0; // token-ok: a file name field
/// The note after a file's Name field ("taken", "a.log is taken"): a fixed
/// slot, so the path after it stays put as the note changes (ticket 20).
const NAME_NOTE_W: f32 = 120.0; // token-ok: room for the file name notes
/// The Name fields scroll in a fixed height: ticking a file, or picking
/// where they go, never moves Read and Into (ticket 20).
const NAMES_H: f32 = 150.0; // token-ok: about five Name rows
/// A list row's name, before what follows it.
const ROW_NAME_MAX_W: f32 = 320.0; // token-ok: half the dialog for a name
/// Why a file inside an archive can't be read: under the entries' names.
const ENTRY_NOTE_INDENT: f32 = 44.0; // token-ok: lines up with the entries' names
/// Recent: the ⋯ button, and the verb column after it ("Follow ⏎").
const RECENT_EDIT_W: f32 = 26.0; // token-ok: the Recent row's ⋯ button
const RECENT_VERB_W: f32 = 66.0; // token-ok: the widest verb, "Follow ⏎"
/// The slot at the end of every file row, holding an archive's chevron
/// when it has one: sizes line up, Open or Follow alike (ticket 20).
const TRAIL_W: f32 = 28.0; // token-ok: an archive chevron's button
/// "N ticked" / "new server" after the field: a fixed slot, right-aligned,
/// so the field keeps its width as the count comes and goes (ticket 20).
const TICKED_W: f32 = 72.0; // token-ok: room for "new server" and "999 ticked"
/// The go button keeps one width for Open, Follow and Copy (ticket 20).
const GO_MIN_W: f32 = 92.0; // token-ok: "Follow ⏎" with its padding
/// The inner padding of the Options and Back buttons and of the segments.
const TIGHT_PAD: f32 = 9.0; // token-ok: the picker's compact buttons
/// The Options button's sliders icon, a little under `size::ICON`.
const OPTIONS_ICON: f32 = 13.0;

/// Where Follow starts reading a Remote File.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Since {
    Newest,
    Hour,
    Day,
    /// A time typed in Options (`10:00`, `2026-12-12 09:30`).
    Time,
}

impl Since {
    pub fn label(self, at: &str) -> String {
        match self {
            Since::Newest => "the newest lines".into(),
            Since::Hour => "the last hour".into(),
            Since::Day => "the last 24 h".into(),
            Since::Time if at.trim().is_empty() => "a time…".into(),
            Since::Time => at.trim().to_string(),
        }
    }

    /// The Starting Time it reads from (None: the newest lines).
    pub fn start(self, at: &str) -> Option<String> {
        match self {
            Since::Newest => None,
            Since::Hour => Some("1h".into()),
            Since::Day => Some("24h".into()),
            Since::Time => Some(at.trim().to_string()).filter(|t| !t.is_empty()),
        }
    }
}

/// The Open picker (⌘O): open, what is typed, the files ticked, where they go
/// (None: a new Static Log Space), its field, the Name fields and its choices.
#[derive(Clone, Copy)]
pub struct Picker {
    pub open: Signal<bool>,
    pub q: Signal<String>,
    pub ticked: Signal<Vec<PathBuf>>,
    pub into: Signal<Option<u64>>,
    pub field: ElementRef,
    /// The Name fields (a new Log Space's, each file's).
    pub names: PkNames,
    /// Open or Follow, from when, Options shown, ….
    pub opt: PkOpts,
}

impl Picker {
    pub fn new() -> Self {
        Picker { open: signal(false), q: signal(String::new()), ticked: signal(Vec::new()), into: signal(None), field: element_ref(), names: PkNames::new(), opt: PkOpts::new() }
    }
}

/// The picker's choices besides where the files go (`pk.into`, `live.pk.into`).
#[derive(Clone, Copy)]
pub struct PkOpts {
    /// Options (⌘.) shows.
    pub adv: Signal<bool>,
    /// Files of this Mac are followed as they grow (Live), not opened as they are.
    pub follow_local: Signal<bool>,
    /// Files of a Device are copied whole once (Static), not followed.
    pub copy: Signal<bool>,
    pub since: Signal<Since>,
    pub at: Signal<String>,
    /// Copy whole also copies the Rotated Files.
    pub rot: Signal<bool>,
    /// The choice of the sentence whose menu is open.
    pub pop: Signal<Option<&'static str>>,
    /// Quick Connect: how to sign in, and through which Jump Server.
    pub sign_in: Signal<SignIn>,
    pub jump: Signal<Option<String>>,
    /// Quick Connect… was picked: the list shows how to type a server and
    /// how to sign in to it, before anything is typed.
    pub quick: Signal<bool>,
    /// Archives opened in the list, with their files (None while reading off UI thread).
    pub zips: Signal<Vec<(PathBuf, Option<Result<Vec<(String, u64)>, String>>)>>,
    /// Files inside Archives ticked one by one: the Archive and the entry.
    pub entries: Signal<Vec<(PathBuf, String)>>,
    /// Every Device shows in the start list, not the first few.
    pub more_devs: Signal<bool>,
    /// The name typed for a new Live Log Space of a Device.
    pub live_name: Signal<Option<String>>,
    /// What was typed before each step into a folder, a Device or Quick
    /// Connect, newest last: Back goes to it (the start list when empty).
    pub back: Signal<Vec<String>>,
}

impl PkOpts {
    pub fn new() -> Self {
        PkOpts {
            adv: signal(false),
            follow_local: signal(false),
            copy: signal(false),
            since: signal(Since::Newest),
            at: signal(String::new()),
            rot: signal(false),
            pop: signal(None),
            sign_in: signal(SignIn::Agent),
            jump: signal(None),
            quick: signal(false),
            zips: signal(Vec::new()),
            entries: signal(Vec::new()),
            more_devs: signal(false),
            live_name: signal(None),
            back: signal(Vec::new()),
        }
    }

    pub fn reset(self) {
        self.adv.set(false);
        self.follow_local.set(false);
        self.copy.set(false);
        self.since.set(Since::Newest);
        self.at.set(String::new());
        self.rot.set(false);
        self.pop.set(None);
        self.sign_in.set(SignIn::Agent);
        self.jump.set(None);
        self.quick.set(false);
        self.zips.set(Vec::new());
        self.entries.set(Vec::new());
        self.more_devs.set(false);
        self.live_name.set(None);
        self.back.set(Vec::new());
    }
}

impl Default for PkOpts {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether the Log Space `id` can take files of this Mac opened the way the
/// picker says: a Static one for Open, any Live one for Follow (a Live Log
/// Space follows files on several Devices, this Mac's among them).
fn into_ok(w: Ws, id: u64, follow: bool) -> bool {
    let kind = w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| e.kind));
    if follow {
        kind == Some(SpaceKind::Live) && crate::live::is_live(w, id)
    } else {
        kind == Some(SpaceKind::Static)
    }
}

/// Where files of this Mac go: the open Log Space picked, if it can take them.
pub fn local_into(w: Ws) -> Option<u64> {
    let follow = w.pk.opt.follow_local.get();
    w.pk.into.get().filter(|id| into_ok(w, *id, follow))
}

/// Where files followed on this Mac go: the open Live Log Space picked, if it
/// can take them (whatever the Open / Follow switch says now).
pub(crate) fn follow_dest(w: Ws) -> Option<u64> {
    w.pk.into.get_untracked().filter(|id| into_ok(w, *id, true))
}

/// Follows `paths` of this Mac, files that are not there yet included (the
/// source waits for them), in the Live Log Space `into` or a new one named
/// after them, and keeps them in Recent. Nothing is checked against the disk:
/// `pk_targets` takes only files that exist, this takes what it is given.
pub(crate) fn follow_paths(w: Ws, paths: Vec<PathBuf>, into: Option<u64>) {
    if paths.is_empty() {
        return;
    }
    let name = into.is_none().then(|| numbered(&space_name(&paths), &w.names_taken()));
    let label = name.clone().unwrap_or_else(|| space_name(&paths));
    crate::live::follow_local(w, paths.clone(), into, name, Vec::new());
    keep_recent(w, Recent { name: label, paths, verb: Verb::Follow, at: picker::now(), ..Default::default() });
}

/// What "Browse this Mac…" does with the files picked in the system's open
/// dialog, by the Open / Follow switch (`follow`, read when it was pressed):
/// Follow follows them (Archives cannot grow, so they are left out) into the
/// Live Log Space picked (`into`) or a new one; Open opens them as they are in
/// a new Static Log Space.
pub(crate) fn browsed(w: Ws, paths: Vec<PathBuf>, follow: bool, into: Option<u64>) {
    if paths.is_empty() {
        return;
    }
    if !follow {
        w.open_new_space(paths, None, Vec::new());
        return;
    }
    let files: Vec<PathBuf> = paths.into_iter().filter(|p| !is_archive_name(&p.to_string_lossy())).collect();
    if files.is_empty() {
        w.say("An archive opens in a Static Log Space only: switch to Open".to_string());
        return;
    }
    follow_paths(w, files, into);
}

/// One open Log Space as the Into choice shows it: the part of `w.spaces`
/// that a Live batch does not change.
#[derive(Clone, PartialEq)]
struct IntoRow {
    id: u64,
    name: String,
    /// Whether the files can go into it, the way the picker opens them.
    ok: bool,
    /// What the menu says: "Static · 3 files", or why it is off.
    hint: String,
}

/// What the Into choice reads of the open Log Spaces, as memos with
/// `PartialEq`: `w.spaces` is written by every Live batch, and these change
/// only when a Log Space comes, goes, is renamed or changes its files.
#[derive(Clone, Copy)]
struct IntoNow {
    id: Memo<Option<u64>>,
    rows: Memo<Vec<IntoRow>>,
}

fn into_now(w: Ws) -> IntoNow {
    let id = computed(move || local_into(w));
    let rows = computed(move || {
        let follow = w.pk.opt.follow_local.get();
        let spaces: Vec<(u64, String, SpaceKind, usize)> = w.spaces.with(|v| v.iter().map(|e| (e.id, e.name.clone(), e.kind, e.names.len())).collect());
        spaces
            .into_iter()
            .map(|(id, name, kind, n)| {
                let live = kind == SpaceKind::Live;
                let files = format!("{}", plural(n, "file"));
                let ok = into_ok(w, id, follow);
                let hint = if ok {
                    if live { format!("Live · {files}") } else { format!("Static · {files}") }
                } else {
                    match (follow, live) {
                        (true, false) => "Static — can't follow".to_string(),
                        (true, true) => "Live — closed, open it first".to_string(),
                        (false, _) => "Live — opens no files as they are".to_string(),
                    }
                };
                IntoRow { id, name, ok, hint }
            })
            .collect()
    });
    IntoNow { id, rows }
}

/// What the picker opens on this Mac: the files ticked or typed (not
/// Archives, when following: what is inside one cannot grow).
pub fn local_targets(w: Ws) -> Vec<PathBuf> {
    let mut t = w.pk_targets();
    if w.pk.opt.follow_local.get() {
        t.retain(|p| !is_archive_name(&p.to_string_lossy()));
    }
    t
}

/// What gets a name in Options: the files, then those picked inside Archives
/// (by their own file name).
pub fn local_named(w: Ws) -> Vec<PathBuf> {
    let mut v = local_targets(w);
    if !w.pk.opt.follow_local.get() {
        v.extend(w.pk.opt.entries.get().into_iter().map(|(_, e)| PathBuf::from(e.rsplit('/').next().unwrap_or(&e))));
    }
    v
}

/// The name suggested for a new Log Space: that of the Archive when what is
/// opened is one Archive (or entries ticked from one), else as `space_name`.
fn suggested_base(w: Ws, paths: &[PathBuf]) -> String {
    let local = local_targets(w);
    let entries = w.pk.opt.entries.get();
    let from_one = |a: &PathBuf| entries.iter().all(|(x, _)| x == a);
    match (local.as_slice(), entries.first()) {
        ([], Some((a, _))) if !w.pk.opt.follow_local.get() && from_one(a) => crate::archives::space_name(a),
        ([one], None) if crate::archives::kind(one).is_some() => crate::archives::space_name(one),
        _ => space_name(paths),
    }
}

/// Puts `r` first in Recent.
pub fn keep_recent(w: Ws, r: Recent) {
    let mut v = w.recent.get_untracked();
    picker::remember(&mut v, r);
    w.recent.set(v);
}

/// The picker's Name fields: what the user typed over the suggested names
/// (a new Log Space's; each file's, by path). Untouched fields show the
/// suggestion, numbered when the name is taken.
#[derive(Clone, Copy)]
pub struct PkNames {
    pub space: Signal<Option<String>>,
    pub files: Signal<Vec<(PathBuf, String)>>,
}

/// A Name field as it shows: its text, the small note beside it, and whether
/// the name is taken (the field turns red and Open is off).
pub struct NameField {
    pub value: String,
    pub note: String,
    pub bad: bool,
}

impl PkNames {
    pub fn new() -> Self {
        PkNames { space: signal(None), files: signal(Vec::new()) }
    }

    pub fn reset(self) {
        self.space.set(None);
        self.files.set(Vec::new());
    }

    /// The Log Space's field (None when the files go into an open space),
    /// and each file's, for opening `paths`.
    pub fn fields(self, w: Ws, paths: &[PathBuf]) -> (Option<NameField>, Vec<NameField>) {
        let target = local_into(w).and_then(|id| w.spaces.with(|v| v.iter().find(|e| e.id == id).cloned()));
        let in_target: Vec<String> = target.as_ref().map(|t| t.names.clone()).unwrap_or_default();
        let suggested = match local_into(w).filter(|_| w.pk.opt.follow_local.get()) {
            // Into a Live Log Space: a name another Device's file has is suggested as `name@This Mac`.
            Some(id) => live_file_names(w, id, paths),
            None => file_names(paths, &in_target),
        };
        let edits = self.files.get();
        let edit_of = |p: &PathBuf| edits.iter().find(|(q, _)| q == p).map(|(_, v)| v.clone());
        let values: Vec<String> = paths.iter().zip(&suggested).map(|(p, s)| edit_of(p).unwrap_or_else(|| s.clone())).collect();
        let files = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let t = values[i].trim();
                let bad = t.is_empty() || in_target.iter().any(|n| n == t) || values.iter().enumerate().any(|(j, v)| j != i && v.trim() == t);
                let base = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let note = if bad {
                    if t.is_empty() { "needs a name".to_string() } else { "taken".to_string() }
                } else if edit_of(p).is_none() && suggested[i] != base {
                    format!("{base} is taken")
                } else {
                    String::new()
                };
                NameField { value: values[i].clone(), note, bad }
            })
            .collect();
        let space = target.is_none().then(|| {
            let taken = w.spaces.with(|v| v.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
            let base = suggested_base(w, paths);
            let suggested = numbered(&base, &taken);
            let typed = self.space.get();
            let value = typed.clone().unwrap_or_else(|| suggested.clone());
            let t = value.trim().to_string();
            let bad = t.is_empty() || taken.contains(&t);
            let note = if bad {
                if t.is_empty() { "A Log Space needs a name".to_string() } else { format!("A Log Space named {t} already exists") }
            } else if typed.is_none() && suggested != base {
                format!("{base} is taken, so it got a number")
            } else {
                String::new()
            };
            NameField { value, note, bad }
        });
        (space, files)
    }

    /// The names to open `paths` with (the space's, None when it goes into
    /// an open one; each file's), or None while one of them is taken.
    pub fn chosen(self, w: Ws, paths: &[PathBuf]) -> Option<(Option<String>, Vec<String>)> {
        let (space, files) = self.fields(w, paths);
        if space.as_ref().is_some_and(|s| s.bad) || files.iter().any(|f| f.bad) {
            return None;
        }
        Some((space.map(|s| s.value.trim().to_string()), files.into_iter().map(|f| f.value.trim().to_string()).collect()))
    }
}

/// The names to suggest for `paths` of this Mac followed into the Live Log
/// Space `id`: the file's name; with the Device's name after an `@` when
/// a file of another Device has it; numbered when one of this Mac has it.
fn live_file_names(w: Ws, id: u64, paths: &[PathBuf]) -> Vec<String> {
    let mut taken: Vec<(String, String)> = w.live.info.with_untracked(|m| m.get(&id).map(|i| i.files.iter().map(|f| (f.name.clone(), crate::os_words::shown_device_here(&f.device))).collect()).unwrap_or_default());
    let here = crate::os_words::shown_device_here(crate::os_words::LOCAL_DEVICE);
    paths
        .iter()
        .map(|p| {
            let base = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let n = crate::live_sources::suggest_name(&base, &here, &taken);
            taken.push((n.clone(), here.clone()));
            n
        })
        .collect()
}

/// The Name fields under the list: the new Log Space's, then one per file.
fn names_panel(w: Ws, now: IntoNow) -> View {
    let names = w.pk.names;
    // Rebuilt only when the files change, so typing keeps the caret in its field.
    let body = dynamic(move || {
        let paths = Rc::new(local_named(w));
        let into_new = now.id.get().is_none();
        let mut v = view().py_0p5().gap_1();
        if paths.is_empty() {
            return v;
        }
        let label = |t: &'static str| ui(t).w(px(LABEL_W)).flex_none().text_xs().text_color(theme().muted_foreground);
        // `note_w`: a fixed slot for the note, when something follows it.
        let field = |value: Rc<dyn Fn() -> NameField>, w_px: f32, note_w: Option<f32>, id: String, label_text: &'static str, on: Rc<dyn Fn(String)>| {
            let (v1, v2, v3, v4) = (value.clone(), value.clone(), value.clone(), value);
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    input()
                        .w(px(w_px))
                        .flex_none()
                        .h(px(size::BTN))
                        .px_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(move || if v1().bad { theme().error_edge() } else { theme().border })
                        .font_family(crate::kit::mono_family())
                        .text_xs()
                        .label(label_text)
                        .value(move || v2().value)
                        .on_change(move |s: &str| on(s.to_string()))
                        .test_id(&id),
                )
                .child({
                    let note = ui(move || SharedString::from(v3().note)).truncate().text_xs().text_color(move || if v4().bad { theme().destructive } else { theme().faint() }).test_id(&format!("{id}-note"));
                    match note_w {
                        Some(nw) => note.w(px(nw)).flex_none(),
                        None => note,
                    }
                })
        };
        if into_new {
            let p = paths.clone();
            let value: Rc<dyn Fn() -> NameField> = Rc::new(move || names.fields(w, &p).0.unwrap_or(NameField { value: String::new(), note: String::new(), bad: false }));
            v = v.child(view().flex_row().items_center().child(label("Name")).child(field(value, SPACE_NAME_W, None, "pk-space-name".into(), "Log Space name", Rc::new(move |s| names.space.set(Some(s))))));
        } else {
            // Into an open Log Space: its name, off, in the field's place, so
            // the rows keep their places (ticket 20).
            // Read by the text itself, so a rename does not make the fields again.
            let into = move || SharedString::from(now.id.get().and_then(|id| now.rows.with(|r| r.iter().find(|x| x.id == id).map(|x| x.name.clone()))).unwrap_or_default());
            v = v.child(
                view().flex_row().items_center().child(label("Name")).child(
                    view()
                        .w(px(SPACE_NAME_W))
                        .h(px(size::BTN))
                        .flex_none()
                        .flex_row()
                        .items_center()
                        .px_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(theme().border)
                        .opacity(alpha::DISABLED)
                        .test_id("pk-space-name-off")
                        .child(mono(into).truncate().text_color(theme().faint())),
                ),
            );
        }
        for (i, path) in paths.iter().enumerate() {
            let p = paths.clone();
            let value: Rc<dyn Fn() -> NameField> = Rc::new(move || names.fields(w, &p).1.remove(i));
            let at = path.clone();
            let on = Rc::new(move |s: String| {
                let mut e = names.files.get();
                match e.iter_mut().find(|(q, _)| *q == at) {
                    Some(x) => x.1 = s,
                    None => e.push((at.clone(), s)),
                }
                names.files.set(e);
            });
            let row = view()
                .flex_row()
                .items_center()
                .child(label(if i == 0 { if paths.len() > 1 { "File names" } else { "File name" } } else { "" }))
                .child(field(value, FILE_NAME_W, Some(NAME_NOTE_W), format!("pk-name-{i}"), "File name", on))
                .child(mono(picker::tilde(path)).flex_1().min_w(px(0.0)).ml_2().truncate().text_xs().text_color(theme().ghost()));
            v = v.child(row);
        }
        v
    });
    // Scrolls on its own, so many files (a glob) never push Open out of the dialog.
    view().flex_none().test_id("pk-names").child(scroll().h(px(NAMES_H)).child(body))
}

/// `user@host[:port][:/path]` whose host is not a Device: Quick Connect.
pub fn is_quick(w: Ws, q: &str) -> bool {
    let q = q.trim();
    let Some((user, rest)) = q.split_once('@') else { return false };
    if user.is_empty() || user.contains([' ', '/', ':']) || rest.is_empty() {
        return false;
    }
    let host = rest.split(':').next().unwrap_or(rest);
    !host.is_empty() && w.dev.get(host).is_none() && w.dev.get(q.split(':').next().unwrap_or(q)).is_none()
}

pub fn is_archive_name(name: &str) -> bool {
    [".gz", ".zip", ".tar", ".tgz", ".zst", ".xz", ".bz2"].iter().any(|x| name.ends_with(x))
}

/// An Archive that holds several files, so they can be ticked one by one.
fn holds_many(name: &str) -> bool {
    [".zip", ".tar", ".tgz", ".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"].iter().any(|x| name.ends_with(x))
}

// ----- the parts the sentence and Options are made of --------------------------

fn word(t: impl Into<String>) -> View {
    view().child(ui(t.into()).text_xs().text_color(theme().fg_2()))
}

/// A choice of the sentence: its value in accent, and the `Menu` a press opens above it (Up/Down/Return/Escape,
/// a press outside closes it). `which` names it in `w.pk.opt.pop`, which other code clears to close every menu.
pub fn tok(w: Ws, t: impl Into<String>, which: &'static str, id: &str, menu_id: &str, items: Vec<Opt>) -> View {
    let pop = w.pk.opt.pop;
    let trigger = view()
        .cursor_pointer()
        .border_b(px(1.0))
        .border_color(theme().primary_border())
        .test_id(id)
        .child(ui(t.into()).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary));
    let list = items.into_iter().fold(menu_list(menu_id), |m, o| m.child(opt_row(o)));
    view().flex_none().child(
        menu()
            .open(move || Some(pop.get() == Some(which)))
            .on_open_change(move |e: &MenuEvent| {
                if let MenuEvent::OpenChange(open, _) = e {
                    if *open {
                        pop.set(Some(which));
                    } else if pop.get_untracked() == Some(which) {
                        pop.set(None);
                    }
                }
            })
            .placement(Placement::Top)
            .align(Align::Start)
            .offset(Points(sp::XS))
            .popup_style(menu_popup_style(MENU_W))
            .trigger(trigger)
            .child(list),
    )
}

/// One item of a choice's menu.
pub struct Opt {
    pub label: String,
    pub hint: String,
    pub on: bool,
    /// Off: shown dimmed, with `hint` saying why, and not picked.
    pub ok: bool,
    pub id: String,
    pub pick: Rc<dyn Fn()>,
}

pub fn opt(label: impl Into<String>, hint: impl Into<String>, on: bool, id: impl Into<String>, pick: impl Fn() + 'static) -> Opt {
    Opt { label: label.into(), hint: hint.into(), on, ok: true, id: id.into(), pick: Rc::new(pick) }
}

pub fn opt_off(label: impl Into<String>, hint: impl Into<String>, id: impl Into<String>) -> Opt {
    Opt { label: label.into(), hint: hint.into(), on: false, ok: false, id: id.into(), pick: Rc::new(|| {}) }
}

/// One item of a choice's menu: a tick when it is the current one, its label, its hint. An item that is off is
/// shown dimmed, with its hint saying why, and cannot be chosen.
fn opt_row(o: Opt) -> MenuItemElement {
    let on = o.on;
    let pick = o.pick.clone();
    let tick = if on { view().w(px(size::ICON_SM)).child(icon(Lucide::Check, size::ICON_SM).text_color(theme().primary)) } else { view().w(px(size::ICON_SM)) };
    menu_item()
        .flex_row()
        .items_center()
        .h(px(size::SMALL_BAR_H))
        .gap_2()
        .px_2p5()
        .cursor_pointer()
        .hover(|s| s.bg(crate::colors::fg_over(alpha::HOVER_OVERLAY)))
        .focus(|s| s.bg(crate::colors::fg_over(alpha::HOVER_OVERLAY)))
        .role(AccessibilityRole::MenuItemRadio)
        .checked(move || Some(on))
        .disabled(!o.ok)
        .accessibility_label(o.label.clone())
        .accessibility_description(o.hint.clone())
        .test_id(&o.id)
        .on_select(move || pick())
        .child(tick)
        .child(ui(o.label.clone()).text_xs().text_color(if o.ok { theme().foreground } else { theme().ghost() }))
        .child(ui(o.hint.clone()).flex_1().truncate().text_xs().text_color(theme().faint()))
}

/// A row of Options: its label on the left, its control on the right.
pub fn orow(label: &str, control: impl IntoElement) -> View {
    view()
        .flex_row()
        .items_center()
        .min_h(px(size::SMALL_BAR_H))
        .child(ui(label.to_string()).w(px(LABEL_W)).flex_none().text_xs().text_color(theme().muted_foreground))
        .child(view().flex_1().min_w(px(0.0)).child(control))
}

/// A segmented control: one of its parts is on.
pub fn seg(parts: Vec<(String, bool, String, Rc<dyn Fn()>)>) -> View {
    let mut v = segment_bar().items_center();
    for (label, on, id, pick) in parts {
        v = v.child(
            view()
                .h(px(size::BTN_SM))
                .px(px(TIGHT_PAD))
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .bg(if on { theme().background } else { theme().muted })
                .test_id(&id)
                .on_press(move || pick())
                .child(ui(label).text_xs().text_color(if on { theme().foreground } else { theme().muted_foreground })),
        );
    }
    view().flex_row().child(v)
}

/// The accent button at the end of the sentence (Open, Follow, Copy, Connect).
pub fn go_button(label: &str, id: &str, can: bool, go: impl Fn() + 'static) -> View {
    view()
        .h(px(size::SMALL_BAR_H))
        .min_w(px(GO_MIN_W))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3()
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .border_color(if can { theme().primary } else { theme().border })
        .bg(if can { theme().primary } else { theme().muted })
        .label(label.to_string())
        .test_id(id)
        .on_press(move || {
            if can {
                go();
            }
        })
        .child(ui(label.to_string()).text_color(if can { theme().background } else { theme().ghost() }).font_weight(FontWeight::SEMIBOLD))
        .child(ui("⏎").text_xs().text_color(if can { theme().background } else { theme().ghost() }))
}

/// The Options button beside the sentence (⌘.).
pub fn options_button(w: Ws) -> View {
    let adv = w.pk.opt.adv;
    let on = adv.get();
    view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .px(px(TIGHT_PAD))
        .rounded_md()
        .border_1()
        .border_color(if on { theme().primary_border() } else { theme().border })
        .bg(if on { theme().selected() } else { theme().background })
        .cursor_pointer()
        .label(format!("Options ({})", crate::palette_ui::key_label("mod+.")))
        .test_id("pk-options")
        .on_press(move || {
            adv.set(!adv.get_untracked());
            w.pk.opt.pop.set(None);
        })
        .child(icon(Lucide::SlidersHorizontal, OPTIONS_ICON).text_color(if on { theme().primary } else { theme().fg_2() }))
        .child(ui("Options").text_xs().text_color(if on { theme().primary } else { theme().fg_2() }))
}

/// The foot of the picker: the sentence, then its buttons, over its menus.
pub fn foot(sentence: View, buttons: Vec<View>) -> View {
    let mut row = view()
        .h(px(FOOT_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2p5()
        .px_3p5()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .bg(theme().sidebar)
        .relative()
        .child(sentence.flex_1().min_w(px(0.0)));
    for b in buttons {
        row = row.child(b);
    }
    row
}

pub fn sentence(parts: Vec<View>) -> View {
    let mut v = view().flex_row().items_center().gap_1().min_w(px(0.0)).overflow_hidden();
    for p in parts {
        v = v.child(p);
    }
    v
}

// ----- this Mac ---------------------------------------------------------------

/// The name of what Open or Follow reads now, for the sentence.
fn local_what(w: Ws, targets: &[PathBuf], entries: &[(PathBuf, String)]) -> String {
    let n = targets.len() + entries.len();
    let ticked = !w.pk.ticked.get().is_empty() || !entries.is_empty();
    match n {
        0 => String::new(),
        1 => match (targets.first(), entries.first()) {
            (Some(p), _) => p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            (None, Some((_, e))) => e.rsplit('/').next().unwrap_or(e).to_string(),
            _ => String::new(),
        },
        _ if ticked => format!("{n} files"),
        _ => format!("all {n} matching files"),
    }
}

fn local_into_text(w: Ws, now: IntoNow) -> String {
    let follow = w.pk.opt.follow_local.get();
    match now.id.get().and_then(|id| now.rows.with(|r| r.iter().find(|x| x.id == id).map(|x| x.name.clone()))) {
        Some(n) => n,
        None if follow => "a new Live Log Space".into(),
        None => "a new Static Log Space".into(),
    }
}

/// The open Log Spaces the files of this Mac could go into, the others dimmed with why.
fn local_into_opts(w: Ws, now: IntoNow, seg_ids: bool) -> Vec<Opt> {
    let follow = w.pk.opt.follow_local.get();
    let into = now.id.get();
    let pk_into = w.pk.into;
    let mut v = vec![opt(if follow { "a new Live Log Space" } else { "a new Static Log Space" }, "", into.is_none(), if seg_ids { "pk-into-seg-new" } else { "pk-into-new" }, move || pk_into.set(None))];
    for r in now.rows.get() {
        let id = r.id;
        if r.ok {
            v.push(opt(r.name, r.hint, into == Some(id), if seg_ids { format!("pk-into-seg-{id}") } else { format!("pk-into-{id}") }, move || pk_into.set(Some(id))));
        } else {
            v.push(opt_off(r.name, r.hint, format!("pk-into-off-{id}")));
        }
    }
    v
}

/// Whether Open / Follow can go: something to open, and no name taken. A
/// memo's body (see `picker_foot`): the names read `w.spaces`.
fn local_can(w: Ws) -> bool {
    let o = w.pk.opt;
    let targets = local_targets(w);
    let has_entries = !o.follow_local.get() && o.entries.with(|e| !e.is_empty());
    (!targets.is_empty() || has_entries) && w.pk.names.chosen(w, &local_named(w)).is_some()
}

fn local_foot(w: Ws, now: IntoNow, can: Memo<bool>) -> View {
    let o = w.pk.opt;
    let follow = o.follow_local.get();
    let targets = local_targets(w);
    let entries = if follow { Vec::new() } else { o.entries.get() };
    let what = local_what(w, &targets, &entries);
    let can = can.get();
    // Nothing to open yet: no sentence and no Options, only the list.
    let lhow = vec![
        opt("Open", "as they are · Static", !follow, "pk-lhow-open", move || o.follow_local.set(false)),
        opt("Follow", "as they grow · Live", follow, "pk-lhow-follow", move || o.follow_local.set(true)),
    ];
    let parts = if what.is_empty() { Vec::new() } else { vec![tok(w, if follow { "Follow" } else { "Open" }, "lhow", "pk-lhow", "pk-lhow-menu", lhow), word(what.clone()), word("in"), tok(w, local_into_text(w, now), "into", "pk-into", "pk-into-menu", local_into_opts(w, now, false))] };
    foot(
        sentence(parts),
        if what.is_empty() { vec![go_button(if follow { "Follow" } else { "Open" }, "pk-open", false, || {})] } else { vec![options_button(w), go_button(if follow { "Follow" } else { "Open" }, "pk-open", can, move || go_local(w))] },
    )
}

fn local_options(w: Ws) -> View {
    let o = w.pk.opt;
    let now = into_now(w);
    let read = dynamic(move || {
        let follow = o.follow_local.get();
        seg(vec![
            ("As they are (Static)".into(), !follow, "pk-read-static".into(), Rc::new(move || o.follow_local.set(false)) as Rc<dyn Fn()>),
            ("Follow as they grow (Live)".into(), follow, "pk-read-live".into(), Rc::new(move || o.follow_local.set(true))),
        ])
    });
    let into = dynamic(move || seg(local_into_opts(w, now, true).into_iter().filter(|x| x.ok).take(4).map(|x| (if x.id.ends_with("-new") { "New Log Space".to_string() } else { x.label }, x.on, x.id, x.pick)).collect()));
    view().gap_1p5().child(orow("Read", read)).child(orow("Into", into)).child(names_panel(w, now))
}

/// Opens `paths` into the Static Log Space `into`, or as a new one (the
/// Static Log Space of exactly these files, if there is one). Also what
/// "Workspace: Open Files…" with `paths` does (`space_cmds::open_files`).
pub(crate) fn open_local(w: Ws, paths: Vec<PathBuf>, into: Option<u64>, name: Option<String>, names: Vec<String>) {
    match into {
        Some(_) => w.open_space_as(paths, into, name, names),
        None => w.open_new_space(paths, name, names),
    }
}

/// Open or Follow, for files of this Mac.
pub fn go_local(w: Ws) {
    let o = w.pk.opt;
    let follow = o.follow_local.get_untracked();
    let paths = local_targets(w);
    let entries = if follow { Vec::new() } else { o.entries.get_untracked() };
    if paths.is_empty() && entries.is_empty() {
        return;
    }
    let into = local_into(w);
    // The names in the Options' fields; Open is off while one is taken.
    let Some((name, mut names)) = w.pk.names.chosen(w, &untracked(|| local_named(w))) else { return };
    let entry_names = names.split_off(paths.len().min(names.len()));
    w.close_picker();
    if follow {
        let label = name.clone().unwrap_or_else(|| space_name(&paths));
        crate::live::follow_local(w, paths.clone(), into, name, names);
        keep_recent(w, Recent { name: label, paths, verb: Verb::Follow, at: picker::now(), ..Default::default() });
        return;
    }
    if entries.is_empty() {
        open_local(w, paths, into, name, names);
        return;
    }
    // Entries of one Archive and nothing else: the Log Space is named after it.
    let only = paths.is_empty().then(|| entries.first().map(|(a, _)| a.clone()).filter(|a| entries.iter().all(|(x, _)| x == a))).flatten();
    let name = name.or_else(|| only.map(|a| numbered(&crate::archives::space_name(&a), &w.names_taken())));
    // Files inside Archives: only those are unpacked (beside their Archive,
    // into its folder), then they open with the rest.
    let label = name.clone().unwrap_or_else(|| "archive".to_string());
    w.load_pct.set(Some(0));
    w.root.run(|| {
        spawn(async move {
            let progress = crate::archives::Progress::new();
            let unpacking = progress.clone();
            let job = blocking(move || {
                // Each Archive once, its entries (`wanted`) with the names given them.
                let mut by_archive: Vec<(PathBuf, Vec<String>, Vec<String>)> = Vec::new();
                for (i, (a, e)) in entries.into_iter().enumerate() {
                    let n = entry_names.get(i).cloned().unwrap_or_default();
                    match by_archive.iter_mut().find(|(x, _, _)| *x == a) {
                        Some((_, es, ns)) => {
                            es.push(e);
                            ns.push(n);
                        }
                        None => by_archive.push((a, vec![e], vec![n])),
                    }
                }
                let mut got = crate::archives::Opened::default();
                for (a, wanted, these) in by_archive {
                    let more = crate::archives::unpack_entries(&a, &wanted, &these, &unpacking)?;
                    got.paths.extend(more.paths);
                    got.names.extend(more.names);
                    got.reports.extend(more.reports);
                }
                Ok::<_, String>(got)
            });
            let r = w.unpacking(&progress, true, &label, job).await.unwrap_or_else(|e| Err(e.to_string()));
            w.status.set(String::new());
            match r {
                Ok(crate::archives::Opened { paths: more, names: more_names, reports }) => {
                    let (mut all, mut all_names) = (paths, names);
                    all.extend(more);
                    all_names.extend(more_names);
                    // The read that follows says where they were unpacked.
                    crate::state::note_unpacked(reports);
                    open_local(w, all, into, name, all_names);
                    let _ = crate::state::take_noted();
                }
                Err(e) => {
                    w.load_pct.set(None);
                    w.say(format!("Could not open: {e}"));
                }
            }
        })
    });
}

/// A row of the list: icon, name, a muted part after it, meta on the right.
fn row(glyph: nsh_icon::Icon, glyph_c: AdaptiveColor, name: String, sub: String, meta: String) -> View {
    row_btn()
        .h(px(size::FIELD_H))
        .flex_none()
        .gap_2()
        .px_3p5()
        .child(icon(glyph, size::ICON).text_color(glyph_c))
        .child(mono(name).max_w(px(ROW_NAME_MAX_W)).truncate().text_xs().text_color(theme().foreground))
        .child(mono(sub).flex_1().truncate().text_xs().text_color(theme().faint()))
        .child(mono(meta).text_xs().text_color(theme().faint()))
}

/// A heading of the list (the folder listed, Recent, Devices).
pub fn head(t: String) -> View {
    view().h(px(size::ROW_H)).flex_none().justify_end().pb_1().px_3p5().child(ui(t).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().faint()))
}

/// A file of this Mac in the list: ticked by a press; off (dimmed) when it cannot be followed.
/// A file of the list: tick, glyph, name, size; no tag. `tip`, when not
/// empty, says what is special about it (an archive) on hover.
fn file_row(w: Ws, glyph: nsh_icon::Icon, name: String, tip: String, size: u64, on: bool, ok: bool, id: String, press: impl Fn() + 'static) -> View {
    let press = press_of(press);
    // A file that cannot be followed is not ticked by a press: its box is the plain look, nothing to focus.
    let tick_box = if ok { checkbox_in_row(on, size::ICON, theme().primary, Lucide::Check, format!("Tick {name}"), &press) } else { checkbox(on, size::ICON, theme().primary, Lucide::Check) };
    let r = view()
        .h(px(size::FIELD_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3p5()
        .bg(if on { theme().selected() } else { theme().background })
        .opacity(if ok { 1.0 } else { 0.5 })
        .test_id(&id)
        .child(tick_box)
        .child(icon(glyph, size::ICON).text_color(theme().hint()))
        .child(mono(name).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground))
        .child(mono(log_core::units::format_bytes(size)).flex_none().text_xs().text_color(theme().faint()));
    let _ = w;
    let r = if tip.is_empty() { r } else { r.tooltip(crate::overlay_kit::tip(tip)) };
    if ok {
        r.cursor_pointer().hover_row(on, theme().selected()).on_press(run_of(&press))
    } else {
        r
    }
}

/// The empty end of a file row with no chevron: as wide as an archive's.
fn trail() -> View {
    view().w(px(TRAIL_W)).flex_none()
}

fn local_list(w: Ws) -> View {
    let pk_ticked = w.pk.ticked;
    let o = w.pk.opt;
    let mut v = view().py_1();
    match w.pk_listing() {
        Err(e) => v.child(view().p_3p5().child(text(format!("Can't read this folder: {e}")).font_family(sans()).text_xs().text_color(theme().destructive))),
        Ok((dir, pat, entries)) => {
            let follow = o.follow_local.get();
            // The folder listed, and the pattern that filters it: always, with
            // the `..` row, so typing a pattern moves no row (ticket 20).
            v = v.child(head(if pat.is_empty() { picker::tilde(&dir) } else { format!("{} · {pat}", picker::tilde(&dir)) }));
            if let Some(up) = up_row(w) {
                v = v.child(up);
            }
            if entries.is_empty() {
                v = v.child(view().px_3p5().py_2().child(ui("Nothing here matches.").text_xs().text_color(theme().faint())));
            }
            let ticked = pk_ticked.get();
            let zips = o.zips.get();
            let picked = o.entries.get();
            for e in entries {
                if e.is_dir {
                    let into = format!("{}/", picker::tilde(&e.path).trim_end_matches('/'));
                    v = v.child(row(Lucide::Folder, theme().hint(), format!("{}/", e.name), String::new(), String::new()).test_id(&format!("pk-dir-{}", e.name)).on_press(move || nav(w, into.clone())));
                    continue;
                }
                let archive = is_archive_name(&e.name);
                let on = !(follow && archive) && ticked.contains(&e.path);
                let path = e.path.clone();
                let tick = move || {
                    let mut t = pk_ticked.get_untracked();
                    match t.iter().position(|p| *p == path) {
                        Some(i) => {
                            t.remove(i);
                        }
                        None => t.push(path.clone()),
                    }
                    pk_ticked.set(t);
                };
                let sub = match (archive, follow) {
                    (true, true) => "An archive: it opens in a Static Log Space only".to_string(),
                    (true, false) if holds_many(&e.name) => "An archive: opens its files, or open it to pick some".to_string(),
                    (true, false) => "An archive: opens its file".to_string(),
                    _ => String::new(),
                };
                let file = file_row(w, if archive { Lucide::FileArchive } else { Lucide::File }, e.name.clone(), sub, e.size, on, !(follow && archive), format!("pk-file-{}", e.name), tick);
                if !(archive && holds_many(&e.name)) || follow {
                    // The chevron's slot, empty: sizes line up with an archive's (ticket 20).
                    v = v.child(view().flex_row().items_center().child(file.flex_1()).child(trail()));
                    continue;
                }
                // An Archive of several files: › lists them, to tick one by one.
                let opened = zips.iter().find(|(p, _)| *p == e.path).map(|(_, r)| r.clone());
                let (zp, is_open) = (e.path.clone(), opened.is_some());
                v = v.child(
                    view().flex_row().items_center().child(file.flex_1()).child(
                        pressable()
                            .w(px(TRAIL_W))
                            .h(px(size::FIELD_H))
                            .items_center()
                            .justify_center()
                            .label(if is_open { "Close the archive" } else { "Pick files inside" })
                            .test_id(&format!("pk-zip-{}", e.name))
                            .on_press(move || {
                                let mut z = o.zips.get_untracked();
                                if let Some(i) = z.iter().position(|(p, _)| *p == zp) {
                                    let _ = z.remove(i);
                                    o.zips.set(z);
                                    return;
                                }
                                z.push((zp.clone(), None));
                                o.zips.set(z);
                                let match_path = zp.clone();
                                w.root.run(|| {
                                    spawn(async move {
                                        let p = match_path.clone();
                                        let res = blocking(move || crate::archives::entries(&p))
                                            .await
                                            .unwrap_or_else(|e| Err(e.to_string()));
                                        o.zips.update(|z| {
                                            if let Some(slot) = z.iter_mut().find(|(p, r)| *p == match_path && r.is_none()) {
                                                slot.1 = Some(res);
                                            }
                                        });
                                    });
                                });
                            })
                            .child(icon(if is_open { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_SM).text_color(theme().hint())),
                    ),
                );
                match opened {
                    None => {}
                    Some(None) => v = v.child(view().pl(px(ENTRY_NOTE_INDENT)).py_1().child(ui(format!("Reading {}…", e.name)).text_xs().text_color(theme().faint()))),
                    Some(Some(Err(err))) => v = v.child(view().pl(px(ENTRY_NOTE_INDENT)).py_1().child(ui(format!("Can't read {}: {err}", e.name)).text_xs().text_color(theme().destructive))),
                    Some(Some(Ok(inside))) => {
                        for (entry, size) in inside {
                            let on = picked.iter().any(|(a, x)| *a == e.path && *x == entry);
                            let (a, x) = (e.path.clone(), entry.clone());
                            let tick = move || {
                                let mut t = o.entries.get_untracked();
                                match t.iter().position(|(p, n)| *p == a && *n == x) {
                                    Some(i) => {
                                        t.remove(i);
                                    }
                                    None => t.push((a.clone(), x.clone())),
                                }
                                o.entries.set(t);
                            };
                            v = v.child(view().flex_row().items_center().pl_5().child(file_row(w, Lucide::File, entry.clone(), String::new(), size, on, true, format!("pk-entry-{entry}"), tick).flex_1()).child(trail()));
                        }
                    }
                }
            }
            v
        }
    }
}

// ----- the start: Recent, Devices, this Mac --------------------------------------

/// One click in Recent: the files open again, the way they were opened.
pub fn reopen(w: Ws, r: Recent) {
    w.close_picker();
    match (&r.device, r.verb) {
        (None, Verb::Follow) => {
            crate::live::follow_local(w, r.paths.clone(), None, Some(r.name.clone()), Vec::new());
            keep_recent(w, Recent { at: picker::now(), ..r });
        }
        (None, _) => w.open_new_space(r.paths, None, Vec::new()),
        (Some(_), _) => crate::live::picker::reopen(w, r),
    }
}

/// ⋯ on a Recent row: the picker shows it, to change before opening.
pub fn change_first(w: Ws, r: Recent) {
    let o = w.pk.opt;
    o.adv.set(true);
    match &r.device {
        None => {
            let dir = r.paths.first().and_then(|p| p.parent()).map(picker::tilde).unwrap_or_else(|| "~/".into());
            nav(w, format!("{}/", dir.trim_end_matches('/')));
            w.pk.ticked.set(r.paths.clone());
            o.follow_local.set(r.verb == Verb::Follow);
        }
        Some(d) => {
            o.copy.set(r.verb == Verb::Copy);
            match &r.glob {
                Some(g) => {
                    nav(w, format!("{d}:{g}"));
                    w.live.pk.ticks.set(Vec::new());
                }
                None => {
                    let first = r.paths.first().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    nav(w, format!("{d}:{}", crate::device::dir_of(&first)));
                    w.live.pk.ticks.set(r.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect());
                }
            }
        }
    }
}

fn start_list(w: Ws) -> View {
    let Ws { recent, .. } = w;
    let pk_field = w.pk.field;
    let o = w.pk.opt;
    let mut v = view().py_1();
    // This computer's section: the Open / Follow switch (which "Browse this Mac…" obeys
    // too), the Terminal, "Follow a browser…" and the system's open dialog.
    let this_part = move || -> View {
        let follow = o.follow_local.get();
        let switch = seg(vec![
            ("Open as they are".into(), !follow, "pk-start-open".into(), Rc::new(move || o.follow_local.set(false)) as Rc<dyn Fn()>),
            ("Follow as they grow".into(), follow, "pk-start-follow".into(), Rc::new(move || o.follow_local.set(true))),
        ]);
        view()
            .child(head(crate::os_words::this_computer_here().into()))
            .child(view().px_3p5().py_1().child(switch))
            .child(row(Lucide::Terminal, theme().hint(), "Terminal…".into(), "a shell in a new Log Space: what its commands print is the log".into(), String::new()).test_id("pk-terminal").on_press(move || {
                w.close_picker();
                crate::live::terminal::make(w);
            }))
            .child(row(Lucide::Globe, theme().hint(), "Follow a browser…".into(), "the console of a web app in Chrome or Edge".into(), String::new()).test_id("pk-follow-browser").on_press(move || crate::follow_browser::open_dialog(w)))
            .child(row(Lucide::Monitor, theme().hint(), crate::os_words::browse_label_here(), "the system's open dialog".into(), String::new()).test_id("pk-browse").on_press(move || w.browse_mac()))
    };
    let rec = recent.get();
    if !rec.is_empty() {
        v = v.child(head("Recent — one click opens it again".into()));
        let now = picker::now();
        for (i, r) in rec.into_iter().enumerate() {
            let glyph = match (&r.device, &r.glob, r.paths.len()) {
                (_, Some(_), _) => Lucide::Asterisk,
                (Some(_), None, _) => Lucide::Server,
                (None, None, 1) => if is_archive_name(&r.paths[0].to_string_lossy()) { Lucide::FileArchive } else { Lucide::File },
                _ => Lucide::Archive,
            };
            let name = match (r.glob_name(), r.paths.as_slice()) {
                (Some(g), _) => g.to_string(),
                (None, [one]) => one.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| r.name.clone()),
                _ => r.name.clone(),
            };
            let (r1, r2) = (r.clone(), r.clone());
            v = v.child(
                view()
                    .flex_row()
                    .items_center()
                    .child(row(glyph, theme().hint(), name, r.place(), picker::ago(r.at, now)).flex_1().test_id(&format!("recent-{i}")).on_press(move || reopen(w, r1.clone())))
                    .child(
                        pressable()
                            .w(px(RECENT_EDIT_W))
                            .h(px(size::FIELD_H))
                            .items_center()
                            .justify_center()
                            .label("Change before opening")
                            .test_id(&format!("recent-edit-{i}"))
                            .on_press(move || change_first(w, r2.clone()))
                            .child(more_dots(size::ICON).text_color(theme().hint())),
                    )
                    .child(view().w(px(RECENT_VERB_W)).pr_3p5().items_end().child(ui(format!("{} ⏎", r.verb.label())).text_xs().text_color(theme().faint()))),
            );
        }
    }
    // Devices: a press types `name:` to browse it; Quick Connect for a host that is not one.
    let devs = w.dev.list.get();
    v = v.child(head("Devices — pick one to browse it".into()));
    let all = o.more_devs.get();
    let n = devs.len();
    for d in devs.into_iter().take(if all { usize::MAX } else { 4 }) {
        let typed = format!("{}:", d.name);
        v = v.child(row(Lucide::Server, theme().hint(), d.name.clone(), d.full(), String::new()).test_id(&format!("pk-dev-{}", d.name)).on_press(move || nav(w, typed.clone())));
    }
    if !all && n > 4 {
        v = v.child(row(Lucide::Server, theme().ghost(), format!("+{} more", n - 4), String::new(), String::new()).test_id("pk-dev-more").on_press(move || o.more_devs.set(true)));
    }
    v = v.child(row(Lucide::Plus, theme().hint(), "Quick Connect…".into(), "a server that is no Device yet".into(), crate::palette_ui::key_label("mod+shift+o")).test_id("pk-quick").on_press(move || {
        o.quick.set(true);
        pk_field.focus();
    }));
    v.child(this_part()).child(crate::live::android::part(w))
}

// ----- Back: where the picker was before ------------------------------------------

/// Goes to `q` (a folder, a Device, ...), so that Back comes here again.
pub fn nav(w: Ws, q: impl Into<String>) {
    let q = q.into();
    let cur = w.pk.q.get_untracked();
    if cur != q {
        w.pk.opt.back.update(|b| b.push(cur));
    }
    w.pk.opt.pop.set(None);
    w.pk.q.set(q);
}

/// The folder above the one listed, for Up: of this Mac up to `~/` or `/`,
/// of a Device up to `/`; with a pattern or a file typed, above the folder
/// it is in. None for anything else (a server, a command).
pub fn up_of(w: Ws, q: &str) -> Option<String> {
    let q = q.trim();
    if q.is_empty() || is_quick(w, q) {
        return None;
    }
    if !picker::is_local(q) {
        return crate::live::picker::up_of(w, q);
    }
    // The folder listed: the one typed, or the one a pattern or a file is in.
    let p = if q.ends_with('/') { picker::expand(q) } else { picker::split_query(q).0 };
    if picker::tilde(&p).trim_end_matches('/') == "~" {
        return None;
    }
    let parent = p.parent()?;
    Some(format!("{}/", picker::tilde(parent).trim_end_matches('/')))
}

/// The name of the folder `up` (`~/a/b/` → `b`, `web:/var/` → `var`, `/` → `/`).
fn up_name(up: &str) -> String {
    let t = up.trim_end_matches('/');
    match t.rsplit(['/', ':']).next() {
        _ if t.is_empty() || t.ends_with(':') => "/".to_string(),
        Some("") => t.to_string(),
        Some(last) => last.to_string(),
        None => t.to_string(),
    }
}

/// The `..` row on top of a folder's list: up to the folder holding it,
/// named on the right. None at `~/` or `/`, or when no folder is listed.
pub fn up_row(w: Ws) -> Option<View> {
    let up = untracked(|| up_of(w, &w.pk.q.get_untracked()))?;
    Some(row(Lucide::ArrowUp, theme().faint(), "..".into(), String::new(), up_name(&up)).label("Up to the folder holding this one").test_id("pk-up").on_press(move || go_up(w)))
}

/// Up (⌘↑, the `..` row): to the folder holding the one listed. Back comes here again.
pub fn go_up(w: Ws) {
    let q = w.pk.q.get_untracked();
    if let Some(up) = untracked(|| up_of(w, &q)) {
        nav(w, up);
        w.pk.field.focus();
    }
}

/// Back: where the picker was before the last step, else its start list.
pub fn go_back(w: Ws) {
    // Quick Connect with nothing typed: back to the start list.
    if w.pk.opt.quick.get_untracked() && w.pk.q.get_untracked().trim().is_empty() {
        w.pk.opt.quick.set(false);
        w.pk.field.focus();
        return;
    }
    let mut b = w.pk.opt.back.get_untracked();
    let prev = b.pop().unwrap_or_default();
    w.pk.opt.back.set(b);
    w.pk.opt.pop.set(None);
    w.pk.q.set(prev);
    w.pk.field.focus();
}

// ----- Quick Connect: a server that is no Device yet ------------------------------

/// `ops@10.0.9.14:/var/log/` -> (`ops@10.0.9.14`, its host, its port, `/var/log/`).
fn quick_parts(q: &str) -> (String, String, u16, String) {
    let q = q.trim();
    match log_core::remote::quick::parse(q).or_else(|_| log_core::remote::quick::parse(&format!("{q}:/"))) {
        Ok(t) => (format!("{}{}", t.user.map(|u| format!("{u}@")).unwrap_or_default(), t.host), t.host.clone(), t.port.unwrap_or(22), if t.path.is_empty() { "/".into() } else { t.path }),
        Err(_) => (q.to_string(), q.to_string(), 22, "/".into()),
    }
}

/// Quick Connect in the list: the server typed (or how to type one), the
/// saved Devices on its host, then how to sign in and through which Jump
/// Server. A password or a new host key is asked here once it connects.
fn quick_list(w: Ws, q: &str) -> View {
    let o = w.pk.opt;
    let mut v = view().py_1().child(head("Quick Connect".into()));
    if !is_quick(w, q) {
        // The "Connect to" row keeps its place while the server is typed (ticket 20).
        v = v.child(row(Lucide::Server, theme().ghost(), "Connect to user@host".into(), String::new(), String::new()).test_id("pk-quick-go-off"));
    } else {
        let (who, host, port, _) = quick_parts(q);
        let typed = q.trim().to_string();
        v = v.child(
            row(Lucide::Server, theme().hint(), format!("Connect to {who}"), String::new(), format!("port {port}"))
                .bg(theme().selected())
                .test_id("pk-quick-go")
                .on_press(move || quick_go(w, &typed)),
        );
        // A saved Device on the same host: maybe that one was meant.
        for d in w.dev.list.get().into_iter().filter(|d| d.host == host) {
            let n = d.name.clone();
            v = v.child(row(Lucide::Server, theme().hint(), d.full(), format!("saved as {}", d.name), String::new()).test_id(&format!("pk-mean-{n}")).on_press(move || {
                o.quick.set(false);
                nav(w, format!("{n}:"));
            }));
        }
    }
    let sign = o.sign_in.get();
    let ways = [(SignIn::Agent, "ssh-agent", "pk-sign-agent"), (SignIn::Key, "Key file", "pk-sign-key"), (SignIn::Password, "Password", "pk-sign-password")];
    let sign_seg = seg(ways.iter().map(|&(s, l, id)| (l.to_string(), sign == s, id.to_string(), Rc::new(move || o.sign_in.set(s)) as Rc<dyn Fn()>)).collect());
    let jump = o.jump.get();
    let mut jumps = vec![("Directly".to_string(), jump.is_none(), "pk-through-none".to_string(), Rc::new(move || o.jump.set(None)) as Rc<dyn Fn()>)];
    for d in w.dev.list.get().into_iter().filter(|d| d.kind == crate::device::Kind::Ssh).take(4) {
        let n = d.name.clone();
        jumps.push((format!("via {}", d.name), jump.as_deref() == Some(d.name.as_str()), format!("pk-through-{}", d.name), Rc::new(move || o.jump.set(Some(n.clone())))));
    }
    v.child(
        view()
            .px_3p5()
            .pt_1p5()
            .gap_2()
            .test_id("pk-quick-how")
            .child(orow("Sign in", sign_seg))
            .child(orow("Through", seg(jumps))),
    )
}

/// Saves the server as a Device and lists it here, in the picker: its
/// files are ticked and followed like any Device's; Back returns.
fn quick_go(w: Ws, typed: &str) {
    let (s, j) = (w.pk.opt.sign_in.get_untracked(), w.pk.opt.jump.get_untracked());
    match crate::devices::quick_save(w, typed, s, j) {
        Ok((name, path)) => {
            // In place of what was typed (it names a Device now): Back goes to before it.
            w.pk.opt.pop.set(None);
            w.pk.opt.quick.set(false);
            w.pk.q.set(format!("{name}:{}", path.unwrap_or_default()));
            w.pk.field.focus();
        }
        Err(e) => w.say(e),
    }
}

fn quick_foot(w: Ws) -> View {
    let o = w.pk.opt;
    let q = w.pk.q.get();
    if !is_quick(w, &q) {
        return foot(sentence(Vec::new()), vec![go_button("Connect", "pk-connect", false, || {})]);
    }
    let (who, _, _, path) = quick_parts(&q);
    let sign = o.sign_in.get();
    let jump = o.jump.get();
    let auth_text = match sign {
        SignIn::Agent => "ssh-agent",
        SignIn::Key => "a key file",
        SignIn::Password => "a password",
    };
    let jump_text = jump.as_ref().map(|j| format!("through {j}")).unwrap_or_else(|| "directly".into());
    let auth = vec![
        opt("ssh-agent", "the keys the agent holds", sign == SignIn::Agent, "pk-auth-agent", move || o.sign_in.set(SignIn::Agent)),
        opt("a key file", "~/.ssh/id_ed25519, or set it in Settings", sign == SignIn::Key, "pk-auth-key", move || o.sign_in.set(SignIn::Key)),
        opt("a password", "asked when it connects", sign == SignIn::Password, "pk-auth-password", move || o.sign_in.set(SignIn::Password)),
    ];
    let mut jumps = vec![opt("directly", "no Jump Server", jump.is_none(), "pk-jump-none", move || o.jump.set(None))];
    for d in w.dev.list.get().into_iter().filter(|d| d.kind == crate::device::Kind::Ssh) {
        let n = d.name.clone();
        jumps.push(opt(format!("through {}", d.name), "Jump Server", jump.as_deref() == Some(d.name.as_str()), format!("pk-jump-{}", d.name), move || o.jump.set(Some(n.clone()))));
    }
    let parts = vec![word("Sign in to"), view().child(mono(who).text_xs().text_color(theme().foreground)), word("with"), tok(w, auth_text, "auth", "pk-auth", "pk-auth-menu", auth), word(","), tok(w, jump_text, "jump", "pk-jump", "pk-jump-menu", jumps), word(", then list"), view().child(mono(path).text_xs().text_color(theme().foreground))];
    foot(sentence(parts), vec![go_button("Connect", "pk-connect", true, move || quick_go(w, &q))])
}

// ----- the picker ------------------------------------------------------------------

pub fn picker_overlay(w: Ws) -> impl IntoElement {
    let o = w.pk.opt;
    let pk_open = w.pk.open;
    let close_picker = move || w.close_picker();
    when(move || pk_open.get(), move || {
        // ⌘. shows or hides Options, in the field too.
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("mod+.", always, move |_| {
            o.adv.set(!o.adv.get_untracked());
            o.pop.set(None);
        });
        // ⌘↑: up a folder, as the `..` row.
        on_key_with("mod+up", always, move |_| go_up(w));
        view()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .items_center()
            .pt(px(DIALOG_TOP))
            .test_id("picker-overlay")
            .child(view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).bg(theme().backdrop_strong()).test_id("picker-backdrop").on_press(move || {
                close_picker();
            }))
            .child(picker_dialog(w))
    })
}

/// The picker's box: the field bar, the list, Options and the sentence.
fn picker_dialog(w: Ws) -> View {
    view()
        .w(px(DIALOG_W))
        // A fixed height: the list takes what the input, Options and the
        // sentence leave, and a choice's menu over it stays inside.
        .h(px(DIALOG_H))
        .rounded(theme().radius) // the Theme's `radius` (0.625rem: the dialogs' corners)
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .overflow_hidden()
        .relative()
        .label("Open")
        .test_id("picker")
        .on_press(|| {})
        .child(field_bar(w))
        .child(scroll().flex_1().min_h(px(0.0)).child(picker_list(w)))
        .child(options_panel(w))
        .child(picker_foot(w))
}

/// Back, the field, and how many are ticked.
fn field_bar(w: Ws) -> View {
    let (pk_q, pk_ticked, o) = (w.pk.q, w.pk.ticked, w.pk.opt);
    view()
        .h(px(FIELD_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2p5()
        .px_3p5()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        // Back: up a folder, else to where the picker was before; it names where.
        // Always there, off on the start list, so the field never moves (ticket 20).
        .child(dynamic(move || {
            let can = !pk_q.get().trim().is_empty() || o.quick.get();
            let b = view()
                .h(px(size::SMALL_BAR_H))
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1()
                .pl_1p5()
                .pr(px(TIGHT_PAD))
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .label("Back")
                .child(icon(Lucide::ArrowLeft, size::ICON).text_color(theme().fg_2()))
                .child(ui("Back").text_xs().text_color(theme().fg_2()));
            if can {
                b.cursor_pointer().hover_bg().test_id("pk-back").on_press(move || go_back(w))
            } else {
                b.opacity(alpha::DISABLED).test_id("pk-back-off")
            }
        }))
        // The field: framed, and its frame turns accent while typed in.
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h(px(size::FIELD_H))
                .flex_row()
                .items_center()
                .px_2p5()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .focus_within(|s| s.border_color(theme().primary))
                .child(path_field(w)),
        )
        .child(view().w(px(TICKED_W)).h(px(size::BTN_SM)).flex_none().items_end().justify_center().test_id("pk-ticked").child(ui(move || {
            let q = pk_q.get();
            let n = if picker::is_local(q.trim()) { pk_ticked.with(|t| t.len()) + o.entries.with(|e| e.len()) } else { w.live.pk.ticks.with(|t| t.len()) };
            SharedString::from(if is_quick(w, &q) {
                "new server".to_string()
            } else if n > 0 {
                format!("{n} ticked")
            } else {
                String::new()
            })
        })
        .text_xs()
        .text_color(theme().faint())))
}

/// The field: a path, a glob, a Device's path, or user@host.
fn path_field(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    input()
        .flex_1()
        .font_family(crate::kit::mono_family())
        .text_sm()
        // Quick Connect: what to type, in place of a line saying it.
        .placeholder(move || if o.quick.get() { "user@host[:port][:/path]".to_string() } else { "Open a file, folder, *.log or user@host:/path".to_string() })
        .label("Path or user@host:/path")
        .value(pk_q)
        .on_change(move |s: &str| {
            pk_q.set(s.to_string());
            o.pop.set(None);
        })
        .on_submit(move |q: &str| {
            if is_quick(w, q) {
                quick_go(w, q);
            } else if !o.quick.get_untracked() {
                w.pk_go()
            }
        })
        .element_ref(&w.pk.field)
        .test_id("pk-input")
}

/// The list for what is typed: the start, Quick Connect, a Device's or this Mac's files.
fn picker_list(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    dynamic(move || {
        let q = pk_q.get();
        if q.trim().is_empty() && !o.quick.get() {
            return start_list(w);
        }
        // While Quick Connect is on, its list stays as the server is typed (ticket 20).
        if o.quick.get() || is_quick(w, &q) {
            return quick_list(w, &q);
        }
        // A Device: its folders over SFTP (`live::picker`).
        if !w.pk_local() {
            return view().py_1().child(crate::live::picker::body(w));
        }
        local_list(w)
    })
}

/// Options: the sentence's choices laid out, and the rarer ones. Built
/// again only when what is typed changes kind, so its fields keep the caret.
fn options_panel(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    let mode = computed(move || {
        let q = pk_q.get();
        if q.trim().is_empty() || o.quick.get() || is_quick(w, &q) {
            0u8
        } else if picker::is_local(q.trim()) {
            1
        } else {
            2
        }
    });
    let has_files = computed(move || !local_targets(w).is_empty() || (!o.follow_local.get() && !o.entries.with(|e| e.is_empty())));
    dynamic(move || {
        let m = mode.get();
        if !o.adv.get() || m == 0 || (m == 1 && !has_files.get()) {
            return view();
        }
        let inner = untracked(|| if m == 1 { local_options(w) } else { crate::live::picker::options(w) });
        view().flex_none().px_3p5().py_2p5().border_t(px(1.0)).border_color(theme().line_soft()).test_id("pk-options-panel").child(inner)
    })
}

/// The sentence of what Enter does, for what is typed.
fn picker_foot(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    // What the foot reads of the open Log Spaces, as memos: a Live batch writes
    // `w.spaces`, and the sentence only changes when these results do.
    let now = into_now(w);
    let can = computed(move || local_can(w));
    dynamic(move || {
        let q = pk_q.get();
        if q.trim().is_empty() {
            // The start list keeps the foot too: typing never takes 48 pt from the list (ticket 20).
            if o.quick.get() { quick_foot(w) } else { foot(sentence(Vec::new()), Vec::new()) }
        } else if o.quick.get() || is_quick(w, &q) {
            quick_foot(w)
        } else if w.pk_local() {
            local_foot(w, now, can)
        } else {
            crate::live::picker::footer(w)
        }
    })
}
