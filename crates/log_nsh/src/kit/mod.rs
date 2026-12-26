//! Kit — building blocks every screen uses (Tokens, Themes, icons, sizes).
//! Belongs here: builders, icons, sizes, Tokens, the theme catalog, computed grounds, built-in fonts, popovers, coloured text spans, ANSI program output in palette colors, Finder / Explorer / This Mac words, the resize handle strip and drag guide line, and the Widget Book that shows them all (debug builds). This is R13's closed list (ADR 0048): nothing else goes in.
//! Not here: anything that knows a Log Space or a Device → its feature folder; the `Ws` handle → `ws/`; window frame parts → `shell/`.
//!
//! The design's icons, sizes and the small builders every part of the workspace uses.
//!
//! Colors are not here: every color of the UI is an nsh token of the Theme in use, read in nsh's own
//! syntax: `nsh_base::theme().muted_foreground` for a shadcn name, `theme().primary_soft()` for the
//! app's own. Each is an `AdaptiveColor` that goes straight into `.bg(..)`, `.text_color(..)` and
//! `.border_color(..)` and flips light/dark natively (engine thread only; code that runs off it
//! takes a `tokens::Palette` as a value, and a CSS string like the scroll bars' thumb is made from one). Colors carry meaning: red is for errors only, amber for
//! warnings only, the accent blue for what can be pressed or is chosen; everything else is neutral
//! or a hue that means none of those. Computed grounds (tints, hovers) are `colors`. Builders that
//! take a color (`dot`, `tick_box`, `chip`, `row_hover_ground`) take `impl Into<AdaptiveColor>`.

pub(crate) mod overlay;
pub(crate) mod read_at;
pub(crate) mod row_focus;
pub(crate) mod text_layers;
pub(crate) mod ansi;
mod emulator;
pub mod tokens;
pub mod themes;
pub(crate) mod colors;
mod fonts;
pub(crate) use fonts::register as register_fonts;
pub(crate) mod os_words;

use nsh_core::prelude::*;

#[cfg(debug_assertions)]
mod book;
#[cfg(debug_assertions)]
pub use book::WidgetBook;
mod buttons;
mod cards;
mod chips;
mod controls;
mod dialogs;
mod dropdown;
mod families;
mod fields;
mod headings;
mod notes;
mod numbers;
mod resize;
mod rows;
mod scroll_bars;
mod search_overlay;
mod segments;
mod shapes;
mod sizes;
mod bar_items;
mod bar_tier;
mod status_frame;
mod text;

