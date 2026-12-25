//! Files of this computer: the list, a row, and Open or Follow.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::files::paths::{Recent, Verb};
use log_core::files::names::{numbered, space_name};
use crate::files::picker::{Choice, Pick};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;
use crate::live::open_picker::IntoNow;
use crate::live::open_picker::into_now;
use crate::live::open_picker::keep_recent;
use crate::live::open_picker::local_into;
use crate::live::open_picker::local_named;
use crate::live::open_picker::local_targets;
use crate::live::open_picker::names_panel;
use crate::live::open_picker::up_row;
use crate::files::picker::{ENTRY_NOTE_INDENT, Opt, ROW_NAME_MAX_W, TRAIL_W, foot, go_button, nav, opt, opt_off, options_button, orow, name_tok, name_word, sentence, tok, word};

// ----- this Mac ---------------------------------------------------------------

/// A Log Space's name in the Options' Into segments, which do not cut their own.
pub(crate) const INTO_SEG_CHARS: usize = 20;

/// The most entries of one folder the list draws.
pub(crate) const LIST_ROWS_MAX: usize = 200;

/// The name of what Open or Follow reads now, for the sentence.
fn local_what(w: Ws, targets: &[PathBuf], entries: &[(PathBuf, String)]) -> String {
    let n = targets.len() + entries.len();
    let ticked = !w.pk.ticked().get().is_empty() || !entries.is_empty();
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
    let follow = w.pk.opt().follow_local().get();
    match now.id.get().and_then(|id| now.rows.with(|r| r.iter().find(|x| x.id == id).map(|x| x.name.clone()))) {
        Some(n) => n,
        None if follow => "a new Live Log Space".into(),
        None => "a new Static Log Space".into(),
    }
}

/// The open Log Spaces the files of this Mac could go into, the others dimmed with why.
fn local_into_opts(w: Ws, now: IntoNow) -> Vec<Opt> {
    let follow = w.pk.opt().follow_local().get();
    let into = now.id.get();
        let mut v = vec![opt(if follow { "a new Live Log Space" } else { "a new Static Log Space" }, "", into.is_none(), "pk-into-new", move || w.pk.apply(Pick::Into(None)))];
    for r in now.rows.get() {
        let id = r.id;
        if r.ok {
            v.push(opt(r.name, r.hint, into == Some(id), format!("pk-into-{id}"), move || w.pk.apply(Pick::Into(Some(id)))));
        } else {
            v.push(opt_off(r.name, r.hint, format!("pk-into-off-{id}")));
        }
    }
    v
}

/// Whether Open / Follow can go: something to open, and no name taken. A
/// memo's body (see `picker_foot`): the names read `w.spaces`.
pub(crate) fn local_can(w: Ws) -> bool {
    let o = w.pk.opt();
    let targets = local_targets(w);
    let has_entries = !o.follow_local().get() && o.entries().with(|e| !e.is_empty());
    (!targets.is_empty() || has_entries) && w.pk.names().chosen(w, &local_named(w)).is_some()
}

pub(crate) fn local_foot(w: Ws, now: IntoNow, can: Memo<bool>) -> View {
    let o = w.pk.opt();
    let follow = o.follow_local().get();
    let targets = local_targets(w);
    let entries = if follow { Vec::new() } else { o.entries().get() };
    let what = local_what(w, &targets, &entries);
    let can = can.get();
    // Nothing to open yet: no sentence and no Options, only the list.
    let lhow = vec![
        opt("Open", "as they are · Static", !follow, "pk-lhow-open", move || o.apply(Choice::FollowLocal(false))),
        opt("Follow", "as they grow · Live", follow, "pk-lhow-follow", move || o.apply(Choice::FollowLocal(true))),
    ];
    let parts = if what.is_empty() { Vec::new() } else { vec![tok(w, if follow { "Follow" } else { "Open" }, "lhow", "pk-lhow", "pk-lhow-menu", lhow), name_word(what.clone()), word("in"), name_tok(w, local_into_text(w, now), "into", "pk-into", "pk-into-menu", local_into_opts(w, now))] };
    foot(
        sentence(parts),
        if what.is_empty() { vec![go_button(if follow { "Follow" } else { "Open" }, "pk-open", false, || {})] } else { vec![options_button(w), go_button(if follow { "Follow" } else { "Open" }, "pk-open", can, move || go_local(w))] },
    )
}

