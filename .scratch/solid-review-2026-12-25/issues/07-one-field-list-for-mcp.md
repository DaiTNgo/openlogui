# 07: `log_mcp` takes the shared field list

**Type:** task

**Status:** code done worktree-agent-aec74735c09e2f57b, tests not run

**Blocked by:** None

## Problem

The app's server now uses `Space::field_names` (`log_core/src/space/out.rs`). `log_mcp` still has its own `detected_fields` (`log_mcp/src/logs.rs:352`) with another list of what is not a field: it leaves out `log_name` and `stream`, which `field_names` keeps.

Both servers count through the same `Counter::parse`, but give it these different lists. So `by: ["stream"]` can be right in the app and an unknown column in `log_mcp`, for the same log. Read in the code, not tried.

## What to build

`log_mcp` calls `Space::field_names`; `detected_fields` and `FIXED` go. Decide whether `log_name` and `stream` are fields an agent may ask for, in that one place, and say so in its doc.

- [ ] One fn, with a test on a merged Log Space

## Done (2026-12-25)

`log_mcp` calls `Space::field_names`; `detected_fields` and `FIXED` are gone.

The Log Name and Stream columns are **not** fields: the line does not hold them, so the cells of a row have no value for them. The app took `by: ["log_name"]` and would answer that no row has one (read in the code); now it is an unknown column in both. A `stream` or `log_name` that the line or its Log Format does hold (Docker's JSON lines) is a field in both; `log_mcp` left it out before.

`where` still cannot pick by such a field, because Filter reads the built-in column of that name; `log_mcp` says so. A JSON field named as a fixed column (`line`, `row`, `raw`, `time`) is no longer one in `log_mcp`, as in the app.

Tests to run: `the_fields_of_a_merged_log_space_are_those_its_lines_hold` (`log_core`), `the_fields_of_a_merged_log_are_those_its_lines_hold` (`log_mcp`, `stdio`).
