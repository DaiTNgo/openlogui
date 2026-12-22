//! The `Highlights` handle on `Ws`: the Highlights panel's signals (the list of rules in force, New rule, a rule
//! being edited or recolored, the Template boxes), the Filter columns the rules are read against, and the
//! changes to the rules of the tab shown. Fields are `highlight/`'s; others read through the accessors and
//! write through the fns below (ADR 0048 R3).

use crate::highlight::paint::{ColInfo, Rule, rule_colors};
use log_core::hl_template::FormatKey;
use nsh_core::prelude::*;

/// Every signal of the Highlights panel; one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct Highlights {
    /// The Filter columns of the shown Log Space (the rules are read against them).
    pub(in crate::highlight) columns: Signal<Vec<ColInfo>>,
    /// The list of rules in force for the tab shown.
    pub(in crate::highlight) rules: Signal<Vec<Rule>>,
    /// New rule: its form shows, what is typed, the color picked, why it cannot be added.
    pub(in crate::highlight) new_open: Signal<bool>,
    pub(in crate::highlight) new_text: Signal<String>,
    pub(in crate::highlight) new_color: Signal<u32>,
    pub(in crate::highlight) new_err: Signal<String>,
    /// The rule whose condition is being edited in place, what its field
    /// holds, and why Enter could not take it.
    pub(in crate::highlight) editing: Signal<Option<u64>>,
    pub(in crate::highlight) edit_text: Signal<String>,
    pub(in crate::highlight) edit_err: Signal<String>,
    /// The rule whose swatches show under it, to pick another color.
    pub(in crate::highlight) recolor: Signal<Option<u64>>,
    /// Drop destination currently hovered during a rule drag: `(target_id, below)`.
    pub(in crate::highlight) drop_over: Signal<Option<(u64, bool)>>,
    /// The rule row under the pointer: it shows its grip.
    pub(in crate::highlight) hover: Signal<Option<u64>>,
    /// The rule just moved by keyboard, and the ref its grip takes to get focus back.
    pub(in crate::highlight) moved: Signal<Option<u64>>,
    pub(in crate::highlight) moved_ref: nsh_core::element::ElementRef,
    /// "Manage templates of ‹format›…": the format whose Highlight Templates
    /// Settings ▸ Log Formats is asked to show (Settings reads it, then sets it None).
    pub(in crate::highlight) manage: Signal<Option<FormatKey>>,
    /// The name box of "Save as new template…": it shows, what is typed, and why it was not taken.
    pub(in crate::highlight) save_open: Signal<bool>,
    pub(in crate::highlight) save_name: Signal<String>,
    pub(in crate::highlight) save_err: Signal<String>,
    /// "See differences" shows its panel.
    pub(in crate::highlight) diff_open: Signal<bool>,
    /// What the last paste skipped ("1 line skipped"), empty when nothing.
    pub(in crate::highlight) paste_note: Signal<String>,
}

/// What the View mirror ([`crate::view::actions::TabView`]) binds: the Filter columns.
#[derive(Clone, Copy)]
pub struct Mirror {
    pub columns: Signal<Vec<ColInfo>>,
}

impl Highlights {
    pub fn new() -> Self {
        Highlights {
            columns: signal(Vec::new()),
            rules: signal(Vec::new()),
            new_open: signal(false),
            new_text: signal(String::new()),
            new_color: signal(rule_colors()[0]),
            new_err: signal(String::new()),
            editing: signal(None),
            edit_text: signal(String::new()),
            edit_err: signal(String::new()),
            recolor: signal(None),
            drop_over: signal(None),
            hover: signal(None),
            moved: signal(None),
            moved_ref: nsh_core::element::element_ref(),
            manage: signal(None),
            save_open: signal(false),
            save_name: signal(String::new()),
            save_err: signal(String::new()),
            diff_open: signal(false),
            paste_note: signal(String::new()),
        }
    }

    /// The signals the View mirror binds.
    pub fn mirror(self) -> Mirror {
        Mirror { columns: self.columns }
    }

    /// The Filter columns of the shown Log Space.
    pub fn columns(self) -> ReadSignal<Vec<ColInfo>> {
        self.columns.read_only()
    }

    /// The list of rules in force for the tab shown.
    pub fn rules(self) -> ReadSignal<Vec<Rule>> {
        self.rules.read_only()
    }

    /// The color New rule starts with.
    pub fn new_color(self) -> ReadSignal<u32> {
        self.new_color.read_only()
    }

    /// New rule starts with `color`.
    pub fn set_new_color(self, color: u32) {
        self.new_color.set(color);
    }

    /// The format whose Templates Settings ▸ Log Formats is asked to show.
    pub fn manage(self) -> ReadSignal<Option<FormatKey>> {
        self.manage.read_only()
    }

    /// Settings showed the format asked for.
    pub fn clear_manage(self) {
        self.manage.set(None);
    }

    /// The name the "Save as new template…" box holds.
    pub fn set_save_name(self, name: String) {
        self.save_name.set(name);
    }

    /// A double click on a rule's condition: its field, holding it.
    pub fn start_edit(self, id: u64) {
        let Some(text) = self.rules.with_untracked(|v| v.iter().find(|r| r.id == id).map(|r| r.text.clone())) else { return };
        self.recolor.set(None);
        self.edit_text.set(text);
        self.edit_err.set(String::new());
        self.editing.set(Some(id));
    }

    /// Esc, or a press elsewhere: the rule stays as it was.
    pub fn cancel_edit(self) {
        self.editing.set(None);
        self.edit_err.set(String::new());
    }
}

impl Default for Highlights {
    fn default() -> Self {
        Self::new()
    }
}