pub(crate) fn local_options(w: Ws) -> View {
    let o = w.pk.opt();
    let now = into_now(w);
    let read = segments("Read", vec![segment(false, "As they are (Static)", "pk-read-static"), segment(true, "Follow as they grow (Live)", "pk-read-live")])
        .size(SegSize::Small)
        .value(move || o.follow_local().get())
        .on_change(move |v| o.apply(Choice::FollowLocal(v)));
    let into = dynamic(move || {
        let mut items = vec![segment(None, "New Log Space", "pk-into-seg-new")];
        items.extend(now.rows.get().into_iter().filter(|r| r.ok).take(3).map(|r| segment(Some(r.id), cut_middle(&r.name, INTO_SEG_CHARS), format!("pk-into-seg-{}", r.id))));
        segments("Into", items).size(SegSize::Small).value(move || now.id.get()).on_change(move |id| w.pk.apply(Pick::Into(id)))
    });
    view().gap_1p5().child(orow("Read", read)).child(orow("Into", into)).child(names_panel(w, now))
}

/// Opens `paths` into the Static Log Space `into`, or as a new one (the
/// Static Log Space of exactly these files, if there is one). Also what
/// "Workspace: Open Files…" with `paths` does (`space_group::open_files`).
pub(crate) fn open_local(w: Ws, paths: Vec<PathBuf>, into: Option<u64>, name: Option<String>, names: Vec<String>) {
    match into {
        Some(_) => crate::spaces::open::open_space_as(w, paths, into, name, names),
        None => crate::spaces::open::open_new_space(w, paths, name, names),
    }
}

/// Open or Follow, for files of this Mac.
pub fn go_local(w: Ws) {
    let o = w.pk.opt();
    let follow = o.follow_local().get_untracked();
    let paths = local_targets(w);
    let entries = if follow { Vec::new() } else { o.entries().get_untracked() };
    if paths.is_empty() && entries.is_empty() {
        return;
    }
    let into = local_into(w);
    // The names in the Options' fields; Open is off while one is taken.
    let Some((name, mut names)) = w.pk.names().chosen(w, &untracked(|| local_named(w))) else { return };
    let entry_names = names.split_off(paths.len().min(names.len()));
    crate::files::picker::actions::close_picker(w);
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
    let name = name.or_else(|| only.map(|a| numbered(&log_core::files::archives::space_name(&a), &crate::spaces::show::names_taken(w))));
    // Files inside Archives: only those are unpacked (beside their Archive,
    // into its folder), then they open with the rest.
    let label = name.clone().unwrap_or_else(|| "archive".to_string());
    crate::spaces::set_load_pct(w, Some(0));
    w.root.run(|| {
        spawn(async move {
            let progress = log_core::files::archives::Progress::new();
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
                let mut got = log_core::files::archives::Opened::default();
                for (a, wanted, these) in by_archive {
                    let more = log_core::files::archives::unpack_entries(&a, &wanted, &these, &unpacking)?;
                    got.paths.extend(more.paths);
                    got.names.extend(more.names);
                    got.reports.extend(more.reports);
                }
                Ok::<_, String>(got)
            });
            let r = crate::spaces::open::unpacking(w, &progress, true, None, &label, job).await.unwrap_or_else(|e| Err(e.to_string()));
            crate::spaces::set_status(w, String::new());
            match r {
                Ok(log_core::files::archives::Opened { paths: more, names: more_names, reports }) => {
                    let (mut all, mut all_names) = (paths, names);
                    all.extend(more);
                    all_names.extend(more_names);
                    // The read that follows says where they were unpacked.
                    log_core::files::archives::note_unpacked(reports);
                    open_local(w, all, into, name, all_names);
                    let _ = log_core::files::archives::take_noted();
                }
                Err(e) => {
                    crate::spaces::set_load_pct(w, None);
                    w.say(format!("Could not open: {e}"));
                }
            }
        })
    });
}

