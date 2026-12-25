# Add a feature to log_nsh

The order of the steps, each with the file and a real snippet. The rules are in
[ADR 0048](../adr/0048-log-nsh-is-vertical-slices-in-a-layered-modular-monolith.md) (R1-R15); this page is where
you touch what. Start with `scripts/new_feature.sh <name>`: it writes steps 2, 3, 5 and 7 as compiling skeletons and
prints the shared-file lines of steps 4 and 7. Never run `cargo build`/`check` ([AGENTS.md](../../AGENTS.md)).

Worked example: **Compare** (`crates/log_nsh/src/compare/`), a feature with state, actions, a page and a tab. Where it
has no example of a step (Undo, registry), the step points at the feature that does.

## 1. The `CONTEXT.md` term

Add the term to `CONTEXT.md` first (the `**Compare**:` entry, `CONTEXT.md` line ~540). The folder is named after
it; no term belongs to two folders (`check_charters.py` fails on it).

## 2. The folder and its charter (R14)

`crates/log_nsh/src/compare/mod.rs` starts with three `//!` lines, then the surface only (private `mod`, `pub use`,
entry fns; no logic):

```rust
//! Compare — Compare tab (Runs of a log side by side).
//! Belongs here: the Compare tab, its picker, the Runs and the diff engine.
//! Not here: the Main View's rows → `view/`; Runs of a Live Log Space → `live/`.
```

Declare it in `lib.rs` in the feature block (`mod compare;`, line 40). Dependencies go down only: `shell` →
features → `ws` → `kit` → `log_core` (R1); two features that need each other: move the shared part down (R11). Give the folder its place in `ORDER` in
`scripts/feature_graph.py` and in R11: it may use only the features after it.

## 3. `state.rs`: signals, private, a leaf (R3)

Signals are `pub(in crate::<feature>)`; other folders get a `ReadSignal` accessor. No `Ws` import in this file
(`compare/state.rs:95-111`):

```rust
#[derive(Clone, Copy)]
pub struct Compares {
    pub(in crate::compare) specs: Signal<Vec<CompareSpec>>,
    pub(in crate::compare) tabs: Signal<BTreeMap<u64, Tab>>,
}
impl Compares {
    pub fn specs(self) -> ReadSignal<Vec<CompareSpec>> { self.specs.read_only() }
}
```

The handle is `Copy` (it holds signals), with a `new()`. Tab/ephemeral types (`Tab`, `Phase`, `Pane`) sit here too.

## 4. Its handle in `Ws`

`ws/mod.rs`: one field in `struct Ws` and one line in `Ws::new` (`ws/mod.rs:101-102` and `:201`):

```rust
pub cmp: crate::compare::Compares,          // struct Ws
cmp: crate::compare::Compares::new(),       // Ws::new
```

One field per feature, never the feature's loose signals (`marks: crate::marks::Marks` is the model to copy).

## 5. `actions.rs`: the one writer, and Undo

`compare/actions.rs` holds every write to `w.cmp.*` from `open` (line 30) on:

```rust
pub fn open(w: Ws, spec: CompareSpec) {
    let id = spec.id;
    w.cmp.specs.update(|v| v.push(spec));
    w.show_page(Page::Compare(id));
}
```

Other features call `compare::open`; they never `.set()` your signals (it does not compile). A change that ⌘Z takes
back says so with `w.did(text, undo)` (`ws/toast.rs:101`), which takes `impl Into<ws::Undo>`.

**Undo type and variant** (R6; copy `commands/undo.rs`, 28 lines, or `marks/undo.rs`):

```rust
// <feature>/undo.rs
#[derive(Clone, PartialEq)]
pub enum Undo { Files(Vec<(PathBuf, Option<String>)>) }
impl Undo { pub fn put_back(self, w: Ws) { /* write through your own actions */ } }
impl From<Undo> for crate::ws::Undo { fn from(u: Undo) -> Self { crate::ws::Undo::Commands(u) } }
```

then in `ws/undo.rs`: a variant (`Commands(crate::commands::Undo),` line 15) and an arm in `put_back_step`
(`Undo::Commands(u) => u.put_back(self),` line 48). And `mod undo; pub use undo::Undo;` in your `mod.rs`.

## 6. A page or a panel

Only if the feature has one. `ws/ids.rs` owns the ids (`Page`, `Panel`); adding a variant makes the compiler list
the matches to complete. For `Page::Compare(u64)`:

- `ws/ids.rs:24` the variant, and its arms in `label` (35) and `test_id` (44);
- `shell/page.rs:13` the route: `Page::Compare(id) => crate::compare::view::page(w, id),`;
- the tab name, `spaces/tab_bar.rs:159` (`compare::label`); closing, `spaces/show.rs:194,226`;
- `mcp/get_state.rs:61` the name MCP reports; `shell/status_bar.rs:17` and `shell/right_dock.rs:59` if the docks hide
  on that page.

