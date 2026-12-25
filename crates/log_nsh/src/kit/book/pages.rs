//! The groups of the Widget Book. A builder goes in the group of its purpose, beside those it could be taken for.

use super::{Group, item};
use crate::kit::overlay::{hint_at, note_at, question_at, question_card, menu_check_row, menu_choice_row, menu_list, menu_popup_style, menu_row, menu_row_with, menu_sep, peek_bubble, popover_at, tip, tip_bubble, tip_live, tip_wrapped};
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use nsh_base::{menu, theme};
use nsh_core::overlay::{Align, Placement};
use nsh_icon_lucide::Lucide;

const DEMO_W: f32 = 320.0; // token-ok: the room of a sample that fills its parent
const DEMO_H: f32 = 64.0; // token-ok: the same, its height

fn line() -> View {
    view().flex_row().flex_wrap().items_center().gap_2()
}

fn wide() -> View {
    view().w(px(DEMO_W))
}

/// A switch of the sample's own, and the press that flips it.
fn flag(on: bool) -> (Signal<bool>, impl Fn() + Copy + 'static) {
    let s = signal(on);
    (s, move || s.update(|v| *v = !*v))
}

/// `b` as a toggle with a state of its own, so a press shows the change.
fn live(b: crate::kit::buttons::Btn, on: bool) -> View {
    let (on, flip) = flag(on);
    b.checked(on).on_press(flip)
}

pub(super) fn groups() -> Vec<Group> {
    vec![button(), button_parts(), segmented(), switches(), chips(), fields(), texts(), headings(), surfaces(), bars_and_rows(), menus(), marks()]
}

/// One appearance in each tone.
fn tones(name: &'static str, appearance: Appearance, id: &'static str) -> View {
    line()
        .child(ui(name).w(px(size::NAME_SM_W)).flex_none())
        .child(btn("Neutral", format!("{id}-n")).appearance(appearance).tone(BtnTone::Neutral).on_press(|| {}))
        .child(btn("Accent", format!("{id}-a")).appearance(appearance).tone(BtnTone::Accent).on_press(|| {}))
        .child(btn("Danger", format!("{id}-d")).appearance(appearance).tone(BtnTone::Danger).on_press(|| {}))
}