/// A row of the list: icon, name, a muted part after it, meta on the right.
pub(crate) fn row(list: ListRow, glyph: nsh_icon::Icon, glyph_c: AdaptiveColor, name: String, sub: String, meta: String) -> View {
    list.size(RowSize::Large)
        .face()
        .child(icon(glyph, size::ICON).text_color(glyph_c))
        .child(mono(name).max_w(px(ROW_NAME_MAX_W)).truncate().text_xs().text_color(theme().foreground))
        .child(mono(sub).flex_1().truncate().text_xs().text_color(theme().faint()))
        .child(mono(meta).text_xs().text_color(theme().faint()))
}

/// A heading of the list (the folder listed, Recent, Devices).
pub fn head(t: String) -> View {
    view().h(px(size::text_h(size::ROW_H))).flex_none().justify_end().pb_1().px_3p5().child(cap(t))
}

/// The last line of a folder cut at [`LIST_ROWS_MAX`]: how many entries it does not draw, and `how` to reach them.
pub(crate) fn more_line(more: usize, how: &str) -> View {
    view().px_3p5().py_2().child(note(format!("{more} more here: {how}."), NoteTone::Hint))
}

/// A file of this Mac in the list: ticked by a press; off (dimmed) when it cannot be followed.
/// A file of the list: tick, glyph, name, size; no tag. `tip`, when not
/// empty, says what is special about it (an archive) on hover.
fn file_row(w: Ws, glyph: nsh_icon::Icon, name: String, tip: String, size: u64, on: bool, ok: bool, id: String, press: impl Fn() + 'static) -> View {
    let content = view()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_1()
        .min_w(px(0.0))
        .child(icon(glyph, size::ICON).text_color(theme().hint()))
        .child(mono(name.clone()).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground))
        .child(mono(log_core::units::format_bytes(size)).flex_none().text_xs().text_color(theme().faint()));
    // A file that cannot be followed is not ticked by a press: its box is the plain look, nothing to focus.
    let r = if ok {
        checkbox(format!("Tick {name}"), &id).checked(on).label(content).row(RowSize::Large).tinted().on_change(move |_| press())
    } else {
        list_row(&id).size(RowSize::Large).inert().dimmed(true).face().child(tick_box(on, size::ICON, theme().primary, Lucide::Check)).child(content)
    };
    let _ = w;
    if tip.is_empty() { r } else { r.tooltip(crate::kit::overlay::tip(tip)) }
}

/// The empty end of a file row with no chevron: as wide as an archive's.
fn trail() -> View {
    view().w(px(TRAIL_W)).flex_none()
}

