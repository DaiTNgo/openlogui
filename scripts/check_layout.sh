#!/usr/bin/env bash
# Cheap layout guard for crates/log_nsh/src (ADR 0048 R1, R7, R10, R11, R13-R15; ticket log-nsh-layout/06).
# No cargo. Known violations: scripts/layout_allowlist.txt. Report-only checks print a count and do not fail.
set -u
cd "$(dirname "$0")/.."
SRC=crates/log_nsh/src
ALLOW=scripts/layout_allowlist.txt
fail=0
bad() { echo "FAIL: $*"; fail=1; }
allowed() { grep -Eq "^file: $1([[:space:]]|\$)" "$ALLOW" 2>/dev/null; }

# R10: only lib.rs / main.rs at the top
for f in "$SRC"/*.rs; do
  case "$(basename "$f")" in lib.rs|main.rs) ;; *) bad "R10: $f at the top of src/ (put it in its area folder, ADR 0048)";; esac
done

# R10: no suffix names
while IFS= read -r f; do
  rel=${f#"$SRC"/}
  allowed "$rel" || bad "R10: $rel uses a _ui/_tab/_pane/_cmds/_store suffix"
done < <(find "$SRC" -type f \( -name '*_ui.rs' -o -name '*_tab.rs' -o -name '*_pane.rs' -o -name '*_cmds.rs' -o -name '*_store.rs' \) | sort)

# no non-.rs files under src/
while IFS= read -r f; do bad "non-.rs file under src/: ${f#"$SRC"/}"; done < <(find "$SRC" -type f ! -name '*.rs' | sort)

# R13: no utils/helpers/common/shared/misc folders
while IFS= read -r d; do bad "R13: folder ${d#"$SRC"/}"; done < <(find "$SRC" -type d \( -name utils -o -name helpers -o -name common -o -name shared -o -name misc \) | sort)

# R15: depth at most feature/role/
while IFS= read -r d; do bad "R15: ${d#"$SRC"/} is deeper than feature/role/"; done < <(find "$SRC" -mindepth 3 -type d | sort)

# R2 (amendment 2026-12-21): methods on `Ws` live only in ws/; a feature exposes free fns taking `w: Ws`
while IFS= read -r f; do
  bad "R2: ${f#"$SRC"/} has an impl Ws block outside ws/ (write free fns taking w: Ws)"
done < <(grep -rlE '^[[:space:]]*impl(<[^>]*>)?[[:space:]]+(crate::ws::)?Ws[[:space:]]*(\{|where)' --include='*.rs' "$SRC" | grep -v "^$SRC/ws/" | sort)

# report-only until ticket 05 makes sub-modules private and ticket 07/09 move disk access
pubmod=$(grep -lE '^[[:space:]]*pub mod ' "$SRC"/*/mod.rs 2>/dev/null | wc -l | tr -d ' ')
echo "report-only (R3, ticket 05): $pubmod feature mod.rs files declare 'pub mod'"
fsfiles=$(grep -rl 'std::fs' --include='*.rs' "$SRC" | grep -v '/store\.rs$' | wc -l | tr -d ' ')
echo "report-only (R7): $fsfiles files outside store.rs use std::fs"

echo "--- feature_graph.py"
python3 scripts/feature_graph.py | sed -n '/^$/,$p' || true
python3 scripts/feature_graph.py >/dev/null || fail=1
echo "--- check_charters.py"
python3 scripts/check_charters.py || fail=1

if [ "$fail" = 0 ]; then echo "check_layout: ok"; else echo "check_layout: FAIL"; fi
exit "$fail"