fn button() -> Group {
    Group {
        id: "buttons",
        title: "Button",
        about: "One button: an action, or itself on or off. Another look is a prop. btn has a word on it, ibtn only an icon.",
        items: vec![
            item(&["btn"], "appearance by tone. btn starts Secondary and Neutral; primary(..) is short for Primary or Secondary.", "", || {
                view()
                    .gap_2()
                    .child(tones("Primary", Appearance::Primary, "bp"))
                    .child(tones("Secondary", Appearance::Secondary, "bs"))
                    .child(tones("Subtle", Appearance::Subtle, "bu"))
                    .child(tones("Transparent", Appearance::Transparent, "bt"))
            }),
            item(&["btn.size"], "Xs 20, Small 22, Medium 24 (toolbars), Row 26 (btn's own), Bar 28.", "", || {
                line()
                    .child(btn("Xs", "s1").size(BtnSize::Xs).on_press(|| {}))
                    .child(btn("Small", "s2").size(BtnSize::Small).on_press(|| {}))
                    .child(btn("Medium", "s3").size(BtnSize::Medium).on_press(|| {}))
                    .child(btn("Row", "s4").size(BtnSize::Row).on_press(|| {}))
                    .child(btn("Bar", "s5").size(BtnSize::Bar).on_press(|| {}))
            }),
            item(&["btn.shape"], "Rounded, or Circular: round ends, a round icon button.", "", || {
                line()
                    .child(btn("Rounded", "h1").on_press(|| {}))
                    .child(btn("Circular", "h2").shape(Shape::Circular).on_press(|| {}))
                    .child(ibtn(Lucide::X, "Rounded", "h3").appearance(Appearance::Secondary).on_press(|| {}))
                    .child(ibtn(Lucide::X, "Circular", "h4").appearance(Appearance::Secondary).shape(Shape::Circular).on_press(|| {}))
            }),
            item(&["btn.icon"], "An icon before the label, a key hint after it, the label in the data font.", "", || {
                line()
                    .child(btn("Options", "c1").tone(BtnTone::Accent).icon(Lucide::SlidersHorizontal).on_press(|| {}))
                    .child(btn("Open", "c2").primary(true).key("⏎").on_press(|| {}))
                    .child(btn(".*", "c3").mono().appearance(Appearance::Subtle).box_size(size::BTN_SM).name("Regex").on_press(|| {}))
            }),
            item(&["ibtn"], "An icon alone, Subtle and Small; its name is the tooltip.", "", || {
                line()
                    .child(ibtn(Lucide::Settings, "Settings", "i1").on_press(|| {}))
                    .child(ibtn(Lucide::Settings, "Medium", "i2").size(BtnSize::Medium).on_press(|| {}))
                    .child(ibtn(Lucide::Settings, "Edge", "i3").appearance(Appearance::Secondary).on_press(|| {}))
            }),
            item(&["link_btn"], "A small action in a line of text or a panel head: Subtle, Accent and Small.", "", || {
                line()
                    .child(link_btn("Add lines", "l1").on_press(|| {}))
                    .child(link_btn("Cancel", "l2").tone(BtnTone::Neutral).on_press(|| {}))
                    .child(link_btn("Delete", "l3").tone(BtnTone::Danger).on_press(|| {}))
            }),
            item(&["more_btn"], "More of what can be done (⋯).", "", || line().child(more_btn("More", "i10").on_press(|| {}))),
            item(&["remove_btn"], "The × of a row: takes it out of its list.", "", || line().child(remove_btn("Remove the rule", "i12").on_press(|| {}))),
            item(&["btn.command"], "The button runs a Command: the tooltip says its Shortcut as the Keymap has it.", "", || {
                line().child(btn("Command", "i14").command(signal(log_core::keymap::Keymap::default()).read_only(), log_core::keymap::Command::OpenSettings).on_press(|| {}))
            }),
            item(&["dock_btn"], "A toggle of the status bar or a dock's head.", "", || {
                let (on, flip) = flag(true);
                line().child(dock_btn(Lucide::PanelBottom, "Bottom View", "i13", on).on_press(flip))
            }),
            item(&["btn.icon_position", "btn.flush"], "The icon after the label; no side padding, for a link in a line of text.", "", || {
                line()
                    .child(btn("Open", "c4").icon(Lucide::ChevronDown).icon_position(IconPosition::After).on_press(|| {}))
                    .child(link_btn("in the line", "c5").flush().on_press(|| {}))
            }),
            item(&["btn.popup"], "Opens a menu: keeps the ground of the hover while it is open.", "", || {
                let (open, flip) = flag(true);
                line().child(btn("Menu", "c6").popup(move || open.get()).on_press(flip))
            }),
            item(&["chevron_btn"], "Folds a row's part; says expanded or collapsed.", "", || {
                let (open, flip) = flag(false);
                line().child(chevron_btn(move || open.get(), "Fold", "i11").on_press(flip))
            }),
            item(&["btn.checked"], "checked makes a toggle, painted by its appearance; screen readers hear pressed.", "", || {
                line()
                    .child(live(btn("Secondary", "t1"), true))
                    .child(live(btn("Subtle", "t2").appearance(Appearance::Subtle).size(BtnSize::Small), true))
                    .child(live(btn("Circular", "t3").shape(Shape::Circular).size(BtnSize::Small), false))
                    .child(live(btn(".*", "t4").mono().appearance(Appearance::Subtle).box_size(size::BTN_SM).name("Regex"), true))
                    .child(live(ibtn(Lucide::Funnel, "Subtle", "t5").size(BtnSize::Medium), true))
                    .child(live(ibtn(Lucide::PanelBottom, "Transparent", "t6").size(BtnSize::Medium).appearance(Appearance::Transparent), true))
            }),
            item(&["btn.disabled"], "Dimmed, no press. A toggle that is off limits keeps its checked ground.", "", || {
                line()
                    .child(btn("Primary", "o1").primary(true).disabled(true).on_press(|| {}))
                    .child(btn("Secondary", "o2").disabled(true).on_press(|| {}))
                    .child(ibtn(Lucide::Settings, "Off", "o3").disabled(true).on_press(|| {}))
                    .child(btn("Checked", "o4").checked(true).disabled(true).on_press(|| {}))
                    .child(btn("Checked", "o5").appearance(Appearance::Subtle).checked(true).disabled(true).on_press(|| {}))
                    .child(ibtn(Lucide::Funnel, "Checked", "o6").checked(true).disabled(true).on_press(|| {}))
            }),
            item(&["note_btn"], "Undo in the status bar's note: tells the note while it holds the keyboard focus.", "", || line().child(note_btn("l6", |_| {}, || {}, ui("Undo").font_weight(FontWeight::SEMIBOLD)))),
            item(&["focus_ring", "focus_ring_inside"], "The keyboard focus, as Tab shows it: around a control, along the inside of a list's row. A field's own edge turns primary.", "", || {
                line()
                    .child(focus_ring(ibtn(Lucide::Settings, "Settings", "fr1").on_press(|| {})))
                    .child(focus_ring(btn("Open", "fr2").on_press(|| {})))
                    .child(focus_ring(btn("Open", "fr3").primary(true).on_press(|| {})))
                    .child(wide().child(focus_ring_inside(list_row("fr4").on_press(|| {}).child(ui("A row")))).child(focus_ring_inside(list_row("fr5").selected(true).on_press(|| {}).child(ui("The chosen row")))))
            }),
            item(&["HoverBg"], "Pressed, as while the button is held: the hover ground, stronger, over a chosen row's own.", "", || {
                let held = || colors::fg_over(alpha::PRESSED_OVERLAY);
                line()
                    .child(ibtn(Lucide::Settings, "Settings", "pr1").on_press(|| {}).bg(held()))
                    .child(btn("Open", "pr2").appearance(Appearance::Subtle).on_press(|| {}).bg(held()))
                    .child(btn("Open", "pr3").primary(true).on_press(|| {}).bg(colors::pressed(theme().primary)))
                    .child(wide().child(list_row("pr4").on_press(|| {}).bg(held()).child(ui("A row"))).child(list_row("pr5").selected(true).on_press(|| {}).bg(colors::pressed(theme().primary_row())).child(ui("The chosen row"))))
            }),
            item(&["btn_face"], "The face inside a button nsh-base makes itself (a Menu's trigger).", "", || {
                line().child(btn_face(size::BTN_SM, size::BTN_XS).rounded_md().child(icon(Lucide::Columns3, size::ICON_SM).text_color(theme().muted_foreground)))
            }),
        ],
    }
}

fn button_parts() -> Group {
    Group {
        id: "button-parts",
        title: "Button parts",
        about: "What a button shows beside its label, and an action with more ways to do it.",
        items: vec![
            item(&["btn.folds"], "expanded, with a chevron that turns in the icon's place.", "", || {
                let (open, flip) = flag(false);
                line().child(link_btn("Hidden (3)", "c7").folds(open).on_press(flip))
            }),
            item(&["btn.badge", "btn.secondary", "btn.media"], "Accent text after the label, faint text after it, any mark in the icon's place.", "", || {
                line()
                    .child(btn("Sources", "n1").appearance(Appearance::Subtle).icon(Lucide::File).badge("2 of 3").on_press(|| {}))
                    .child(btn("/tail", "n2").mono().tone(BtnTone::Accent).shape(Shape::Circular).size(BtnSize::Small).secondary("<file>").on_press(|| {}))
                    .child(btn("12", "n3").appearance(Appearance::Subtle).size(BtnSize::Xs).media(|| dot(theme().warn_dot(), size::DOT)).on_press(|| {}))
            }),
            item(&["btn.badge_dot"], "A dot in the corner.", "", || line().child(dock_btn(Lucide::Funnel, "Filter", "n4", false).badge_dot("n4-dot", || Some(theme().primary)).on_press(|| {}))),
            item(&["btn.attention", "btn.dimmed", "btn.cut"], "Waits for the user; looks disabled but says why when pressed; gives way with an ellipsis.", "", || {
                let (waits, flip) = flag(true);
                line()
                    .child(btn("Terminal", "n5").appearance(Appearance::Subtle).icon(Lucide::Terminal).attention(waits).on_press(flip))
                    .child(btn("Not here", "n6").dimmed(true).on_press(|| {}))
                    .child(view().w(px(size::NAME_SM_W)).flex_row().child(btn("A label longer than its room", "n7").cut().on_press(|| {})))
            }),
            item(&["split_btn"], "An action and the ▾ of its other ways, in one box; two Tab stops.", "", || {
                line()
                    .child(split_btn(btn("Add Device", "n8").tone(BtnTone::Accent).icon(Lucide::Plus).size(BtnSize::Bar), "More ways", "n9").on_press(|| {}, |more| more.on_press(|| {})))
                    .child(split_btn(btn("Load more", "n10").primary(true).size(BtnSize::Small), "How many", "n11").on_press(|| {}, |more| more.on_press(|| {})))
                    .child(split_btn(btn("Load more", "n12").primary(true).size(BtnSize::Small).disabled(true), "How many", "n13").on_press(|| {}, |more| more.on_press(|| {})))
            }),
        ],
    }
}

