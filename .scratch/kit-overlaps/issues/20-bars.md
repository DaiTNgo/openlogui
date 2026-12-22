# 20: Bars take a ground and a gap

**Type:** AFK. **Status:** done 2026-12-22. From the look at what tickets 11, 13 and 16 left, 2026-12-22.

Blocked by: nothing.

- [x] `small_bar` / `small_toolbar` take `ground` (Sidebar, Muted) and have a gap of their own (Fluent `Toolbar` spaces its buttons). Callers: the app's status bar and the Traces head (both `style-ok` today), the Device status bar (`devices/tab.rs`), the feet of the right dock (`shell/right_dock.rs`) and of Files (`devices/files/mod.rs`). The two feet and the Device bar become toolbars: one Tab stop, arrow keys
- [x] `dialog_head(title, note)`: the top bar with a line under it, the pair of `dialog_foot_bar` (Fluent `DialogTitle`). Compare and Add Device

## As built

No `ground` prop: every bar with its line on top is a foot on the muted ground, every one with it below is a head on the dock's. The bar says which, so there was nothing left to choose. `dialog_head(title, what)`.
