//! One test binary for the `views` tests: each file here is a module, so the
//! crate and its dependencies are linked once, not once per file (145 files made
//! `target/` tens of GB). The tests set process-wide state (`LOG_NSH_CONFIG_DIR`,
//! the open path), which used to be safe because each file was its own process;
//! now every test takes `serial()` first.

use std::sync::{Mutex, MutexGuard};

static SERIAL: Mutex<()> = Mutex::new(());

/// Held by a test for its whole run. A test that panicked poisons it; the next one goes on.
pub fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

mod app_menu;
mod bookmark_lists;
mod bookmarks;
mod bottom_many_tabs;
mod bottom_narrow;
mod bottom_no_shift;
mod bottom_view;
mod bottom_view_shown;
mod cell_selection;
mod column_resize;
mod columns;
mod columns_line_up;
mod columns_panel;
mod compare_runs_ui;
mod compare_window;
mod diagnostics;
mod dock_columns;
mod dock_conditions;
mod dock_frame;
mod dock_saved_scopes;
mod error_log;
mod filter_highlights;
mod filter_values;
#[cfg(debug_assertions)]
mod focus_and_press;
mod focus_pane;
mod go_to_time;
mod gutter_drag;
mod gutter_width;
mod inspector;
mod kept_bookmarks;
mod kept_bookmarks_notes;
mod kit_buttons;
mod kit_palette_colors;
mod kit_themes_contrast;
mod kit_themes_gen;
mod kit_token_derive;
mod kit_tokens_store;
mod level_counts;
mod line_and_text_menus;
mod loading_bars;
mod log_format;
mod log_format_at_once;
mod log_format_reader_ui;
mod log_space_persistence;
mod log_space_tabs;
mod main_view_scroll;
mod menus_stay_open;
mod middle_click_close;
mod move_keys;
mod no_duplicate_spaces;
mod no_ghost_words;
mod no_literals;
mod no_own_looks;
mod otlp_records;
mod palette;
mod palette_scope;
mod patterns_all_values;
mod patterns_columns;
mod patterns_details;
mod patterns_head;
mod preview_tab;
mod patterns_hover;
mod patterns_peek;
mod patterns_narrow;
mod patterns_resort;
mod patterns_scope;
mod patterns_tab;
mod perf_monitor_log;
mod program_log;
mod props_only;
mod remove_space;
mod right_dock_format_chip;
mod row_views;
mod ruler_lens;
mod ruler_lens_narrow;
mod scope_default;
mod scope_menu;
mod scope_muted_rows;
mod search;
mod search_history;
mod settings;
mod shell_two_phase_start;
mod shipped_row_ids;
mod shortcuts;
mod smoke;
mod spaces_from_newer;
mod spaces_sidebar;
mod splitters;
mod status_bar_tiers;
mod stopped_reads;
mod syntax_kept;
mod tab_signs;
mod tab_drag_order;
mod tab_strip_reveal;
mod text_fits;
mod text_size;
mod themes;
mod time_deltas;
mod title_bar;
mod tooltip_shortcuts;
mod value_lists;
mod view_bar_tiers;
mod view_navigation;
mod view_settings;
#[cfg(debug_assertions)]
mod widget_book;
