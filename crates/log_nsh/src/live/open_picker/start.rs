//! The start of the picker: Recent and Devices.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::files::paths::{Recent, Verb};
use crate::files::picker::{Choice, Pick, Section};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::live::open_picker::browse_mac;
use crate::live::open_picker::head;
use crate::live::open_picker::is_archive_name;
use crate::live::open_picker::keep_recent;
use crate::live::open_picker::row;
use crate::files::picker::{RECENT_EDIT_W, RECENT_VERB_W, nav};

// ----- the start: Recent, Devices, this Mac --------------------------------------

/// Recent rows All shows before "Show all recent".
const RECENT_IN_ALL: usize = 5;

/// One click in Recent: the files open again, the way they were opened.
pub fn reopen(w: Ws, r: Recent) {
    crate::files::picker::actions::close_picker(w);
    match (&r.device, r.verb) {
        (None, Verb::Follow) => {
            crate::live::follow_local(w, r.paths.clone(), None, Some(r.name.clone()), Vec::new());
            keep_recent(w, Recent { at: picker::now(), ..r });
        }
        (None, _) => crate::spaces::open::open_new_space(w, r.paths, None, Vec::new()),
        (Some(_), _) => crate::live::picker::reopen(w, r),
    }
}

/// What a Recent row is called: its glob's name, its one file's name, else the name it was kept under.
pub fn recent_name(r: &Recent) -> String {
    match (r.glob_name(), r.paths.as_slice()) {
        (Some(g), _) => g.to_string(),
        (None, [one]) => one.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| r.name.clone()),
        _ => r.name.clone(),
    }
}

/// ⋯ on a Recent row: the picker shows it, to change before opening.
pub fn change_first(w: Ws, r: Recent) {
    let o = w.pk.opt();
    o.apply(Choice::Adv(true));
    match &r.device {
        None => {
            let dir = r.paths.first().and_then(|p| p.parent()).map(picker::tilde).unwrap_or_else(|| "~/".into());
            nav(w, format!("{}/", dir.trim_end_matches('/')));
            w.pk.apply(Pick::Ticked(r.paths.clone()));
            o.apply(Choice::FollowLocal(r.verb == Verb::Follow));
        }
        Some(d) => {
            o.apply(Choice::Copy(r.verb == Verb::Copy));
            match &r.glob {
                Some(g) => {
                    nav(w, format!("{d}:{g}"));
                    w.live.pk.ticks.set(Vec::new());
                }
                None => {
                    let first = r.paths.first().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    nav(w, format!("{d}:{}", log_core::device::dir_of(&first)));
                    w.live.pk.ticks.set(r.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect());
                }
            }
        }
    }
}