fn segmented() -> Group {
    Group {
        id: "segments",
        title: "Segments",
        about: "Exactly one of a list is on: segments that stand side by side or wrap, or a dropdown for many.",
        items: vec![
            item(&["segments", "segment"], "Small and Medium.", "", || {
                let at = signal(0);
                let seg = move |name: &'static str, size: SegSize, id: &'static str| {
                    segments(name, vec![segment(0, "Light", format!("{id}-0")), segment(1, "Dark", format!("{id}-1"))]).value(at).size(size).on_change(move |v| at.set(v))
                };
                line().child(seg("Small", SegSize::Small, "g-s")).child(seg("Medium", SegSize::Medium, "g-m"))
            }),
            item(&["Segment::disabled_because"], "Seen but not pickable: dimmed; the tooltip and screen readers say why.", "", || {
                let at = signal(0);
                line().child(
                    segments("Sign in with", vec![segment(0, "Password", "g-pw"), segment(1, "Key", "g-key"), segment(2, "Agent", "g-agent").disabled_because("No agent is running")])
                        .value(at)
                        .on_change(move |v| at.set(v)),
                )
            }),
            item(&["segments.shape"], "Circular: separate pills that wrap, for a list that grows.", "", || {
                let at = signal(0);
                let names = ["prod-1", "prod-2", "staging", "a Device with a long name that does not fit in the room there is for it", "db", "cache", "build"];
                let pills = names.into_iter().enumerate().map(|(i, n)| segment(i, n, format!("g-p{i}"))).collect();
                wide().child(segments("Device", pills).shape(Shape::Circular).value(at).on_change(move |v| at.set(v)))
            }),
            item(&["dropdown"], "Exactly one of many: the chosen label, and a menu; a row off says why.", "", || {
                let at = signal(0);
                let rows = vec![segment(0, "threadtime", "g-d0"), segment(1, "brief", "g-d1"), segment(2, "long", "g-d2").disabled_because("needs Android 7")];
                line().child(dropdown("Line layout", "g-d", rows).value(at).width(size::NAME_W).on_change(move |v| at.set(v)))
            }),
            item(&["dropdown.checked_by"], "Several of many: ticks, the menu stays open; the caller says what the trigger shows.", "", || {
                let at = signal(Vec::<i32>::new());
                let rows = vec![segment(0, "Error", "g-m0"), segment(1, "Warn", "g-m1"), segment(2, "Info", "g-m2")];
                let many = dropdown("Level", "g-m", rows)
                    .size(FieldSize::Small)
                    .checked_by(move |v| at.with(|a| a.contains(v)))
                    .shows(move || SharedString::from(format!("{} chosen", at.with(Vec::len))));
                line().child(many.on_change(move |v| at.update(|a| if a.contains(&v) { a.retain(|x| *x != v) } else { a.push(v) })))
            }),
        ],
    }
}

fn switches() -> Group {
    Group {
        id: "switches",
        title: "Switch and Checkbox",
        about: "A setting that is on or off. With a label the row takes the pointer, the control the keyboard.",
        items: vec![
            item(&["switch"], "Alone, a label on each side, off limits.", "", || {
                let (on, _) = flag(true);
                view()
                    .gap_2()
                    .items_start()
                    .child(switch("Alone", "k1").checked(on).on_change(move |v| on.set(v)))
                    .child(switch("Label after", "k2").checked(on).label(ui("Label after")).on_change(move |v| on.set(v)))
                    .child(switch("Label before", "k3").checked(on).label(ui("Label before")).label_position(LabelPosition::Before).on_change(move |v| on.set(v)))
                    .child(switch("Disabled", "k4").checked(on).disabled(true).label(ui("Disabled")).on_change(|_| {}))
            }),
            item(&["tick_box"], "Paint only, for a row that is shown and not pressed: always ticked, or matched by a pattern.", "", || {
                line().child(tick_box(true, size::ICON, theme().primary, Lucide::Check)).child(tick_box(false, size::ICON, theme().primary, Lucide::Check))
            }),
            item(&["checkbox"], "Alone, a label on each side, off limits.", "", || {
                let (on, _) = flag(true);
                view()
                    .gap_2()
                    .items_start()
                    .child(checkbox("Alone", "k5").checked(on).on_change(move |v| on.set(v)))
                    .child(checkbox("Label after", "k6").checked(on).label(ui("Label after")).on_change(move |v| on.set(v)))
                    .child(checkbox("Label before", "k7").checked(on).label(ui("Label before")).label_position(LabelPosition::Before).on_change(move |v| on.set(v)))
                    .child(checkbox("Disabled", "k8").checked(on).disabled(true).label(ui("Disabled")).on_change(|_| {}))
            }),
            item(&["Checkbox::row", "Checkbox::tinted", "Switch::row"], "The whole row, at a list row's height; tinted takes the chosen ground while ticked.", "", || {
                let (on, _) = flag(true);
                wide()
                    .child(checkbox("Small row", "k10").checked(on).label(ui("Small row")).row(RowSize::Small).on_change(move |v| on.set(v)))
                    .child(switch("Medium row", "k11").checked(on).label(ui("Medium row").flex_1()).label_position(LabelPosition::Before).row(RowSize::Medium).on_change(move |v| on.set(v)))
                    .child(checkbox("Picker row", "k12").checked(on).label(ui("Picker row")).row(RowSize::Large).tinted().on_change(move |v| on.set(v)))
            }),
            item(&["Checkbox::indicator"], "A third state with its own mark, as the Filter has: show these, hide these, neither.", "", || {
                let at = signal(2_u8);
                view().child(
                    checkbox("error", "k9")
                        .checked(move || at.get() != 0)
                        .indicator(move || if at.get() == 2 { (Lucide::X, theme().muted_foreground) } else { (Lucide::Check, theme().primary) })
                        .label(ui("error"))
                        .on_change(move |_| at.update(|s| *s = (*s + 1) % 3)),
                )
            }),
        ],
    }
}

