#!/usr/bin/env bash
# Scaffold a log_nsh feature folder (docs/agents/add-a-feature.md; ADR 0048; ticket log-nsh-layout/07).
# usage: scripts/new_feature.sh <name>     (lowercase, e.g. `timeline`)
# Writes crates/log_nsh/src/<name>/{mod,state,actions,cmds}.rs and prints the lines to add by hand.
# It never edits a shared file (lib.rs, ws/mod.rs, shell/registry.rs), so it never conflicts.
set -eu
cd "$(dirname "$0")/.."
name=${1:-}
case "$name" in ''|*[!a-z0-9_]*|[0-9_]*) echo "usage: $0 <name>  (lowercase letters, digits, _; starts with a letter)" >&2; exit 2;; esac
dir=crates/log_nsh/src/$name
[ -e "$dir" ] && { echo "refused: $dir already exists" >&2; exit 1; }
# CamelCase of the name: the handle type (`my_feature` -> `MyFeature`)
camel=$(echo "$name" | awk -F_ '{for(i=1;i<=NF;i++) printf "%s%s", toupper(substr($i,1,1)), substr($i,2)}')
title=$(echo "$name" | awk '{print toupper(substr($0,1,1)) substr($0,2)}' | tr _ ' ')
mkdir -p "$dir"

cat > "$dir/mod.rs" <<EOT
//! $title — <CONTEXT.md term, spelled as in CONTEXT.md>
//! Belongs here: <what this folder owns: the state it writes and the screens that show it>.
//! Not here: <a neighbour's thing> → \`view/\`; <a pure rule> → \`log_core\`.
//!
//! <A paragraph: what the user sees and does, the spec or ADR it follows.>

mod actions;
pub(crate) mod cmds;
mod state;

pub(crate) use actions::*;
pub use state::*;
EOT

cat > "$dir/state.rs" <<EOT
//! ${title}'s memory: its signals. A leaf: it imports no \`Ws\` (R1, R3).

use nsh_core::prelude::*;

/// The signals of $title (one field of [\`crate::ws::Ws\`]). Written only by \`actions.rs\`;
/// other folders read through the accessors.
#[derive(Clone, Copy)]
pub struct $camel {
    pub(in crate::$name) on: Signal<bool>,
}

impl $camel {
    pub fn new() -> Self {
        $camel { on: signal(false) }
    }

    /// Read-only, for other folders and screens.
    pub fn on(self) -> ReadSignal<bool> {
        self.on.read_only()
    }
}

impl Default for $camel {
    fn default() -> Self {
        Self::new()
    }
}
EOT

cat > "$dir/actions.rs" <<EOT
//! What $title does: the only writer of its signals (R3). Logic that needs no \`Ws\`
//! goes to a \`model.rs\` with unit tests (R8). A change Undo takes back goes through \`w.did(..)\`.

use crate::ws::Ws;

/// Flips the switch.
pub fn toggle(w: Ws) {
    w.$name.on.update(|v| *v = !*v);
}
EOT

cat > "$dir/cmds.rs" <<EOT
//! ${title}'s Commands for the Palette, the Keymap and MCP. Thin: each calls an action.

use crate::palette::Command;
use crate::ws::Ws;

pub fn commands() -> Vec<Command> {
    vec![Command::window("$name.toggle", "$title", "Toggle", |w: Ws| super::toggle(w))]
}
EOT

cat <<EOT
Created $dir/{mod,state,actions,cmds}.rs. Now, by hand (one line each, keep the lists sorted/grouped):

1. crates/log_nsh/src/lib.rs, in the feature block (L3):
     mod $name;

2. crates/log_nsh/src/ws/mod.rs, the field in \`struct Ws\` and the line in \`Ws::new\`:
     pub $name: crate::$name::$camel,
     $name: crate::$name::$camel::new(),

3. crates/log_nsh/src/shell/registry.rs, in \`commands()\` (the order there is the palette's order; a new feature goes after the last line):
     out.extend($name::cmds::commands());

4. scripts/feature_graph.py, its place in \`ORDER\` (above every feature it uses, below those that use it), and in ADR 0048 R11:
     "$name",

Then fill in the charter in $dir/mod.rs (the term must be in CONTEXT.md first) and run:
     scripts/check_layout.sh
If it has Undo, a page or a panel: see docs/agents/add-a-feature.md steps 5-6.
EOT
