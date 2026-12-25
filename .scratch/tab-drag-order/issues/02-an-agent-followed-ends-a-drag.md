# 02: An agent the window follows ends a drag

Status: done
Type: bug
Blocked by: None

**Problem:** `user_tabs` (`shell/tab_bar.rs`) reads `shown`, an index into all of `Ws::tabs`, Agent Tabs too. With Follow agent on, the agent going from one Agent Tab to another changes it, the user's tabs are drawn again though none of them changed, and Native Shell ends the drag. The file's doc says an agent at work never draws them again. Traced, not run.

**What to build:** a memo of the user's tab shown (None while an Agent Tab or a page shows), read by `user_tabs`. `sight.clear()` there then needs to know an Agent Tab shows without tracking which one.

- [x] Headless: a drag held while the shown Agent Tab changes, still drops
- [x] Headless: a drag held while the status line changes, still drops (the first change claims it, no test does)

## Comments

2026-12-25, done. `user_shown` in `tab_bar.rs`; test `an_agent_at_work_does_not_end_the_drag_of_a_users_tab` (another Agent Tab shown, the group busy, the status line). Left: the window going from a user's tab to an Agent Tab does draw the user's tabs again (the one shown loses its look), so a drag under way then still ends.