fn chips() -> Group {
    Group {
        id: "chips",
        title: "Chips",
        about: "A short word on a ground: a state, a tag. A pill that is on or off is a Circular btn.",
        items: vec![
            item(&["chip"], "A state or a tag; takes no press.", "", || line().child(chip("Live", theme().ok_text(), theme().muted)).child(chip("3 errors", theme().destructive, theme().muted))),
            item(&["count_badge"], "How many run, over a button's corner; nothing at 0.", "", || line().child(ibtn(Lucide::ArrowDownUp, "Transfers, 2 running", "c2").on_press(|| {}).relative().child(count_badge(|| 2, "c2-n")))),
            item(&["removable_chip"], "A tag with a × after it.", "", || line().child(removable_chip(ui("staging"), "Remove staging", "c1", || {}))),
        ],
    }
}

fn fields() -> Group {
    Group {
        id: "fields",
        title: "Fields",
        about: "Text to type, and the trigger of a dropdown.",
        items: vec![
            item(&["dock_filter"], "The filter over a dock's list: the search mark and a small field.", "", || wide().child(dock_filter("f-dock", "Filter: name or description", signal(String::new())))),
            item(&["field"], "Medium, a form's row (26).", "", || {
                wide().gap_2().child(field().placeholder("/var/log/app.log").label("Path")).child(field().placeholder("22").label("Port")).child(field().words().placeholder("A name, in sans").label("Name"))
            }),
            item(&["FieldLook::sized", "FieldLook::title"], "Small 22 (panel heads, filters), Medium 26, Large 30 (pickers, search). title: a page's name.", "", || {
                wide()
                    .gap_2()
                    .child(field().sized(FieldSize::Small).placeholder("Small").label("Small"))
                    .child(field().sized(FieldSize::Large).placeholder("Large").label("Large"))
                    .child(field().sized(FieldSize::Large).title().words().placeholder("A page's name").label("Page name"))
            }),
            item(&["text_area"], "Several lines, this many high at first; it grows with its text.", "", || wide().child(text_area(3).w_full().placeholder("journalctl -u {service}").label("Script"))),
            item(&["spin_button"], "A whole number: − field +, arrow and page keys, the wheel.", "", || {
                let at = signal(16_u64);
                line().child(spin_button("Lines", "f7", move || at.get()).step(4).range(8..=64).on_change(move |v| at.set(v)))
            }),
            item(&["FieldLook::error_when", "message_slot"], "The error edge, and the line under it that keeps its room.", "", || {
                let (bad, flip) = flag(true);
                wide()
                    .gap_1()
                    .child(field().label("Port").error_when(move || bad.get()))
                    .child(message_slot("f1", move || bad.get().then(|| "The port is a number up to 65535".to_string()), || Some(("22 when empty".to_string(), theme().hint(), None))))
                    .child(link_btn("Flip the error", "f2").on_press(flip))
            }),
            item(&["text_input"], "Under every field: no corrections by the system, no look. For a field that paints its own.", "", || wide().child(text_input().label("Plain").placeholder("timeout|refused"))),
            item(&["field_box", "bare_field"], "A box around several things, and the field without an edge inside it; its edge is primary while the focus is inside.", "", || {
                wide()
                    .gap_2()
                    .child(field_box(FieldSize::Medium).child(icon(Lucide::Search, size::ICON_SM)).child(bare_field().label("Search").placeholder("Search")))
                    .child(field_box(FieldSize::Large).child(bare_field().label("Find").placeholder("Find")))
            }),
            item(&["FieldLook::off"], "Off: keeps its place, is not typed in.", "", || wide().child(field().label("Name").value("app.log").off())),
            item(&["select_trigger"], "The box of a dropdown; the press comes from Select or Menu.", "", || line().child(select_trigger(FieldSize::Medium, ui("Default template"), "f3", Some(size::NAME_W), || false)).child(select_trigger(FieldSize::Small, ui("Gone"), "f4", None, || true))),
            item(&["head_picker"], "The dropdown of a panel's head that picks a saved set.", "", || line().child(head_picker(|| "Quiet production".into(), "Saved Scopes", "f8", || {}))),
            item(&["error_outline"], "A red line around a group of controls; takes no room.", "", || {
                let at = signal(0);
                let way = segments("Way", vec![segment(0, "Password", "f5"), segment(1, "Key", "f6")]).value(at).size(SegSize::Small).on_change(move |v| at.set(v));
                line().child(error_outline(way, || true))
            }),
        ],
    }
}

