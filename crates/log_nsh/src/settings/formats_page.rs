//! The Log Formats page.

use crate::formats;
use crate::kit::*;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

// ----- Log Formats ----------------------------------------------------------

pub(crate) fn formats_page(w: Ws) -> View {
    // "Manage templates of ‹format›…" in a Log Space's Highlights (`hl_ui::manage_templates`)
    // leaves the format to show in `Highlights::manage`: its entry goes first, and the key is taken.
    effect(move || {
        if let Some(key) = w.hl.manage().get() {
            untracked(|| {
                w.tpl.focus.set(Some(key));
                w.hl.clear_manage();
            });
        }
    });
    // Who uses each format, as a memo: `w.spaces` is written by every Live
    // batch, but this only changes when a Log Space starts or stops using one.
    let users_of = computed(move || {
        w.fmt.lib().get();
        formats::library().into_iter().map(|f| (crate::formats::editor::users(w, &f.id), f.id)).collect::<Vec<(Vec<(String, usize)>, String)>>()
    });
    view()
        .child(
            view().flex_row().child(spacer()).mb_2().child(btn("New Log Format", "format-new").icon(Lucide::Plus).primary(true).size(BtnSize::Bar).on_press(move || crate::formats::editor::new_format(w))),
        )
        .child(dynamic(move || {
            use crate::highlight::format_templates as tpl;
            use log_core::hl_template::FormatKey;
            w.fmt.lib().get();
            // A Template deleted from its last Log Format entry leaves or keeps an orphan entry.
            w.tpl.tick.get();
            let _ = w.groups.templates().get();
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
                                .child(chip(auto_tag, theme().muted_foreground, theme().muted)),
                        )
                        .child(note(auto_help, NoteTone::Hint).mt_1()),
                );
            entries.push((FormatKey::AutoDetect, tpl::entry(w, crate::spaces::highlights::put, FormatKey::AutoDetect, auto_name.to_string(), auto_head)));
            let with_templates = log_core::hl_template_store::with(|s| s.keys());
            for f in formats::library() {
                let users = by_format.iter().find(|(_, id)| *id == f.id).map(|(u, _)| u.clone()).unwrap_or_default();
                let key = FormatKey::Format(f.id.clone());
                let in_use = !users.is_empty() || w.tpl.focus.get().as_ref() == Some(&key) || with_templates.contains(&key);
                if !formats::is_listed(&f, in_use) {
                    continue;
                }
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
                                    .min_w(px(0.0))
                                    .child(ui(f.name.clone()).truncate().flex_shrink(1.0).min_w(px(0.0)).text_sm().font_weight(FontWeight::MEDIUM))
                                    .child(chip(tag, tag_c, tag_bg)),
                            )
                            .child(mono(f.template.clone()).truncate().mt_1().text_xs().text_color(theme().hint()))
                            .child(note_line(format!("Applies to {globs} · {used}"), NoteTone::Hint).mt_0p5()),
                    )
                    .child(btn("Edit…", format!("format-edit-{}", f.id)).on_press(move || crate::formats::editor::open(w, &name)));
                entries.push((key.clone(), tpl::entry(w, crate::spaces::highlights::put, key, f.name.clone(), head)));
            }
            // Highlight Templates under a Log Format that is no longer in the library stay findable (and deletable).
            for key in tpl::orphan_keys() {
                let head = view().child(ui("Log Format not found").text_sm().font_weight(FontWeight::MEDIUM)).child(
                    note(format!("“{}” is not in the library now. Its Highlight Templates are kept in case it comes back.", key.as_str()), NoteTone::Hint).mt_1(),
                );
                entries.push((key.clone(), tpl::entry(w, crate::spaces::highlights::put, key.clone(), key.as_str().to_string(), head)));
            }
            if let Some(at) = w.tpl.focus.get().and_then(|k| entries.iter().position(|(e, _)| *e == k)) {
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
