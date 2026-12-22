//! The ▾ of Open Files: the quick ways to open, without scrolling the picker.

use crate::files::paths::Platform;
use crate::files::picker::Section;
use crate::files::picker::actions::{open_picker, open_picker_at, set_open_menu};
use crate::kit::overlay::{MENU_CARD_W, menu_list, menu_popup_style, menu_row_with, menu_sep};
use crate::kit::*;
use crate::ws::*;
use nsh_base::{MenuEvent, menu};
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;

/// `trigger` as the trigger of its `Menu`. A row that needs nothing more runs at once; one that
/// still needs a choice opens the picker on that section alone.
pub(crate) fn open_menu(w: Ws, trigger: View) -> View {
    let open = w.open_menu;
    let mut list = menu_list("open-menu");
    // macOS's dialog takes files and folders alike; elsewhere a folder needs its own row.
    if Platform::current() == Platform::MacOs {
        list = list.child(menu_row_with(crate::kit::os_words::browse_label_here(), "files or a folder", "", false, false, "open-menu-browse", move || crate::spaces::actions::open_files_or_folders(w)));
    } else {
        list = list
            .child(menu_row_with(crate::kit::os_words::browse_label_here(), "the system's open dialog", "", false, false, "open-menu-browse", move || {
                // Opened and closed at once: the dialog reads the picker's choices, fresh ones.
                open_picker(w);
                super::browse_mac(w);
            }))
            .child(menu_row_with("Open Folder…", "every file in it", "", false, false, "open-menu-folder", move || crate::spaces::actions::open_folder(w)));
    }
    let list = list
        .child(menu_sep())
        .child(menu_row_with("Servers…", "a Device, or Quick Connect", "", false, false, "open-menu-servers", move || open_picker_at(w, Section::Servers)))
        .child(menu_row_with("Android devices…", "follow a logcat", "", false, false, "open-menu-android", move || open_picker_at(w, Section::Android)))
        .child(menu_sep())
        .child(menu_row_with("Terminal…", "a shell in a new Log Space", "", false, false, "open-menu-terminal", move || {
            crate::live::terminal::make(w);
        }))
        .child(menu_row_with("Follow a browser…", "the console of a web app", "", false, false, "open-menu-browser", move || crate::live::follow_browser::open_dialog(w)));
    let menu = menu()
        .open(move || Some(open.get()))
        .on_open_change(move |e: &MenuEvent| {
            if let MenuEvent::OpenChange(now, _) = e {
                set_open_menu(w, *now);
            }
        })
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(Points(sp::XS))
        .popup_style(menu_popup_style(MENU_CARD_W))
        .trigger(trigger)
        .child(list);
    view().child(menu)
}