fn texts() -> Group {
    Group {
        id: "text",
        title: "Text",
        about: "Words by role. A color is a tone, not chosen where it is used.",
        items: vec![
            item(&["ui", "mono", "log_mono"], "A label on one line; data and code; a log line.", "", || line().child(ui("Log Space")).child(mono("cargo test")).child(log_mono("2026-12-22 10:07:10 INFO"))),
            item(&["note"], "Small text that wraps, in five tones.", "", || {
                wide().gap_1().child(note("Hint", NoteTone::Hint)).child(note("Muted", NoteTone::Muted)).child(note("Warn", NoteTone::Warn)).child(note("Error", NoteTone::Error)).child(note("Ok", NoteTone::Ok))
            }),
            item(&["note_line"], "A note on one line, cut with …", "", || wide().child(note_line("A line that is too long for the room it has is cut at the end of that room", NoteTone::Hint))),
            item(&["empty_state"], "Nothing here, and what can be done.", "", || wide().h(px(DEMO_H + DEMO_H)).child(empty_state("No Bookmarks yet", NoteTone::Hint, "x1", vec![btn("Add", "x2").on_press(|| {})]))),
            item(&["colored"], "A line with Syntax Color.", "", || view().child(colored("10:07:10 ERROR [main] code=42 \"card declined\"", font::TEXT_XS))),
            item(&["key_caps"], "A Shortcut, one cap per key: beside a row's label, in a sentence or a legend.", "", || line().child(key_caps("mod+shift+p")).child(key_caps("escape"))),
            item(&["key_hint"], "A row's key beside its label, plain and faint.", "", || line().child(ui("Open Files…")).child(key_hint("⌘O"))),
        ],
    }
}

fn headings() -> Group {
    Group {
        id: "headings",
        title: "Headings and labels",
        about: "What names a section, a panel, a control.",
        items: vec![
            item(&["heading"], "A form's section.", "", || view().child(heading("Connection"))),
            item(&["dialog_title"], "A dialog's title: the look of heading.", "", || view().child(dialog_title("Copy lines"))),
            item(&["section_head"], "A heading with an action at its end.", "", || wide().child(section_head("Port forwards", Some(link_btn("Add", "h1").on_press(|| {}))))),
            item(&["cap"], "A small muted caption: a group of a list, a column.", "", || view().child(cap("Fields"))),
            item(&["on_count"], "How many conditions are on, in a panel's head and a card's. held: kept, not applied now.", "", || view().gap_1().child(ui(on_count(2, None))).child(ui(on_count(2, Some("paused"))))),
            item(&["panel_head"], "A dock panel: name, summary, picker, action.", "", || wide().child(panel_head("Filter", "2 columns", None, Some(link_btn("Clear all", "h2").on_press(|| {}))))),
            item(&["panel_head_hinted"], "panel_head whose name has a tooltip that says more.", "", || wide().child(panel_head_hinted("Filter", "Narrows only the Focus below.", "h3", "2 columns", None, None))),
            item(&["dock_body"], "What stands under a panel_head. Its blocks are .in_dock(): one margin at the sides, one room over each.", "", || {
                wide().child(panel_head("Filter", "", None, None)).child(
                    dock_body()
                        .child(field().placeholder("A field").in_dock())
                        .child(list_row("h4").rounded().on_press(|| {}).in_dock().child(ui("A row that stands alone")))
                        .child(compact_card().in_dock().child(list_row("h5").on_press(|| {}).child(ui("A row in a card")))),
                )
            }),
            item(&["labelled"], "A label over its control.", "", || wide().flex_row().child(labelled("Name", field().words().label("Name")))),
            item(&["labelled_row"], "A label left of its control.", "", || wide().child(labelled_row("Name", size::NAME_SM_W / 2.0, field().words().label("Name")))),
        ],
    }
}

