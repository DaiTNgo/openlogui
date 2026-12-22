---
name: nsh-behaviors
description: Build or review keyboard, focus, selection, popup, list, drag, undo and agent behavior of a log_nsh widget by the behavior model of ui-sdk, mapped onto nsh-base and nsh-core. Use when adding or changing a widget in crates/log_nsh (a picker, list, tab bar, tree, menu, Filter values, Bookmarks, Bottom View) or deciding whether a behavior already exists in nsh-base before writing it by hand.
---

# nsh behaviors

[ui-sdk](https://ui-sdk.dev) splits a widget into small **behaviors** (one tab stop and arrows, a highlight that moves through options, typeahead, selection with range and select-all, a popup with its dismissal and focus return, reorder by pointer and keyboard, focus recovery, undo of changes by source). Its code is TypeScript for the DOM and is not used here. What this skill borrows is the **vocabulary and the rules each behavior follows**, applied to Rust on nsh. See `NOTICE.md` for the source and licence.

## The rule that comes first (ADR-0047)

A widget is an `nsh-base` component unless a ticket names what nsh-base cannot do. nsh-base components already carry most behaviors (focus, arrows, disabled/selected/expanded state for screen readers, tooltip timing, `hit_slop`). The kit (`crates/log_nsh/src/kit/`) keeps only the look: tokens, sizes, Lucide icons. A hand-written behavior is an exception with a named gap, written where it lives. A gap is asked of nsh, not rebuilt here.

So the work is rarely "write a behavior". It is:

1. Name the behaviors the widget needs (the checklist below).
2. Find which nsh-base component gives each one: [references/behaviors.md](references/behaviors.md).
3. Use it. If none does, check the exceptions table in ADR-0047 and `.scratch/nsh-base-components/`, then write the gap down (a ticket in `.scratch/`) before hand-writing.

## Checklist: decide each in writing before code

Take these from ui-sdk's component spec step; they are where widgets go wrong.

- **Tab stop.** Is the group one Tab stop? Which item holds it when focus enters (selected, last, first enabled)?
- **Selection vs focus.** Does selection follow focus (tabs, radio, single select), or do arrows only move focus and Space/Enter select (multi list, Filter values, Bookmarks)?
- **Escape.** Who owns it? A popup closes on it; an edit in place leaves its value as it was; a field claims it only when there is something to clear.
- **Focus when a part leaves.** The focused row is removed or moved: focus goes to the next one, else the one before, never to the window.
- **Disabled.** A control that cannot act now but may hold focus is aria-disabled style (reachable, announced), not removed from focus.
- **Keys with no standard.** Pick one, follow WAI-ARIA APG / platform conventions (see memory "follow widely adopted standards"), and write which in the ADR or ticket.
- **RTL and platform.** Left/Right trade places in a right-to-left layout; the shortcut text follows the OS (ADR per-OS conventions).
- **Reasons and source.** Every change a user sees has a reason (press, navigation, select-all, drag, agent) and a source (user or agent). The source is what makes "Undo" and the agent note in the status bar possible (ADR-0025).
- **Agent.** What an agent may call, what needs the user, what it may never read: [references/agent-ready.md](references/agent-ready.md).

## Rules

- No behavior in a screen file that nsh-base gives. Keys, focus and state for screen readers arrive with the component, not as a separate task.
- No layout shift on hover or when a tab changes (Bottom View decision). Tests: `no_literals` stays green; compare screenshots before and after.
- Run only the tests of what changed (`cargo test --test <name>`); never `cargo build`/`check` (AGENTS.md). New files go into their feature folder (ADR-0048); run `scripts/check_layout.sh` before committing.
- Read the nsh-base source before relying on a behavior: `~/.cargo/registry/src/*/nsh-base-<version>/src/` (the version in `crates/log_nsh/Cargo.toml`). The module docs at the top of `roving.rs`, `listbox.rs`, `popup.rs`, `tree.rs` are the spec of what it does.
- A behavior this skill lists as "not verified" has not been looked up in nsh-base yet: look, then update the table.

## Related

- Official skills `nsh` and `nsh-design-guides` (installed in `.agents/skills/`): the API, coding guides and design rules. Use them for how nsh works; this skill adds the behavior vocabulary and log_nsh's own decisions. Where they disagree with an ADR here, the ADR wins for log_nsh.

- [references/behaviors.md](references/behaviors.md): each ui-sdk behavior, the nsh-base component or nsh code that covers it, and the gaps.
- [references/components.md](references/components.md): where to read what in the official `nsh` and `nsh-design-guides` skills, how log_nsh's `kit/` maps to their `ui` layer, the kit patterns (who owns the press, popups, what a wrapped component forwards), and the exceptions where log_nsh does not use nsh-base.
- [references/agent-ready.md](references/agent-ready.md): ui-sdk's agent model against the MCP Server (ADR-0023, ADR-0025, MCP parity tickets).
- `docs/adr/0047-*.md`, `docs/agents/add-a-feature.md`, `CONTEXT.md` (terms).
