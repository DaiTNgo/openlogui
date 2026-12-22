//! What "Search settings" finds beyond the preference rows: the Keymap's
//! Commands, the Log Formats and the installed Reader Plugins, by name. Each is
//! one link row to its page; no control is repeated in the results.

use crate::formats;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use log_core::prefs::SetPage;
use crate::ws::*;
use log_core::hl_template::FormatKey;
use log_core::keymap::Command;
use nsh_base::theme;
use nsh_core::prelude::*;
use crate::settings::CTRL_H;

/// The link rows for `q`, each kind under its page's name; None when no name has it.
pub(super) fn links(w: Ws, q: &str) -> Option<View> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    // A save or an install while the results show reads the names again.
    w.fmt.lib().get();
    w.plugins.tick.get();
    let has = |name: &str| name.to_lowercase().contains(&q);

    let commands: Vec<View> = Command::ALL
        .into_iter()
        .filter(|c| has(c.name()))
        .map(|c| {
            link(c.name().to_string(), format!("set-link-cmd-{}", c.id()), move || {
                // The Keymap page shows this command, whatever it showed last.
                w.set.keys_q.set(c.name().to_string());
                w.set.only_changed.set(false);
                w.open_settings(SetPage::Keymap);
            })
        })
        .collect();
    let log_formats: Vec<View> = formats::library()
        .into_iter()
        .filter(|f| has(&f.name))
        .map(|f| {
            let id = f.id.clone();
            link(f.name, format!("set-link-format-{}", f.id), move || {
                // The page has no search: it shows this format first.
                w.tpl.focus.set(Some(FormatKey::Format(id.clone())));
                w.open_settings(SetPage::Formats);
            })
        })
        .collect();
    let plugins: Vec<View> = crate::formats::plugins::store()
        .list()
        .into_iter()
        .filter(|p| has(&p.name))
        .map(|p| link(p.name.clone(), format!("set-link-plugin-{}", p.name), move || w.open_settings(SetPage::Plugins)))
        .collect();

    let groups = [(SetPage::Keymap, commands), (SetPage::Formats, log_formats), (SetPage::Plugins, plugins)];
    if groups.iter().all(|(_, rows)| rows.is_empty()) {
        return None;
    }
    let mut out = view().test_id("settings-links");
    for (page, rows) in groups {
        if rows.is_empty() {
            continue;
        }
        out = out.child(cap(page.label()).pt_4().pb_1p5());
        for row in rows {
            out = out.child(row);
        }
    }
    Some(out)
}

fn link(name: String, id: String, press: impl Fn() + 'static) -> View {
    row_btn()
        .h(px(CTRL_H))
        .px_2()
        .gap_3()
        .border_b(px(1.0))
        .border_color(theme().line_faint())
        .test_id(&id)
        .on_press(press)
        .child(ui(name).flex_1().min_w(px(0.0)).truncate())
        .child(ui("Open").text_xs().text_color(theme().primary))
}