pub(crate) fn local_list(w: Ws) -> View {
    let pk_ticked = w.pk.ticked();
    let o = w.pk.opt();
    let mut v = view().py_1();
    match crate::files::picker::actions::pk_listing(w) {
        Err(e) => v.child(view().p_3p5().child(note(format!("Can't read this folder: {e}"), NoteTone::Error))),
        Ok((dir, pat, entries)) => {
            let follow = o.follow_local().get();
            // The folder listed, and the pattern that filters it: always, with
            // the `..` row, so typing a pattern moves no row (ticket 20).
            v = v.child(head(if pat.is_empty() { picker::tilde(&dir) } else { format!("{} · {pat}", picker::tilde(&dir)) }));
            if let Some(up) = up_row(w) {
                v = v.child(up);
            }
            if entries.is_empty() {
                v = v.child(view().px_3p5().py_2().child(note("Nothing here matches.", NoteTone::Hint)));
            }
            let ticked = pk_ticked.get();
            let zips = o.zips().get();
            let picked = o.entries().get();
            // A folder of thousands is not drawn whole: every keystroke of a path
            // through it would build every row and stall the window. What is past
            // the cap is one pattern away, and a glob still opens all of it.
            let more = entries.len().saturating_sub(LIST_ROWS_MAX);
            for e in entries.into_iter().take(LIST_ROWS_MAX) {
                if e.is_dir {
                    let into = format!("{}/", picker::tilde(&e.path).trim_end_matches('/'));
                    v = v.child(row(list_row(format!("pk-dir-{}", e.name)), Lucide::Folder, theme().hint(), format!("{}/", e.name), String::new(), String::new()).on_press(move || nav(w, into.clone())));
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
                    w.pk.apply(Pick::Ticked(t));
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
                        view().w(px(TRAIL_W)).h(px(size::text_h(size::FIELD_H))).flex_none().items_center().justify_center().child(
                            ibtn(if is_open { Lucide::ChevronDown } else { Lucide::ChevronRight }, if is_open { "Close the archive" } else { "Pick files inside" }, format!("pk-zip-{}", e.name))
                                .icon_size(size::ICON_SM)
                                .icon_color(theme().hint())
                                .in_row()
                                .no_tip()
                            .on_press(move || {
                                let mut z = o.zips().get_untracked();
                                if let Some(i) = z.iter().position(|(p, _)| *p == zp) {
                                    let _ = z.remove(i);
                                    o.apply(Choice::Zips(z));
                                    return;
                                }
                                z.push((zp.clone(), None));
                                o.apply(Choice::Zips(z));
                                let match_path = zp.clone();
                                w.root.run(|| {
                                    spawn(async move {
                                        let p = match_path.clone();
                                        let res = blocking(move || log_core::files::archives::entries(&p))
                                            .await
                                            .unwrap_or_else(|e| Err(e.to_string()));
                                        o.set_zip_entries(&match_path, res);
                                    });
                                });
                            }),
                        ),
                    ),
                );
                match opened {
                    None => {}
                    Some(None) => v = v.child(view().pl(px(ENTRY_NOTE_INDENT)).py_1().child(note_line(format!("Reading {}…", e.name), NoteTone::Hint))),
                    Some(Some(Err(err))) => v = v.child(view().pl(px(ENTRY_NOTE_INDENT)).py_1().child(note_line(format!("Can't read {}: {err}", e.name), NoteTone::Error))),
                    Some(Some(Ok(inside))) => {
                        for (entry, size) in inside {
                            let on = picked.iter().any(|(a, x)| *a == e.path && *x == entry);
                            let (a, x) = (e.path.clone(), entry.clone());
                            let tick = move || {
                                let mut t = o.entries().get_untracked();
                                match t.iter().position(|(p, n)| *p == a && *n == x) {
                                    Some(i) => {
                                        t.remove(i);
                                    }
                                    None => t.push((a.clone(), x.clone())),
                                }
                                o.apply(Choice::Entries(t));
                            };
                            v = v.child(view().flex_row().items_center().pl_5().child(file_row(w, Lucide::File, entry.clone(), String::new(), size, on, true, format!("pk-entry-{entry}"), tick).flex_1()).child(trail()));
                        }
                    }
                }
            }
            if more > 0 {
                v = v.child(more_line(more, "type part of a name to narrow"));
            }
            v
        }
    }
}

pub fn is_archive_name(name: &str) -> bool {
    [".gz", ".zip", ".tar", ".tgz", ".zst", ".xz", ".bz2"].iter().any(|x| name.ends_with(x))
}

/// An Archive that holds several files, so they can be ticked one by one.
fn holds_many(name: &str) -> bool {
    [".zip", ".tar", ".tgz", ".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"].iter().any(|x| name.ends_with(x))
}
