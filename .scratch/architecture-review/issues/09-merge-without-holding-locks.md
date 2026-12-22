# 09: Building a merged Space holds every file's index lock for the whole merge

**Type:** task

**Status:** needs-triage

**Blocked by:** 07's answer may change the shape; can be done before.

## Problem

`log_core/src/space_view.rs:524` and `:548-553` take `.read()` on every file for the whole k-way merge. `chain_meta` (`:653`) copies every `LineMeta` of a rotation chain. `Indexed.data` is a `RecursiveRwLock` (`indexing.rs:101-104`) because views re-enter it; recursive read locks can starve writers. The merge has no cancel.

Live `extend` and Indexing stall for the whole merge, seconds at GB scale.

## What to build

- `LineMeta` is append-only: snapshot each file's length under a short lock, then merge over the snapshot without the lock (or give `MetaTable` chunked `Arc`-shared storage so a reader holds chunks, not the lock).
- Pass a cancel flag into the merge.
- Remove the need for a recursive lock if the snapshot makes re-entry unnecessary.

- [ ] No index lock is held across the merge loop
- [ ] The merge can be cancelled