pub(crate) fn start_list(w: Ws) -> View {
    let Ws { recent, .. } = w;
    let o = w.pk.opt();
    let mut v = view().py_1();
    let section = w.pk.section().get();
    let shows = move |s: Section| section == Section::All || section == s;
    // This computer's section: the Open / Follow switch (which "Browse this Mac…" obeys
    // too), the Terminal, "Follow a browser…" and the system's open dialog.
    let this_part = move || -> View {
        let follow = o.follow_local().get();
        let switch = segments("Open or Follow", vec![segment(false, "Open as they are", "pk-start-open"), segment(true, "Follow as they grow", "pk-start-follow")])
            .size(SegSize::Small)
            .value(follow)
            .on_change(move |v| o.apply(Choice::FollowLocal(v)));
        view()
            .child(head(crate::kit::os_words::this_computer_here().into()))
            .child(view().px_3p5().py_1().child(switch))
            .child(row(list_row("pk-terminal"), Lucide::Terminal, theme().hint(), "Terminal…".into(), "a shell in a new Log Space: what its commands print is the log".into(), String::new()).on_press(move || {
                crate::files::picker::actions::close_picker(w);
                crate::live::terminal::make(w);
            }))
            .child(row(list_row("pk-follow-browser"), Lucide::Globe, theme().hint(), "Follow a browser…".into(), "the console of a web app in Chrome or Edge".into(), String::new()).on_press(move || crate::live::follow_browser::open_dialog(w)))
            .child(row(list_row("pk-browse"), Lucide::Monitor, theme().hint(), crate::kit::os_words::browse_label_here(), "the system's open dialog".into(), String::new()).on_press(move || browse_mac(w)))
    };
    if section != Section::All {
        v = v.child(row(list_row("pk-show-all"), Lucide::ArrowLeft, theme().ghost(), "Show all".into(), String::new(), String::new()).on_press(move || w.pk.apply(Pick::Section(Section::All))));
    }
    let rec = recent.get();
    if shows(Section::Recent) && !rec.is_empty() {
        v = v.child(head("Recent — one click opens it again".into()));
        let now = picker::now();
        let n = rec.len();
        let most = if section == Section::All { RECENT_IN_ALL } else { n };
        for (i, r) in rec.into_iter().enumerate().take(most) {
            let glyph = match (&r.device, &r.glob, r.paths.len()) {
                (_, Some(_), _) => Lucide::Asterisk,
                (Some(_), None, _) => Lucide::Server,
                (None, None, 1) => if is_archive_name(&r.paths[0].to_string_lossy()) { Lucide::FileArchive } else { Lucide::File },
                _ => Lucide::Archive,
            };
            let name = recent_name(&r);
            let (r1, r2) = (r.clone(), r.clone());
            v = v.child(
                view()
                    .flex_row()
                    .items_center()
                    .child(row(list_row(format!("recent-{i}")), glyph, theme().hint(), name, r.place(), picker::ago(r.at, now)).flex_1().on_press(move || reopen(w, r1.clone())))
                    .child(
                        view()
                            .w(px(RECENT_EDIT_W))
                            .h(px(size::FIELD_H))
                            .items_center()
                            .justify_center()
                            .child(more_btn("Change before opening", format!("recent-edit-{i}")).on_press(move || change_first(w, r2.clone()))),
                    )
                    .child(view().w(px(RECENT_VERB_W)).pr_3p5().items_end().child(note_line(format!("{} ⏎", r.verb.label()), NoteTone::Hint))),
            );
        }
        if n > most {
            v = v.child(row(list_row("pk-recent-all"), Lucide::ChevronDown, theme().ghost(), "Show all recent".into(), String::new(), String::new()).on_press(move || w.pk.apply(Pick::Section(Section::Recent))));
        }
    }
    if shows(Section::Servers) {
        v = v.child(server_rows(w));
    }
    if section == Section::All {
        v = v.child(this_part());
    }
    if shows(Section::Android) {
        v = v.child(crate::live::android::part(w, section == Section::Android));
    }
    v
}

/// The Servers section.
fn server_rows(w: Ws) -> View {
    let pk_field = w.pk.field();
    let o = w.pk.opt();
    let mut v = view();
    // Devices: a press types `name:` to browse it; Quick Connect for a host that is not one.
    let devs = w.dev.list().get();
    v = v.child(head("Devices — pick one to browse it".into()));
    let all = o.more_devs().get();
    let n = devs.len();
    for d in devs.into_iter().take(if all { usize::MAX } else { 4 }) {
        let typed = format!("{}:", d.name);
        v = v.child(row(list_row(format!("pk-dev-{}", d.name)), Lucide::Server, theme().hint(), d.name.clone(), d.full(), String::new()).on_press(move || nav(w, typed.clone())));
    }
    if !all && n > 4 {
        v = v.child(row(list_row("pk-dev-more"), Lucide::Server, theme().ghost(), format!("+{} more", n - 4), String::new(), String::new()).on_press(move || o.apply(Choice::MoreDevs(true))));
    }
    v = v.child(row(list_row("pk-quick"), Lucide::Plus, theme().hint(), "Quick Connect…".into(), "a server that is no Device yet".into(), w.palette.shortcut(log_core::keymap::Command::QuickConnect)).on_press(move || {
        o.apply(Choice::Quick(true));
        pk_field.focus();
    }));
    v
}
