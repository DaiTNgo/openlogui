# 05: Going back to a Log Format comes from the Index Cache

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

`index/cache/mod.rs::dir_for` names a cache by the file's path only; the format is in `meta.key`. Indexing with B writes over the cache of A, so A -> B -> A (comparing two formats, or ⌘Z) indexes a big file each time. `Space::alone`'s doc comment says the cache "keeps a file's Line Index by Log Format"; it does not. A file whose format alone differs from its Log Space's makes the two overwrite each other too.

Only files of 64 MB or more, or that took 1 s or more to index, are cached at all.

## What to build

Keep the last 2 or 3 keys of a file, within the same limit, and removed together with the file's cache. Or, cheaper: keep the previous reading in memory until the pick's Undo is gone. Decide after 01: if the view changes at once, this may not be worth the disk (about 18 MB per 100 MB of log and format).

- [ ] A -> B -> A on a 100 MB file: the second A is not indexed
