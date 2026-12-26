//! The one frame of every status bar (ADR-0050): `[docks] │ [left, shrinks] ── spacer ── note [right, kept]`.

use super::*;
use log_core::keymap::{Command, Keymap};
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

/// The status bar of the test id `id`: the three left dock buttons (none in a window with no left dock: `panels` None), then `left`, then `note` and `right` at
/// the far end. A press on a dock button shows its panel in `open`, or closes the one that shows; `panels`
/// are the values for Log Spaces, Devices and Commands.
///
/// `left` and `right` are plain views holding the region's items; the frame gives them their row and says
/// which one shrinks: `left` is cut when the bar is narrow, `right` never is, and `note` shrinks by its own
/// rule. A separator stands before `left` only.
///
/// A note with a button outranks the state (ADR-0050): the items read that from `width`
/// ([`BarWidth::yields`]), and such a note keeps the width of its buttons, so `left` is what is cut.
///
/// `width` gets the bar's own measured width (ADR-0050), and the items of `left` and `right` read its tier.
/// The bar's width comes from its parent, never from its items, so a tier cannot change the width it came from.
pub(crate) fn status_frame<P: Copy + PartialEq + 'static>(
    id: &'static str,
    open: Signal<Option<P>>,
    panels: Option<[P; 3]>,
    // The dock is asked for and not on screen: no button is on, and a press shows it.
    hidden: impl Fn() -> bool + Copy + 'static,
    keymap: ReadSignal<Keymap>,
    width: BarWidth,
    left: Option<View>,
    note: impl IntoElement,
    right: Option<View>,
) -> nsh_base::ToolbarElement {
    let dock = |p: P, path: nsh_icon::Icon, label: &'static str, id: &'static str, command: Command| {
        let shows = move || open.get() == Some(p) && !hidden();
        dock_btn(path, label, id, shows).command(keymap, command).on_press(move || open.set(if shows() { None } else { Some(p) }))
    };
    let mut bar = small_toolbar(true)
        .accessibility_label("Status Bar")
        .test_id(id)
        .on_layout(move |b: &Bounds<Points>| width.measured(b.size.width.0));
    let docks = panels.is_some();
    if let Some([spaces, devices, commands]) = panels {
        bar = bar
            .child(dock(spaces, Lucide::Layers, "Log Spaces", "dock-spaces", Command::ShowLogSpaces))
            .child(dock(devices, Lucide::Server, "Devices", "dock-devices", Command::ShowDevices))
            .child(dock(commands, Lucide::ListVideo, "Commands", "dock-commands", Command::ShowCommands));
    }
    // For a harness, which resizes the window and reads the tier here; not said in a release build.
    #[cfg(debug_assertions)]
    {
        bar = bar.accessibility_value(move || Some(nsh_core::AccessibilityValue { text: Some(format!("{:?}", width.tier()).into()), ..Default::default() }));
    }
    if let Some(left) = left {
        // Full height, so that only the sides are cut, not a focus ring above or below.
        if docks {
            bar = bar.child(vsep());
        }
        bar = bar.child(left.h_full().flex_row().items_center().gap_1().min_w(px(0.0)).flex_shrink(1.0).overflow_hidden());
    }
    bar = bar.child(spacer()).child(note);
    if let Some(right) = right {
        bar = bar.child(right.flex_none().flex_row().items_center().gap_1());
    }
    bar
}