fn surfaces() -> Group {
    Group {
        id: "surfaces",
        title: "Cards and dialogs",
        about: "A surface with an edge. All stand on one surface: the same corners and ground.",
        items: vec![
            item(&["card"], "A card in a page.", "", || wide().child(card().child(heading("A plugin")).child(note("What it reads.", NoteTone::Hint)))),
            item(&["dialog_card", "dialog_foot"], "A dialog's card and its buttons.", "", || {
                view().child(dialog_card(size::DIALOG_SM).child(dialog_title("Delete prod-1?")).child(note("Its files stay on the server.", NoteTone::Hint)).child(dialog_foot(vec![btn("Cancel", "d1").on_press(|| {}), btn("Delete", "d2").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(|| {})])))
            }),
            item(&["dialog_head"], "The head of a dialog whose content scrolls or splits: a line below.", "", || wide().child(dialog_head("Compare Runs", Some("What it is for.")))),
            item(&["dialog_foot_bar"], "The foot of a form that scrolls over it: a line above.", "", || wide().child(dialog_foot_bar(vec![btn("Cancel", "d6").on_press(|| {}), btn("Add", "d7").primary(true).on_press(|| {})]))),
            item(&["compact_card"], "A card with no padding, around rows that reach its edges.", "", || wide().child(compact_card().child(list_row("d8").on_press(|| {}).child(ui("A row"))))),
            item(&["CardLook::width"], "compact_card at a width of its own.", "", || view().child(compact_card().width(DEMO_W).child(list_row("d18").on_press(|| {}).child(ui("A row"))))),
            item(&["accordion_card"], "A card of a dock that folds under its head: how many conditions are on, a × that clears them. locked: one that does not open.", "", || {
                let open = signal(vec!["level".to_string()]);
                wide().child(accordion_card("level", || "LEVEL".to_string(), open).ids("d9", "d10").conditions(|| 2, || false).clear("Clear LEVEL", "d11", || {}).body(|| view().px_2().child(note("What it holds.", NoteTone::Hint))))
                    .child(accordion_card("req", || "REQ".to_string(), open).ids("d19", "d20").locked(|| true, "over 1000 values", "Too many values to filter.", |_| {}).body(view))
            }),
            item(&["dialog_surface"], "dialog_card without padding: the pickers.", "", || view().child(dialog_surface(DEMO_W).h(px(DEMO_H)))),
            item(&["dialog", "dialog_with"], "The window layer and scrim around a card. with: the scrim's press differs from Esc.", "", || {
                let open = signal(false);
                view().child(btn("Open a dialog", "d3").on_press(move || open.set(true))).child(when(
                    move || open.get(),
                    move || dialog(size::DIALOG_TOP, Scrim::new(), move || open.set(false), dialog_card(size::DIALOG_SM).child(dialog_title("A dialog")).child(dialog_foot(vec![btn("Close", "d4").on_press(move || open.set(false))]))),
                ))
            }),
            item(&["message_bar"], "A notice that stays: what it says by its ground, and what can be done.", "", || {
                wide()
                    .gap_2()
                    .child(message_bar(MessageIntent::Info, "Deleted the Set.", "d12", vec![link_btn("Undo", "d13").on_press(|| {})]))
                    .child(message_bar(MessageIntent::Warning, "Connection lost. The list shows what was there then.", "d14", vec![btn("Retry now", "d15").on_press(|| {})]))
                    .child(message_bar(MessageIntent::Error, "This file could not be read.", "d16", vec![]))
            }),
            item(&["overlay_card", "overlay_field", "overlay_head", "overlay_row", "overlay_tag", "overlay_detail", "overlay_strip", "overlay_foot"], "The search overlay: field, headed rows, a strip and the keys.", "", || {
                let at = signal(0);
                let row = move |i: i32, t: &'static str| overlay_row(format!("d-ov-{i}"), ui(t), if i == 1 { RowLead::Indent } else { RowLead::Nothing }, move || at.get() == i, move || at.set(i)).child(overlay_tag("built in"));
                wide().child(
                    overlay_card(DEMO_W)
                        .child(overlay_field(Some(Lucide::TextSearch), bare_field().placeholder("Run a command…").label("Run a command"), Some(ui("in app.log"))))
                        .child(view().p_1().child(overlay_head("THEMES")).child(row(0, "Gruvbox")).child(row(1, "Gruvbox Dark Hard")).child(
                            overlay_row("d-ov-2", ui("app.log"), RowLead::Icon(Lucide::File), move || at.get() == 2, move || at.set(2)).child(overlay_detail("Follow · prod-2:/var/log/payments/checkout/2026")),
                        ))
                        .child(overlay_strip(ui("A sample of what is under the cursor")))
                        .child(overlay_foot(&[("↑↓", "choose"), ("↵", "run")], Some(ui("2 themes")))),
                )
            }),
            item(&["floating_card"], "A panel that floats over the window at its own size.", "", || floating_card(|| DEMO_W, || 80.0).child(note("The Log Terminal floats in one.", NoteTone::Hint))),
            item(&["hint_at"], "What a field being typed in says of itself, under it (ADR-0054).", "", || {
                let (anchor, open) = (element_ref(), signal(false));
                view().child(view().element_ref(&anchor).child(btn("Show a hint", "d24").on_press(move || open.set(!open.get_untracked())))).child(when(
                    move || open.get(),
                    move || hint_at(&anchor, "d25", "Only its name here changes; the file on disk keeps its name.", move || open.set(false)),
                ))
            }),
            item(&["note_at"], "A short note at the control it is about, with at most one button (ADR-0054). It takes no focus.", "", || {
                let (anchor, open) = (element_ref(), signal(false));
                view().child(view().element_ref(&anchor).child(btn("Say a note", "d17").on_press(move || open.set(true)))).child(when(
                    move || open.get(),
                    move || note_at(&anchor, Placement::Bottom, Align::Start, "d18", "No Editor is set.", Some(btn("Open Settings", "d19").on_press(move || open.set(false))), move || open.set(false)),
                ))
            }),
            item(&["question_at", "question_card"], "A question at the control that asks it (ADR-0054): the safe button has the focus.", "", || {
                let (anchor, open) = (element_ref(), signal(false));
                view().child(view().element_ref(&anchor).child(btn("Disconnect", "d20").on_press(move || open.set(true)))).child(when(move || open.get(), move || {
                    let keep = element_ref();
                    let buttons = vec![
                        btn("Cancel", "d21").face().on_press(move || open.set(false)).focusable(true).element_ref(&keep),
                        btn("Disconnect", "d22").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(move || open.set(false)),
                    ];
                    let about = vec![view().child(note("make is running in its shell and will be cut.", NoteTone::Muted))];
                    question_at(&anchor, Placement::Bottom, Align::Start, keep, move |_| open.set(false), question_card("d23", "Disconnect prod-2?", about, buttons))
                }))
            }),
            item(&["popover_card", "popover_at"], "A card that hangs under a control.", "", || {
                let (anchor, open) = (element_ref(), signal(false));
                view().child(view().element_ref(&anchor).child(btn("Open a popover", "d5").on_press(move || open.set(!open.get_untracked())))).child(when(
                    move || open.get(),
                    move || popover_at(&anchor, Placement::Bottom, Align::Start, sp::XS, move || open.set(false), popover_card(DEMO_W).child(view().px_3().child(note("Esc or a press outside closes it.", NoteTone::Hint)))),
                ))
            }),
        ],
    }
}

