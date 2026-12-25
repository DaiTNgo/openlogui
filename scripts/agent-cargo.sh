#!/usr/bin/env bash
# Run a command in one of a few build slots, so agents in different worktrees build
# and test at the same time instead of queuing on one target dir's lock (macOS).
#
#   scripts/agent-cargo.sh cargo nextest run --test views
#   ../../scripts/agent-cargo.sh cargo nextest run --test views   # from crates/log_nsh
#
# A slot is a CARGO_TARGET_DIR that one command at a time holds. A worktree gets the
# slot it used last when that one is free, so its incremental builds are reused.
# With every slot taken, the command waits for one. A new slot starts as an APFS
# clone of the shared target dir, so third-party crates are not built again.
#
# Cargo never deletes old builds, and every worktree builds this repo's crates
# anew. So a slot that changes worktree first drops its incremental data and this
# repo's builds (third-party crates stay), and so do all idle slots when the disk
# runs low.
#
#   AGENT_CARGO_MIN_FREE_GB  free disk under which idle slots are cleaned (50)
#   AGENT_CARGO_SLOTS  number of slots (3)
#   AGENT_CARGO_ROOT   where the slots are (~/.cargo-targets.noindex/slots)
#   AGENT_CARGO_SEED   target dir a new slot is cloned from
#                      (~/.cargo-targets.noindex/log_gpui); empty: start cold
#   CARGO_BUILD_JOBS, NEXTEST_TEST_THREADS   per slot (cores / slots)
set -euo pipefail

if [ $# -eq 0 ]; then
  echo "usage: $0 <command> [args...]    e.g. $0 cargo nextest run --test views" >&2
  exit 2
fi

# Already inside a slot: taking a second one could wait for ever.
[ -n "${AGENT_CARGO_SLOT:-}" ] && exec "$@"

command -v lockf >/dev/null 2>&1 || { echo "agent-cargo: needs lockf (macOS)" >&2; exit 1; }

slots="${AGENT_CARGO_SLOTS:-3}"
root="${AGENT_CARGO_ROOT:-$HOME/.cargo-targets.noindex/slots}"
seed="${AGENT_CARGO_SEED-$HOME/.cargo-targets.noindex/log_gpui}"
mkdir -p "$root"

tree="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

# A worktree outside the main checkout does not see its .cargo/config.toml
# (git-ignored: local certs and DEVELOPER_DIR), so copy it, as cargo-env.sh does.
if common="$(git rev-parse --git-common-dir 2>/dev/null)"; then
  main="$(cd "$common/.." && pwd)"
  if [ ! -f "$tree/.cargo/config.toml" ] && [ -f "$main/.cargo/config.toml" ]; then
    mkdir -p "$tree/.cargo" && cp "$main/.cargo/config.toml" "$tree/.cargo/config.toml"
  fi
fi

owner() { cat "$root/slot-$1.owner" 2>/dev/null || true; }

# The order to try: the slot this tree used last, then unused ones, then the one
# unused for longest.
order() {
  local n
  for n in $(seq 1 "$slots"); do [ "$(owner "$n")" = "$tree" ] && echo "$n"; done
  for n in $(seq 1 "$slots"); do [ -z "$(owner "$n")" ] && echo "$n"; done
  for n in $(seq 1 "$slots"); do
    [ -n "$(owner "$n")" ] && [ "$(owner "$n")" != "$tree" ] &&
      echo "$(stat -f %m "$root/slot-$n.owner") $n"
  done | sort -n | cut -d' ' -f2
  return 0
}

slot=""
waiting=""
while [ -z "$slot" ]; do
  for n in $(order); do
    exec 9>>"$root/slot-$n.lock"
    if lockf -s -t 0 9; then slot="$n"; break; fi
    exec 9>&-
  done
  if [ -z "$slot" ]; then
    [ -n "$waiting" ] || echo "agent-cargo: all $slots slots are busy, waiting..." >&2
    waiting=1
    sleep 5
  fi
done

dir="$root/slot-$slot"

# Only for a slot whose lock is held: deletes what Cargo can build again from
# this repo alone.
clean_slot() { rm -rf "$1"/debug/incremental "$1"/debug/build/log_* || true; }

prev="$(owner "$slot")"
if [ -n "$prev" ] && [ "$prev" != "$tree" ] && [ -d "$dir" ]; then
  echo "agent-cargo: slot $slot was ${prev##*/}'s, dropping its builds of this repo..." >&2
  clean_slot "$dir"
fi
echo "$tree" >"$root/slot-$slot.owner"

min_free="${AGENT_CARGO_MIN_FREE_GB:-50}"
free="$(df -Pk "$root" | awk 'NR==2 {print int($4 / 1048576)}')"
if [ "$free" -lt "$min_free" ]; then
  echo "agent-cargo: only $free GB free, cleaning idle slots..." >&2
  clean_slot "$dir"
  for n in $(seq 1 "$slots"); do
    [ "$n" != "$slot" ] || continue
    exec 8>>"$root/slot-$n.lock"
    if lockf -s -t 0 8; then clean_slot "$root/slot-$n"; fi
    exec 8>&-
  done
fi

# Clone the seed's compiled third-party crates. Not `incremental` (a third of its
# size) and not this repo's crates: builds in the seed rewrite those all the time,
# so they could be copied half-written, and they are rebuilt here anyway. No lock
# on the seed: on a busy machine some build always holds it.
clone_seed() {
  local p pkgs=()
  for p in "$seed/debug/build"/*; do
    case "${p##*/}" in
      log_* | russh-sftp) ;;
      *) pkgs+=("$p") ;;
    esac
  done
  [ "${#pkgs[@]}" -gt 0 ] || return 1
  rm -rf "$dir.seeding"
  mkdir -p "$dir.seeding/debug/build" &&
    cp -cRp "${pkgs[@]}" "$dir.seeding/debug/build/" &&
    { [ ! -f "$seed/CACHEDIR.TAG" ] || cp "$seed/CACHEDIR.TAG" "$dir.seeding/"; } &&
    mv "$dir.seeding" "$dir"
}

if [ ! -d "$dir" ] && [ -n "$seed" ] && [ -d "$seed/debug/build" ]; then
  echo "agent-cargo: new slot $slot, cloning $seed (once, may take a few minutes)..." >&2
  if ! clone_seed; then
    rm -rf "$dir.seeding"
    echo "agent-cargo: could not clone the seed, slot $slot starts cold" >&2
  fi
fi

cores="$(sysctl -n hw.ncpu)"
share=$((cores / slots))
[ "$share" -ge 1 ] || share=1
export AGENT_CARGO_SLOT="$slot"
export CARGO_TARGET_DIR="$dir"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$share}"
export NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-$share}"
echo "agent-cargo: slot $slot/$slots ($CARGO_BUILD_JOBS jobs) $dir" >&2

# The lock stays with this script: a daemon the command starts (sccache) must not
# inherit it and keep the slot taken.
status=0
"$@" 9>&- || status=$?
touch "$root/slot-$slot.owner"
exit "$status"