A `Panel` of the right dock: the variant in `ws/ids.rs`, its arms there (`label`, `icon`, `tip`, `button_id`), the
entry in `Panel::FOOTER`, and its draw in `shell/right_dock.rs`. The screen itself is in your folder (`view.rs`,
`panel.rs`, named by CONTEXT words, no `_ui`/`_tab` suffix) and exposes `page(w, id)` or `panel(w)` from `mod.rs`.
A panel is `kit::panel_head` over `kit::dock_body`, and each block in it is `.in_dock()`: no margins of its own.

A screen reads signals and calls actions; it writes no signal. Effects that run once at start are an `install(w)` in
`mod.rs` (`compare/mod.rs:36`) called from `lib.rs:197`.

## Widgets: from `kit/`, never your own

A page is built from `kit/` (ADR-0047). Do not draw a button, field, note, chip, card or heading, and do not give one its own size; a look the kit lacks is added to the kit. See them all, grouped by purpose, with `log_nsh --widget-book [group]` (debug build); look there before adding one, and add a new builder to `kit/book/pages.rs` (a test asks for it).

| To show | Use |
|---|---|
| a button of any look, a menu's trigger | `btn(label, id)` + `.appearance` `.tone` `.size` `.shape` `.icon` `.disabled` `.on_press` / `.face`; `.primary(true)` for the main one |
| an icon button; an inline link | `ibtn(icon, name, id)`; `link_btn(label, id)`: both are a `Btn`, with the same props |
| something on or off: a filter, a pill of a list | the same button with `.checked(..)`; `.shape(Shape::Circular)` for the pill |
| one of a few | `segments(name, vec![segment(value, label, id)])` + `.value` `.on_change` |
| exactly one of a list that grows | the same with `.shape(Shape::Circular)`: pills that wrap; arrow keys choose each one they pass |
| exactly one of many | `dropdown(name, id, vec![segment(..)])` + `.value` `.on_change` |
| a key | `key_caps(stroke)`, one cap per key: a row of the palette, a sentence, a legend. `key_hint` for a quiet list (Start page) |
| a switch or a tick, with its text | `switch(name, id)`, `checkbox(name, id)` + `.checked` `.label` `.on_change` (one Tab stop) |
| a text field | `field`, `field_sm`, `bare_field` + `.error_when` `.words` |
| a dropdown, a menu's choice | `select_trigger`, `menu_choice_row` |
| a tag | `chip`, `removable_chip` |
| small text; an error that must not move what follows | `note`, `note_line`; `message_slot` |
| nothing here | `empty_state` |
| a heading, a labelled control | `heading`, `dialog_title`, `section_head`, `labelled_row`, `labelled` |
| a card, a popover's, a dialog's | `card`, `popover_card`, `dialog_card` + `dialog_foot` |

Another look is a prop, another behavior is another component; prop names follow Fluent UI v9.

On a kit component write only props and placement (margins, `flex_1`, `w_full`, `self_*`…), never a size, padding, color or font: `tests/views/props_only.rs` counts them.

A fixed height of a box with text is `px(size::text_h(size::ROW_H))`, never the bare constant: it grows with the text size.

Something that cannot be done is `.disabled(..)`, not only painted dim. A list row with its own content is `row_btn()`; one that is chosen, folds or opens a menu says so (`says_selected`, `disclosure_trigger`, `says_popup`). `tests/views/no_own_looks.rs` counts what a feature draws by hand; a new file may have none.

### The next step

What needs the user next shows where they acted, not in the status bar or a dialog (ADR 0054): `kit/overlay.rs` has `question_at` for a short question at a control, `note_at` for why a press did nothing (with the button that goes on), `hint_at` under a field. A Command with nothing to do now says why through `Command::refuses`.

A native menu goes through `native_menu(w.root, ..)` in `kit/overlay.rs`: opened under the row it was asked on, it closes when that row is made again. Its items hold an id, not a place in a list.

### Hints

A grey line is added only where it tells the user something they would otherwise get wrong. It stays only if it says one of:

1. what is lost, sent, stored or exposed, and it cannot be seen another way;
2. a syntax nobody can guess (`{name}`, `%{TOKEN:field}`);
3. in an empty place, the next step;
4. a state now (`Set by ADB_SERVER_SOCKET`, `Not connected`).

It goes if it repeats the title or label, says what a control does that the control shows by itself, or lists common keys (↑↓, Enter, Esc). A line that stays is one sentence and is never cut: it wraps (`note`; a `note_line` that can be cut has a `tip_wrapped`). Words that move to a tooltip sit on something the keyboard reaches.

## 7. `cmds.rs` and one line in `shell/registry.rs` (R4, R5)

`cmds.rs` is thin: `commands() -> Vec<Command>` that call actions (`marks/cmds.rs:12`):

