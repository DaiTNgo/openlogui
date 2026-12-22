#!/usr/bin/env bash
# Delete build artifacts nobody used for DAYS days (default 14) from the shared cargo
# target dirs, so they stop growing for ever. Cargo never removes old artifacts itself.
#
#   scripts/sweep_targets.sh          # 14 days
#   scripts/sweep_targets.sh 30       # 30 days
#   DRY_RUN=1 scripts/sweep_targets.sh   # only say how much would go
#
# Needs cargo-sweep:  cargo install cargo-sweep
set -euo pipefail

days="${1:-14}"
if ! command -v cargo-sweep >/dev/null 2>&1; then
  echo "cargo-sweep is not installed: cargo install cargo-sweep" >&2
  exit 1
fi

root="$(cd "$(dirname "$0")/.." && pwd)"

# "<target dir>|<project whose cargo metadata names it>". cargo-sweep takes a project path,
# not a target dir, and finds the target dir through cargo: so CARGO_TARGET_DIR is set per pair.
pairs=(
  "${LOG_NSH_TARGET:-$HOME/.cargo-targets.noindex/log_nsh}|$root/crates/log_nsh"
  "${LOG_GPUI_TARGET:-$HOME/.cargo-targets.noindex/log_gpui}|$root"
  "$HOME/.cargo-targets.noindex/log_core|$root"
  "$HOME/.cache/log_gpui/target|$root"
)
# The build slots of scripts/agent-cargo.sh (they hold both workspaces).
for d in "${AGENT_CARGO_ROOT:-$HOME/.cargo-targets.noindex/slots}"/slot-*/; do
  if [ -d "$d" ]; then pairs+=("${d%/}|$root/crates/log_nsh"); fi
done

flags=(--time "$days")
[ -n "${DRY_RUN:-}" ] && flags+=(--dry-run)

for pair in "${pairs[@]}"; do
  d="${pair%%|*}"; proj="${pair#*|}"
  [ -d "$d" ] || continue
  echo "== $d"
  CARGO_TARGET_DIR="$d" cargo sweep "${flags[@]}" "$proj" || echo "(skipped: $d)"
done
