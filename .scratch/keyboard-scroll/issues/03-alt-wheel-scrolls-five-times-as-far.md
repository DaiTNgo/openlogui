# 03: ⌥ / Alt + wheel scrolls five times as far

Status: ready-for-human (mouse wheel written; try it in the window, and file the NSH request below)

**Blocked by:** none.

## Do

With ⌥ (Alt off macOS) held, the wheel and the touchpad scroll the Main View and the Focus Tabs 5 times as far, as VS Code does. Horizontal scroll is unchanged. ⌥ + wheel on the ruler keeps changing the size of its window (`view/ruler_lens.rs`).

## Look first

nsh-core 0.11 `on_wheel` (`element/builder.rs`): a listener nearer than the scroll view under the pointer takes the wheel; one on a scroll view, or around it, only observes and the native scroll still happens. Try, in this order:

1. Observe on the list and add 4 × the delta to its offset. Check that this does not cut the glide of a wheel notch or the momentum of a touchpad.
2. If it does, ask NSH for a wheel multiplier on a list (or a list prop) instead of scrolling by hand in the app.

## Done when

A headless test: the same wheel turn moves 5 times as far with ⌥ held, at the start, middle and end of the file. Tried by hand in the real window with a mouse and a touchpad. On the Keymap page or in a tooltip, wherever ⌥ + wheel on the ruler is told today, this one is told the same way.

## Comments

2026-12-25. Written, not compiled or run (parallel agents: no cargo).

**Done:** a mouse wheel's notch scrolls 5 times as far with ⌥ / Alt held, in the Main View and the Focus Tabs (`view/grid/fast_wheel.rs`, one line in `view/grid/list.rs`). The list's `wheel_line_height` is 5 of the platform's lines while ⌥ is held, 0 (the platform's own) otherwise.

**Not done:** the touchpad on macOS (and a touchpad that Windows or Linux reports as one). The headless test.

**Read in nsh 0.11.0** (paths under `nsh-core`, or the `nsh-platform-*` crate named):

- Adding 4 × the delta by hand (step 1 of "Look first") does not work. A list ignores `scroll_by` (`ops.rs` `Command::ScrollBy`; `core/commit.rs` ~736 acts only on `Kind::Scroll`, a list is `Kind::List`). `scroll_to` / `scroll_to_offset` calls `interrupt` (macos `scroll.rs` `command`, ~3474), which ends the glide or momentum going on.
- `wheelLineHeight` is applied inside the platform's own wheel, before the glide is aimed, so the notch still glides and a spun wheel still retargets it (macos `scroll.rs` ~3974; windows `input.rs` ~4553 and linux `input.rs` ~3978 through `core scroll.rs` `wheel_line`).
- It reaches notches only: macOS `k` is 1 unless `notched` (`!precise`, `input.rs` ~4708); Windows' `Touchpad` input and Linux's non-notch steps do not read it.
- ⌥ is known before the first notch: a modifier key changing under a resting pointer sends `onMouseMove` again (macos `input.rs` `modifiers_changed`; the `on_mouse_move` doc in `element/builder.rs` says the same for the desktops). Each wheel event also carries the modifiers.
- Changing the prop does not stop a scroll going on (`core scroll.rs` `behavior` resets the phase only when the view is switched off).

The Keymap page and tooltips do not tell ⌥ + wheel on the ruler anywhere, so nothing was added there.

**NSH request** (to file): a wheel multiplier on a scroll view and a list, applied to every wheel input, notches and touchpad (a touchpad's momentum included), e.g. `fn wheel_speed(f32)`, or a modifier-held one as browsers and VS Code have (`fast_scroll_modifier`). And `nsh-testing`'s `Headless::wheel` should apply it (and `wheelLineHeight`): today it adds the delta to the offset as given (`headless/mod.rs` `wheel`), so no headless test can see either.

**To check by hand:** ⌥ + a mouse wheel (5 times, still gliding); ⌥ pressed with the pointer at rest, then the first notch; ⌥ let go while another app is in front; the ruler's ⌥ + wheel; horizontal scroll; Windows and Linux (the line sizes 16 pt and `height^(2/3)` are copied from nsh, and change if nsh's do).


Tests run 2026-12-25: the lib tests pass (the one failure there is an unrelated icon). The 5x distance itself is not tested: try it by hand.