```rust
pub fn commands() -> Vec<Command> {
    let win = |id: &'static str, group: &'static str, title: &'static str, key: &'static str, run: fn(Ws)| Command { key: key.into(), log_only: true, ..Command::window(id, group, title, run) };
    vec![ win("marker.add", "Marker", "Add", "m", |w| w.mark_here(None)), /* ... */ ]
}
```

`Command::window` acts on the window, `Command::view` takes a `&Ctx` and returns JSON (Palette, Keymap and MCP all
call it). Then **one line** in `shell/registry.rs::commands()`, the only list of all features:

```rust
out.extend(marks::cmds::commands());
```

The order of the list is the order "All commands" shows (and `tests/registry_order.txt` pins it), so a new feature
goes after the last line; the palette's own commands have no list any more (`palette::builtin` is gone). Two
branches adding a feature add different lines and merge cleanly.

A menu item needs a line in `tests/menu_items.txt` that names the Command an agent runs for the same, or says why
only the user may do it (`tests/terminal_commands/menu_parity.rs` fails without).

## 8. `store.rs` (R7), if it keeps a file

Disk only in `store.rs` (or `log_core`): `commands/store.rs`, `log_core/src/formats/store.rs`, `spaces/store.rs` are the models. A config file is read and written through `log_core::files::config_file::ConfigFile`, never with `std::fs`: a damaged one is kept, a line of a `.tsv` it does not know stays (`.lines`), a newer version's is not written over (`.version`).
The state loads through it at start and actions call it to save.

## 9. Tests (R9)

- Pure logic: `#[cfg(test)] mod tests` in the file, no `Ws`.
- A screen or a flow: `crates/log_nsh/tests/<binary>/<feature>_*.rs`, plus one `mod` line in that binary's
  `main.rs` (`tests/views/main.rs:25`, `mod compare_runs_ui;`). Pick the binary by the README table
  ("Which test binary proves which feature folder", `crates/log_nsh/README.md`): `views` for screens, `live` for
  Live, `devices_files` for Devices and files, `terminal_commands` for Terminal, `mcp_otel` for MCP/OTel, `perf` for
  costs. Add the row for your folder there.
- Run only these: `cargo test -p log_nsh --test views compare_runs_ui`. Not the whole suite, not `cargo build`.

## 10. The guards

```
scripts/check_layout.sh      # top of src/, suffix names, depth, feature graph and order (R1, R11), charters (R14), module order of log_core
python3 scripts/check_charters.py
```

No cargo. Known violations are in `scripts/layout_allowlist.txt`; a new one is not added there, it is fixed.

## Model vs actions (R3 / R8)

The rule: **what can be tested without a `Ws` does not live in `actions.rs` or a screen.** It goes to `model.rs` (or
a domain-named file), where a unit test needs no window and the work can go off the UI thread.

Before (illustrative: the shape the rule forbids): the rule is written inline in the action, so the only way to test it is to build a window.

```rust
// marks/actions.rs
Some(id) => self.change_kept("Added to a bookmark", |k| {
    if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
        b.rows.extend_from_slice(rows);   // merge: sort and drop duplicates
        b.rows.sort_unstable();
        b.rows.dedup();
    }
    k.last = Some(id);
}),
```

After: the merge is a pure function with its own test; the action only says what to change and shows the toast
(`merge_rows` is real, `marks/selection.rs:23`, called at `marks/actions.rs:106`; the test is the kind to add):

```rust
// marks/selection.rs   (no Ws)
pub(super) fn merge_rows(into: &mut Vec<usize>, more: &[usize]) {
    into.extend_from_slice(more);
    into.sort_unstable();
    into.dedup();
}
#[cfg(test)]
mod tests {
    #[test]
    fn merge_keeps_rows_sorted_and_unique() {
        let mut r = vec![3, 7];
        super::merge_rows(&mut r, &[7, 1]);
        assert_eq!(r, [1, 3, 7]);
    }
}

// marks/actions.rs   (needs Ws)
merge_rows(&mut b.rows, rows);
```

Test: could this function run in a `#[test]` with no `Ws`? Then it is not an action. If another crate or feature
needs it, it moves down again, to `log_core` (R15).

## Checklist

- [ ] `CONTEXT.md` term, folder, charter (3 `//!` lines)
- [ ] `state.rs` leaf, `pub(in crate::<f>)` signals, `ReadSignal` accessors
- [ ] one field in `Ws` + `Ws::new`
- [ ] `actions.rs` is the only writer; pure logic in `model.rs`
- [ ] Undo type + `ws::Undo` variant + arm (if it has undo)
- [ ] `Page`/`Panel` variant and routes (if it has a page or panel)
- [ ] `cmds.rs` + one line in `shell/registry.rs`
- [ ] tests in the binary the README table names, `mod` line in its `main.rs`
- [ ] `scripts/check_layout.sh` passes
