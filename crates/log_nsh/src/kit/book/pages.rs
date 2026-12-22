//! The groups of the Widget Book. A builder goes in the group of its purpose, beside those it could be taken for.

use super::{Group, item};
use crate::kit::overlay::{menu_check_row, menu_choice_row, menu_list, menu_popup_style, menu_row, menu_sep, popover_at, tip, tip_bubble, tip_live, tip_wrapped};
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
    vec![button(), segmented(), switches(), chips(), fields(), texts(), headings(), surfaces(), bars_and_rows(), menus(), marks()]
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
            item(&["btn.size"], "Xs 20, Small 22, Medium 24, Row 26, Bar 28.", "", || {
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
            item(&["btn_face"], "The face inside a button nsh-base makes itself (a Menu's trigger).", "", || {
                line().child(btn_face(size::BTN_SM, size::BTN_XS).rounded_md().child(icon(Lucide::Columns3, size::ICON_SM).text_color(theme().muted_foreground)))
            }),
        ],
    }
}

fn segmented() -> Group {
    Group {
        id: "segments",
        title: "Segments",
        about: "One of a few that are always there; exactly one is on. Arrow keys move the choice.",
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
            item(&["field", "field_sm"], "In a form (28) and in a Settings row (26).", "", || {
                wide().gap_2().child(field().placeholder("/var/log/app.log").label("Path")).child(field_sm().placeholder("22").label("Port")).child(field().words().placeholder("A name, in sans").label("Name"))
            }),
            item(&["FieldLook::error_when", "message_slot"], "The error edge, and the line under it that keeps its room.", "", || {
                let (bad, flip) = flag(true);
                wide()
                    .gap_1()
                    .child(field().label("Port").error_when(move || bad.get()))
                    .child(message_slot("f1", move || bad.get().then(|| "The port is a number up to 65535".to_string()), || Some(("22 when empty".to_string(), theme().hint(), None))))
                    .child(link_btn("Flip the error", "f2").on_press(flip))
            }),
            item(&["field_box_on", "bare_field"], "A box around several things, and the field without an edge inside it.", "", || wide().child(field_box_on(|| true).child(icon(Lucide::Search, size::ICON_SM)).child(bare_field().label("Search").placeholder("Search")))),
            item(&["select_trigger"], "The box of a dropdown; the press comes from Select or Menu.", "", || line().child(select_trigger(ui("Default template"), "f3", Some(size::NAME_W), || false)).child(select_trigger(ui("Gone"), "f4", None, || true))),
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
            item(&["ui", "mono"], "A label on one line; data and code.", "", || line().child(ui("Log Space")).child(mono("2026-12-22 10:07:10 INFO"))),
            item(&["note"], "Small text that wraps, in five tones.", "", || {
                wide().gap_1().child(note("Hint", NoteTone::Hint)).child(note("Muted", NoteTone::Muted)).child(note("Warn", NoteTone::Warn)).child(note("Error", NoteTone::Error)).child(note("Ok", NoteTone::Ok))
            }),
            item(&["note_line"], "A note on one line, cut with …", "", || wide().child(note_line("A line that is too long for the room it has is cut at the end of that room", NoteTone::Hint))),
            item(&["empty_state"], "Nothing here, and what can be done.", "", || wide().h(px(DEMO_H + DEMO_H)).child(empty_state("No Bookmarks yet", NoteTone::Hint, "x1", vec![btn("Add", "x2").on_press(|| {})]))),
            item(&["colored"], "A line with Syntax Color.", "", || view().child(colored("10:07:10 ERROR [main] code=42 \"card declined\"", font::TEXT_XS))),
            item(&["key_cap"], "A key in a box.", "The start page writes its keys plain (kbd).", || line().child(key_cap("⌘K")).child(key_cap("N"))),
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
            item(&["panel_head"], "A dock panel: name, summary, action.", "", || wide().child(panel_head("Filter", "2 columns", Some(link_btn("Clear all", "h2").on_press(|| {}))))),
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
            item(&["dialog_surface"], "dialog_card without padding: the pickers.", "", || view().child(dialog_surface(DEMO_W).h(px(DEMO_H)))),
            item(&["dialog", "dialog_with"], "The window layer and scrim around a card. with: the scrim's press differs from Esc.", "", || {
                let open = signal(false);
                view().child(btn("Open a dialog", "d3").on_press(move || open.set(true))).child(when(
                    move || open.get(),
                    move || dialog(size::DIALOG_TOP, Scrim::new(), move || open.set(false), dialog_card(size::DIALOG_SM).child(dialog_title("A dialog")).child(dialog_foot(vec![btn("Close", "d4").on_press(move || open.set(false))]))),
                ))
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
            item(&["small_bar"], "28 pt, a line on top or below.", "", || wide().child(small_bar(false).child(ui("Spans")))),
            item(&["small_toolbar"], "small_bar as a toolbar: its buttons are one Tab stop.", "", || {
                let toggle = ibtn(Lucide::PanelBottom, "Bottom View", "r1").size(BtnSize::Medium).appearance(Appearance::Transparent);
                wide().child(small_toolbar(true).child(live(toggle, false)))
            }),
            item(&["titles_row", "sort_title"], "Column titles over a list; one sorts by it.", "", || {
                let by = signal(0);
                wide().child(titles_row().child(sort_title(by, "NAME", Some(0), None, "r2")).child(sort_title(by, "COUNT", Some(1), Some(size::NAME_SM_W / 2.0), "r3")))
            }),
            item(&["list_row_on"], "A row that can be the chosen one.", "", || {
                let at = signal(0);
                let row = move |i: i32, t: &'static str| list_row_on(move || at.get() == i).test_id(&format!("r-row-{i}")).label(t).on_press(move || at.set(i)).child(ui(t));
                wide().child(row(0, "app.log")).child(row(1, "db.log"))
            }),
            item(&["row_btn", "pressable"], "A row to press with its own content; the ground alone.", "", || wide().child(row_btn().h(px(size::ROW_H)).px_2().label("Open").on_press(|| {}).child(ui("Open Files…"))).child(pressable().p_2().label("Any").on_press(|| {}).child(ui("Anything that is pressed")))),
            item(&["disclosure_trigger"], "The head that folds a section; says expanded or collapsed.", "", || {
                let (open, flip) = flag(true);
                wide().child(disclosure_trigger(row_btn().h(px(size::ROW_H)).px_2().label("Advanced").on_press(flip), move || open.get()).child(ui("Advanced")))
            }),
            item(&["strip", "guide_line"], "A column's resize handle, and the line that follows the pointer.", "", || wide().h(px(DEMO_H)).relative().bg(theme().muted).child(strip(|| true)).child(guide_line("r4", || DEMO_W / 2.0, sp::XS, || DEMO_W / 2.0))),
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
            item(&["menu_check_row"], "On or off; the menu stays open.", "", || {
                let (on, flip) = flag(true);
                line().child(menu_of("Columns", move || menu_list("m5").child(menu_check_row("Owner", move || on.get(), "m6", flip))))
            }),
            item(&["menu_choice_row"], "One of a few; a row off says why.", "", || {
                line().child(menu_of("Set", || menu_list("m7").child(menu_choice_row("Mine", "every Project", true, true, "m8", || {})).child(menu_choice_row("prod", "not connected", false, false, "m9", || {}))))
            }),
            item(&["tip", "tip_live", "tip_wrapped", "tip_bubble"], "One line; following a signal; the whole of a cut text; the bubble.", "tip is tip_live with a fixed text.", || {
                line()
                    .child(btn("tip", "m10").on_press(|| {}).tooltip(tip("One line")))
                    .child(btn("tip_live", "m11").on_press(|| {}).tooltip(tip_live(|| SharedString::from("Follows a signal"))))
                    .child(btn("tip_wrapped", "m12").on_press(|| {}).tooltip(tip_wrapped("A long text that the page cuts is shown whole here, on as many lines as it takes to read all of it.")))
                    .child(btn("tip_bubble", "m13").on_press(|| {}).tooltip(tip_bubble().child(ui("Any content").text_color(theme().background))))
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
            item(&["dot"], "A status dot.", "", || line().child(dot(theme().primary, size::DOT)).child(dot(theme().destructive, size::DOT)).child(dot(theme().warn_dot(), size::DOT_SM))),
            item(&["vsep", "spacer"], "A line between buttons; what pushes the rest to the end.", "", || wide().flex_row().items_center().child(ui("Left")).child(vsep()).child(ui("Next")).child(spacer()).child(ui("End"))),
            item(&["swatch_row"], "Colors to pick.", "", || {
                let at = signal(Some(0x3B82F6_u32)); // token-ok: a sample color
                view().child(swatch_row(&[0x3B82F6, 0xF59E0B, 0x10B981], &["Blue", "Amber", "Green"], size::ICON_LG, move || at.get(), "swatch", move |c| at.set(Some(c)))) // token-ok: sample colors
            }),
            item(&["loading_bar"], "On the bottom edge of its parent: edge to edge, or inset in a field.", "", || {
                wide()
                    .gap_2()
                    .child(view().h(px(size::TAB_BAR_H)).relative().bg(theme().muted).child(loading_bar("bar-1", 40, 2, false, "Reading")))
                    .child(view().h(px(size::FIELD_H)).relative().bg(theme().muted).child(loading_bar("bar-2", 70, 2, true, "Searching")))
            }),
        ],
    }
}