fn bars_and_rows() -> Group {
    Group {
        id: "rows",
        title: "Bars and rows",
        about: "Strips across a panel, and rows of a list.",
        items: vec![
            item(&["small_bar"], "28 pt. A head has its line below, on the dock's ground; a foot has it on top, on the muted ground.", "", || wide().child(small_bar(false).child(ui("Spans")))),
            item(&["small_toolbar"], "small_bar as a toolbar: its buttons are one Tab stop.", "", || {
                let toggle = ibtn(Lucide::PanelBottom, "Bottom View", "r1").size(BtnSize::Medium).appearance(Appearance::Transparent);
                wide().child(small_toolbar(true).child(live(toggle, false)))
            }),
            item(&["status_frame"], "The frame of every status bar: the docks, what shrinks, the note, what is kept.", "", || {
                let left = view().child(ui("Shrinks"));
                let width = BarWidth::new(computed(|| false));
                let right = view().child(ui(move || SharedString::from(format!("{:?}", width.tier()))));
                wide().child(status_frame("r4", signal(None::<u8>), [0, 1, 2], || false, signal(log_core::keymap::Keymap::default()).read_only(), width, Some(left), ui("Note"), Some(right)))
            }),
            item(&["bar_state", "bar_mark"], "The compact forms of a status bar's items: a state as dot and text or the dot alone, a status as its icon.", "", || {
                let full = computed(|| false);
                let compact = computed(|| true);
                let state = |form| bar_state(form, || SharedString::from("Live · prod-2"), theme().ok_text(), "r5");
                wide().child(view().flex_row().items_center().gap_3().child(state(full)).child(state(compact)).child(bar_mark(Lucide::ArrowDownToLine, "Following", theme().ok_text(), theme().ok_soft(), "r6")))
            }),
            item(&["share_row"], "A value with its share of the lines as a bar behind it; edged while what a press does is in force.", "", || {
                let (on, flip) = flag(true);
                let row = share_row("r-share", 0.6, move || on.get()).cursor_pointer().label("worker.queue").on_press(flip);
                wide().child(row.child(ui("worker.queue").flex_1()).child(ui("374"))).child(share_row("r-share-off", 0.14, || false).child(ui("db.pool").flex_1()).child(ui("52")))
            }),
            item(&["titles_row", "sort_title"], "Column titles over a list; one sorts by it.", "", || {
                let by = signal(0);
                wide().child(titles_row().child(sort_title(by, "NAME", Some(0), None, "r2")).child(sort_title(by, "COUNT", Some(1), Some(size::NAME_SM_W / 2.0), "r3")))
            }),
            item(&["row_end"], "The end of a row that turns into its buttons under the pointer or the focus; nothing in the row moves.", "", || {
                let (hot, flip) = flag(false);
                let actions = view().flex_row().child(ibtn(Lucide::Play, "Run", "r-end-run").size(BtnSize::Xs).in_row().on_press(|| {})).child(more_btn("More", "r-end-more").size(BtnSize::Xs).in_row().on_press(|| {}));
                wide().child(list_row("r-end").on_press(flip).child(ui("Press me").flex_1()).child(row_end(move || hot.get(), view().child(ui("3")), actions)))
            }),
            item(&["list_row", "ListRow::size"], "A row of a list: Small 22, Medium 26, Large 30 (a picker). The chosen one is tinted.", "", || {
                let at = signal(0);
                let row = move |i: i32, size: RowSize, t: &'static str| list_row(format!("r-row-{i}")).size(size).selected(move || at.get() == i).rounded().on_press(move || at.set(i)).child(ui(t));
                wide().child(row(0, RowSize::Small, "Small")).child(row(1, RowSize::Medium, "Medium")).child(row(2, RowSize::Large, "Large"))
            }),
            item(&["ListRow::passive", "ListRow::indent"], "Lights up but is not pressed, its controls are; content that starts under the names above.", "", || {
                let (on, flip) = flag(true);
                wide()
                    .child(list_row("r-pass").passive().rounded().dimmed(move || !on.get()).face().child(ui("A rule").flex_1()).child(switch("Rule", "r-pass-on").checked(on).on_change(move |_| flip())))
                    .child(list_row("r-in").inert().indent(sp::XXL).face().child(ui("Under a name")))
            }),
            item(&["ListRow::appearance", "ListRow::current"], "Sidebar: the dock's ground and a bar at the left of the chosen one; current moves the bar to the keyboard cursor.", "", || {
                let row = |id: &'static str| list_row(id).appearance(RowAppearance::Sidebar);
                wide().bg(theme().sidebar).child(row("r-side-1").selected(true).face().child(ui("Chosen"))).child(row("r-side-2").selected(true).current(false).face().child(ui("Ticked"))).child(row("r-side-3").current(true).face().child(ui("Cursor")))
            }),
            item(&["ListRow::disabled", "ListRow::dimmed", "ListRow::inert", "ListRow::grows", "ListRow::popup"], "Off; faint but pressed; shown and not pressed; two lines; opens a menu.", "", || {
                wide()
                    .child(list_row("r-off").disabled(true).on_press(|| {}).child(ui("Disabled")))
                    .child(list_row("r-dim").dimmed(true).on_press(|| {}).child(ui("Dimmed")))
                    .child(list_row("r-inert").inert().face().child(ui("Always shown")))
                    .child(list_row("r-two").grows().on_press(|| {}).child(view().child(ui("Two lines")).child(note("The row grows.", NoteTone::Hint))))
                    .child(list_row("r-pop").popup(false).on_press(|| {}).child(ui("Saved Scopes")))
            }),
            item(&["row_btn", "pressable"], "A row to press with its own content; the ground alone.", "", || wide().child(row_btn().h(px(size::ROW_H)).px_2().label("Open").on_press(|| {}).child(ui("Open Files…"))).child(pressable().p_2().label("Any").on_press(|| {}).child(ui("Anything that is pressed")))),
            item(&["disclosure_trigger"], "The head that folds a section; says expanded or collapsed.", "", || {
                let (open, flip) = flag(true);
                wide().child(disclosure_trigger(row_btn().h(px(size::ROW_H)).px_2().label("Advanced").on_press(flip), move || open.get()).child(ui("Advanced")))
            }),
            item(&["strip", "guide_line"], "A column's resize handle, and the line that follows the pointer.", "", || wide().h(px(DEMO_H)).relative().bg(theme().muted).child(strip(|| true)).child(guide_line("r4", || DEMO_W / 2.0, sp::XS, || DEMO_W / 2.0))),
            item(&["split_strip", "split_drag"], "A splitter between two parts: the guide line moves, the size is set when let go; a double click puts the usual one back.", "", || {
                let drag = split_drag(signal(None::<()>), signal(0.0f32), || ((), DEMO_W / 2.0), |_, start, dx| start + dx, |_, _| {});
                wide().h(px(DEMO_H)).relative().bg(theme().muted).child(split_strip(&drag, || {}).left(px(DEMO_W / 2.0)))
            }),
            item(&["drag_cursor"], "The pointer of a handle that is held, over the whole window: drag the strip.", "", || wide().h(px(DEMO_H)).relative().bg(theme().muted).child(Drag::new(nsh_core::Cursor::ColResize, || true, |_, _| {}, |_| {}).strip().left(px(DEMO_W / 2.0))).child(drag_cursor())),
        ],
    }
}

