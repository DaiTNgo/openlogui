//! The Widget Book: every builder of `kit/`, drawn by the builder itself, grouped by what it is for.
//! `log_nsh --widget-book` opens it in place of the app (debug builds only), and `--widget-book <group>` on one group. A builder that does the job of another
//! says so (`overlaps`), so the two are seen side by side. `tests/views/widget_book.rs` fails when one is missing here.

mod pages;

use crate::kit::tokens::{self, AppTheme};
use crate::kit::*;
use nsh_base::theme;
use nsh_core::element::desktop::window as app_window;
use nsh_core::element::set_color_scheme;
use nsh_core::platform::Appearance as Scheme;

const NAV_W: f32 = 200.0; // token-ok: the list of groups
const NAME_W: f32 = 230.0; // token-ok: the column of the names
const PAGE_MAX_W: f32 = 860.0; // token-ok: a reading width

/// One row of the book.
struct Item {
    /// The builders it shows; the first is the one to look for.
    names: &'static [&'static str],
    what: &'static str,
    /// The other way to the same thing, and how they differ; empty when there is none.
    overlaps: &'static str,
    show: fn() -> View,
}

/// The builders of one purpose.
struct Group {
    id: &'static str,
    title: &'static str,
    about: &'static str,
    items: Vec<Item>,
}

impl Group {
    /// How many of its builders have a second way.
    fn overlaps(&self) -> usize {
        self.items.iter().filter(|i| !i.overlaps.is_empty()).count()
    }
}

fn item(names: &'static [&'static str], what: &'static str, overlaps: &'static str, show: fn() -> View) -> Item {
    Item { names, what, overlaps, show }
}

/// The root of the Widget Book's window.
#[component]
pub fn WidgetBook() -> impl IntoElement {
    register_fonts();
    tokens::apply(themes::builtin_tokens().clone());
    effect(|| {
        let p = tokens::Palette::now();
        if p.has_theme() {
            untracked(|| bars::install(&p));
        }
    });
    // `--widget-book segments` opens on that group.
    let asked = std::env::args().nth(2);
    let shown = signal(pages::groups().iter().position(|g| asked.as_deref() == Some(g.id)).unwrap_or(0));
    let only_overlaps = signal(false);
    let scheme = signal("light");
    set_color_scheme(Scheme::Light);
    let ready = computed(tokens::landed);
    let content = move || dynamic(move || {
        if !ready.get() {
            return view();
        }
        // A color is read when an element is built: a flip of light and dark builds the book again.
        tokens::track();
        untracked(|| {
            view()
                .flex_1()
                .flex_row()
                .bg(theme().background)
                .text_color(theme().foreground)
                .child(nav(shown, only_overlaps, scheme))
                .child(dynamic(move || {
                    let (at, only) = (shown.get(), only_overlaps.get());
                    untracked(|| page(at, only))
                }))
        })
    });
    app_window().id("main").content(content)
}

fn nav(shown: Signal<usize>, only_overlaps: Signal<bool>, scheme: Signal<&'static str>) -> View {
    let total: usize = pages::groups().iter().map(Group::overlaps).sum();
    let appearance = segments("Appearance", vec![segment("light", "Light", "book-light"), segment("dark", "Dark", "book-dark")])
        .value(scheme)
        .size(SegSize::Small)
        .on_change(move |id| {
            scheme.set(id);
            set_color_scheme(if id == "dark" { Scheme::Dark } else { Scheme::Light });
        });
    let only = btn(format!("Only overlaps ({total})"), "book-only-overlaps")
        .appearance(Appearance::Subtle)
        .size(BtnSize::Small)
        .checked(only_overlaps)
        .on_press(move || only_overlaps.update(|o| *o = !*o));
    let mut list = view()
        .w(px(NAV_W))
        .flex_none()
        .py_2()
        .bg(theme().sidebar)
        .border_r(px(1.0))
        .border_color(theme().border)
        .child(view().px_2().pb_2().gap_2().child(heading("Widget Book")).child(appearance))
        .child(view().px_2().pb_2().flex_row().child(only));
    for (i, g) in pages::groups().into_iter().enumerate() {
        let overlaps = g.overlaps();
        let mut row = list_row_on(move || shown.get() == i).label(g.title).test_id(&format!("book-nav-{}", g.id)).on_press(move || shown.set(i)).child(ui(g.title).flex_1());
        if overlaps > 0 {
            row = row.child(chip(overlaps.to_string(), theme().warn_text(), theme().warn_soft()));
        }
        list = list.child(row);
    }
    list
}

fn page(at: usize, only_overlaps: bool) -> View {
    let Some(g) = pages::groups().into_iter().nth(at) else { return view() };
    let mut out = view().w_full().max_w(px(PAGE_MAX_W)).p_4().child(heading(g.title).test_id("book-title")).child(note(g.about, NoteTone::Hint).mt_1().mb_3());
    if only_overlaps && g.overlaps() == 0 {
        out = out.child(note("Nothing in this group is done twice.", NoteTone::Hint));
    }
    for i in g.items.into_iter().filter(|i| !only_overlaps || !i.overlaps.is_empty()) {
        out = out.child(row(i));
    }
    view().flex_1().min_w(px(0.0)).child(scroll().flex_1().min_h(px(0.0)).child(out))
}

fn row(i: Item) -> View {
    let mut about = view().w(px(NAME_W)).flex_none().gap_1();
    for n in i.names {
        about = about.child(mono(*n).text_xs().font_weight(FontWeight::SEMIBOLD));
    }
    about = about.child(note(i.what, NoteTone::Hint));
    if !i.overlaps.is_empty() {
        about = about.child(note(i.overlaps, NoteTone::Warn));
    }
    view()
        .flex_row()
        .gap_4()
        .py_3()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .test_id(&format!("book-{}", i.names[0]))
        .child(about)
        .child(view().flex_1().min_w(px(0.0)).items_start().gap_2().child((i.show)()))
}