pub(crate) use buttons::{Btn, BtnSize, BtnTone, btn, chevron_btn, ibtn, more_btn};
pub(crate) use buttons::{Appearance, Shape, link_btn, split_btn};
pub(crate) use cards::{card, dialog_card, dialog_foot, floating_card, popover_card};
pub(crate) use cards::{CardLook, accordion_card, compact_card, dialog_foot_bar};
pub(crate) use notes::{MessageIntent, message_bar};
pub(crate) use shapes::{brand_mark, color_mark, drag_card, drop_edge, drop_line, edge_fade};
pub(crate) use search_overlay::{OVERLAY_HEAD_H, RowLead, overlay_card, overlay_detail, overlay_field, overlay_foot, overlay_head, overlay_row, overlay_strip, overlay_tag};
pub(crate) use chips::{chip, count_badge, removable_chip};
pub(crate) use fields::{FieldLook, FieldSize, KeepsPresses, bare_field, dock_filter, field, head_picker, select_trigger, text_input};
pub(crate) use fields::{field_box, spin_button, text_area};
pub(crate) use buttons::{IconPosition, dock_btn, remove_btn};
pub(crate) use headings::{dialog_head, dialog_title, heading, labelled, labelled_row, section_head};
pub(crate) use notes::{Hint, NoteTone, empty_state, message_slot, note, note_line};
pub(crate) use buttons::{HoverBg, HoverSoft, Says, btn_face, disclosure_trigger, focus_ring, focus_ring_inside, note_btn, pressable, row_btn};
pub(crate) use controls::{Tick, checkbox, swatch_row, switch, tick_box};
pub(crate) use controls::LabelPosition;
pub(crate) use segments::SegSize;
pub(crate) use segments::{Segment, segment, segments};
pub(crate) use dropdown::dropdown;
pub(crate) use dialogs::{Scrim, dialog, dialog_surface, dialog_with};
pub(crate) use families::{MONO, SANS, data_font, mono_family, mono_stack, sans};
pub(crate) use numbers::{css_hex, fmt_count, grouped, plural};
pub(crate) use resize::{Drag, HANDLE_LINE, HANDLE_W, drag_cursor, guide_line, install_drags, split_drag, split_strip, strip};
pub(crate) use rows::{ListRow, RowAppearance, RowSize, list_row, row_end, share_row};
pub(crate) use scroll_bars::bars;
pub(crate) use shapes::{InDock, dock_body, dot, error_outline, hsep, icon, key_caps, key_hint, live_loading_bar, loading_bar, more_dots, panel_head, panel_head_hinted, small_bar, small_toolbar, sort_title, spacer, titles_row, vsep};
pub(crate) use bar_items::{TOAST_GAP, TOAST_SHRINK, bar_mark, bar_state};
pub(crate) use bar_tier::BarWidth;
pub(crate) use bar_tier::{BarTier, FILES_WORDS_MIN_W, FILES_WORDS_WITH_WIFI_MIN_W};
pub(crate) use status_frame::status_frame;
pub(crate) use sizes::{DIALOG_MAX_H, FIELD_BAR_H, LIST_H, OVERLAY_TOP, alpha, font, no_ground, size, soft_ground, sp};
pub use text::{Span, level_color, spans_of};
pub(crate) use text::{SelectableArea, cap, colored, cut_middle, keyed, log_mono, mono, on_count, selectable_area, shortcut_in, shortcut_label, stroke_keys, stroke_of, token_color, ui, with_key};
// Explicit: nsh_core's prelude has a `key_label` of its own.
pub use text::key_label;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::tokens::Palette;

    /// Every `Lucide::Name` a screen draws is listed, with its meaning, in the Icons
    /// section of CONTEXT.md (ADR-0046): the vocabulary is that document.
    #[test]
    fn every_lucide_icon_in_use_is_listed_in_context_md() {
        fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    rust_files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = std::fs::read_to_string(root.join("../../CONTEXT.md")).unwrap();
        let from = doc.find("\n### Icons\n").expect("CONTEXT.md has no Icons section");
        let icons = &doc[from + 1..];
        let icons = &icons[..icons[4..].find("\n## ").map_or(icons.len(), |n| n + 4)];
        let mut files = Vec::new();
        rust_files(&root.join("src"), &mut files);
        let mut used = std::collections::BTreeSet::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
                let mut rest = line;
                while let Some(at) = rest.find("Lucide::") {
                    let after = &rest[at + "Lucide::".len()..];
                    let end = after.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(after.len());
                    if end > 0 {
                        used.insert(after[..end].to_string());
                    }
                    rest = &after[end..];
                }
            }
        }
        assert!(used.len() > 50, "the icons in use were not read");
        let missing: Vec<&String> = used.iter().filter(|n| !icons.contains(&format!("`Lucide::{n}`"))).collect();
        assert!(missing.is_empty(), "icons in use but not listed in CONTEXT.md (Icons): {missing:?}");
    }

    #[test]
    fn spacing_size_and_font_scales_are_strictly_ordered() {
        assert!(sp::XXS < sp::XS && sp::XS < sp::SM && sp::SM < sp::MD && sp::MD < sp::LG && sp::LG < sp::XL);
        assert!(sp::XL < sp::XL2 && sp::XL2 < sp::XXL);

        assert!(size::BTN_XS < size::BTN_SM && size::BTN_SM < size::BTN && size::BTN < size::ROW_H);
        assert_eq!(size::ROW_H, size::COL_HEADER_H);
        assert!(size::ROW_H < size::SMALL_BAR_H && size::SMALL_BAR_H < size::FIELD_H);
        assert!(size::FIELD_H < size::TAB_BAR_H && size::TAB_BAR_H < size::TITLE_BAR_H);
        assert!(size::TITLE_BAR_H < size::BOTTOM_ROW_H && size::BOTTOM_ROW_H < size::BAR_H);
        assert!(size::BOTTOM_TAB_H < size::BOTTOM_ROW_H);
    }

    #[test]
    fn derived_text_metrics_match_design_values() {
        assert!((font::mono_char_w() - 7.3).abs() < 1e-5);
        assert!((font::cap_char_w() - 7.2 * 12.0 / 11.0).abs() < 1e-4);
        assert!((font::tree_indent() - 14.6).abs() < 1e-5);
        assert_eq!(size::FIELD_INSET, 3.0);
    }

    #[test]
    fn ground_and_scrollbar_class_helpers_reflect_tokens() {
        let p = Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT);
        assert_eq!(no_ground(), AdaptiveColor::TRANSPARENT);
        assert_eq!(soft_ground(false), no_ground());

        let thumb = bars::thumb_class(&p);
        assert!(thumb.contains("/30") && thumb.contains("hover:") && thumb.contains("/50") && thumb.contains("/65"));

        let ruler = bars::ruler_thumb_class(&p);
        assert!(ruler.contains("rounded-sm") && ruler.contains("/20") && ruler.contains("/25") && ruler.contains("/35") && ruler.contains("/50"));

        assert_eq!(
            bars::track_class(true),
            "absolute inset-y-0 right-0 w-[12px] p-1 hover:px-0.5 transition-all duration-150"
        );
        assert_eq!(
            bars::track_class(false),
            "absolute inset-x-0 bottom-0 h-[12px] p-1 hover:py-0.5 transition-all duration-150"
        );
    }

    // The repeated-control builders read `theme()`, which needs the engine thread: tests/views build them in the app.
}
