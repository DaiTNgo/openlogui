# 03: ⌥ / Alt + wheel scrolls five times as far

Status: ready-for-agent

**Blocked by:** none.

## Do

With ⌥ (Alt off macOS) held, the wheel and the touchpad scroll the Main View and the Focus Tabs 5 times as far, as VS Code does. Horizontal scroll is unchanged. ⌥ + wheel on the ruler keeps changing the size of its window (`view/ruler_lens.rs`).

## Look first

nsh-core 0.11 `on_wheel` (`element/builder.rs`): a listener nearer than the scroll view under the pointer takes the wheel; one on a scroll view, or around it, only observes and the native scroll still happens. Try, in this order:

1. Observe on the list and add 4 × the delta to its offset. Check that this does not cut the glide of a wheel notch or the momentum of a touchpad.
2. If it does, ask NSH for a wheel multiplier on a list (or a list prop) instead of scrolling by hand in the app.

## Done when

A headless test: the same wheel turn moves 5 times as far with ⌥ held, at the start, middle and end of the file. Tried by hand in the real window with a mouse and a touchpad. On the Keymap page or in a tooltip, wherever ⌥ + wheel on the ruler is told today, this one is told the same way.
