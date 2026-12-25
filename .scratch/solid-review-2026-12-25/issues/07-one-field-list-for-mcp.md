# 07: `log_mcp` takes the shared field list

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

The app's server now uses `Space::field_names` (`log_core/src/space/out.rs`). `log_mcp` still has its own `detected_fields` (`log_mcp/src/logs.rs:352`) with another list of what is not a field: it leaves out `log_name` and `stream`, which `field_names` keeps.

Both servers count through the same `Counter::parse`, but give it these different lists. So `by: ["stream"]` can be right in the app and an unknown column in `log_mcp`, for the same log. Read in the code, not tried.

## What to build

`log_mcp` calls `Space::field_names`; `detected_fields` and `FIXED` go. Decide whether `log_name` and `stream` are fields an agent may ask for, in that one place, and say so in its doc.

- [ ] One fn, with a test on a merged Log Space