fn menus() -> Group {
    Group {
        id: "menus",
        title: "Menus and tooltips",
        about: "Rows of an nsh-base Menu, all on one base and one height, and the dark bubble.",
        items: vec![
            item(&["menu_row", "menu_sep", "menu_list", "menu_popup_style"], "An action: label, key, danger, bold for the default.", "", || {
                line().child(menu_of("Actions", || menu_list("m1").child(menu_row("Open", "⏎", false, true, "m2", || {})).child(menu_row("Rename", "F2", false, false, "m3", || {})).child(menu_sep()).child(menu_row("Delete", "⌫", true, false, "m4", || {}))))
            }),
            item(&["menu_row_with"], "An action with a second line that says what it does; a row off is dimmed.", "", || {
                line().child(menu_of("Add", || menu_list("m14").child(menu_row_with("Add Device…", "SSH, ADB or Browser", "", false, false, "m15", || {})).child(menu_row_with("Import", "Nothing to import", "", false, false, "m16", || {}).disabled(true))))
            }),
            item(&["menu_check_row"], "On or off; the menu stays open.", "", || {
                let (on, flip) = flag(true);
                line().child(menu_of("Columns", move || menu_list("m5").child(menu_check_row("Owner", move || on.get(), "m6", flip))))
            }),
            item(&["menu_choice_row"], "One of a few; a row off says why.", "", || {
                line().child(menu_of("Set", || menu_list("m7").child(menu_choice_row("Mine", "every Project", true, true, "m8", || {})).child(menu_choice_row("prod", "not connected", false, false, "m9", || {}))))
            }),
            item(&["tip", "tip_live", "tip_wrapped", "tip_bubble", "peek_bubble"], "One line; following a signal; the whole of a cut text; the bubble; a card of one width.", "tip is tip_live with a fixed text.", || {
                line()
                    .child(btn("tip", "m10").on_press(|| {}).tooltip(tip("One line")))
                    .child(btn("tip_live", "m11").on_press(|| {}).tooltip(tip_live(|| SharedString::from("Follows a signal"))))
                    .child(btn("tip_wrapped", "m12").on_press(|| {}).tooltip(tip_wrapped("A long text that the page cuts is shown whole here, on as many lines as it takes to read all of it.")))
                    .child(btn("tip_bubble", "m13").on_press(|| {}).tooltip(tip_bubble().child(ui("Any content").text_color(theme().background))))
                    .child(btn("peek_bubble", "m-peek").on_press(|| {}).tooltip(peek_bubble().child(ui("A card of values").text_color(theme().background))))
            }),
        ],
    }
}

fn menu_of(label: &'static str, list: impl Fn() -> View) -> View {
    view().child(menu().placement(Placement::Bottom).align(Align::Start).offset(Points(sp::XS)).popup_style(menu_popup_style(size::NAME_W)).trigger(btn(label, format!("menu-{label}")).face()).child(list()))
}

fn marks() -> Group {
    Group {
        id: "marks",
        title: "Marks",
        about: "Small shapes.",
        items: vec![
            item(&["icon", "more_dots"], "A Lucide icon in the text's color; the filled ⋯.", "", || line().child(icon(Lucide::Play, size::ICON)).child(icon(Lucide::Pin, size::ICON_LG)).child(more_dots(size::ICON))),
            item(&["brand_mark"], "The app's logo, in its own colors.", "", || line().child(brand_mark(size::ICON_LG * 3.0))),
            item(&["dot"], "A status dot.", "", || line().child(dot(theme().primary, size::DOT)).child(dot(theme().destructive, size::DOT)).child(dot(theme().warn_dot(), size::DOT_SM))),
            item(&["color_mark"], "The color a rule paints with; a state is a dot.", "dot is a state.", || line().child(color_mark(theme().primary)).child(color_mark(theme().warn_dot()))),
            item(&["drop_line"], "Where a dragged row would land: over or under it.", "", || wide().gap_2().child(view().relative().child(ui("Above")).child(drop_line(false))).child(view().relative().child(ui("Below")).child(drop_line(true)))),
            item(&["drop_edge"], "Where a dragged tab would land: before or after it.", "", || line().gap_2().child(view().relative().px_2().child(ui("Before")).child(drop_edge(false))).child(view().relative().px_2().child(ui("After")).child(drop_edge(true)))),
            item(&["edge_fade"], "The edge of a row of tabs that goes on behind it: left or right.", "drop_edge is where a drop lands.", || line().gap_2().child(view().relative().child(ui("Bookmarks 12")).child(edge_fade(false, theme().background))).child(view().relative().child(ui("Bookmarks 13")).child(edge_fade(true, theme().background)))),
            item(&["drag_card"], "What follows the pointer while dragging.", "", || line().child(drag_card(icon(Lucide::Pin, size::ICON)).child(ui("app.log")))),
            item(&["vsep", "spacer"], "A line between buttons; what pushes the rest to the end.", "", || wide().flex_row().items_center().child(ui("Left")).child(vsep()).child(ui("Next")).child(spacer()).child(ui("End"))),
            item(&["hsep"], "A thin line under a group of rows.", "", || wide().child(ui("Above")).child(hsep()).child(ui("Below"))),
            item(&["swatch_row"], "Colors to pick.", "", || {
                let at = signal(Some(0x3B82F6_u32)); // token-ok: a sample color
                view().child(swatch_row(&[0x3B82F6, 0xF59E0B, 0x10B981], &["Blue", "Amber", "Green"], size::ICON_LG, move || at.get(), "swatch", move |c| at.set(Some(c)))) // token-ok: sample colors
            }),
            item(&["loading_bar", "live_loading_bar"], "On the bottom edge of its parent: edge to edge, or inset in a field.", "", || {
                wide()
                    .gap_2()
                    .child(view().h(px(size::TAB_BAR_H)).relative().bg(theme().muted).child(loading_bar("bar-1", 40, 2, false, "Reading")))
                    .child(view().h(px(size::FIELD_H)).relative().bg(theme().muted).child(loading_bar("bar-2", 70, 2, true, "Searching")))
            }),
        ],
    }
}
