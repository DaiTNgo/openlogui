# 16: Pasting several lines runs each one at once

**Status:** ready-for-agent

**Blocked by:** None (can start immediately)

## What happens

A program that asked for bracketed paste (current bash, zsh and fish usually do) gets a paste as one piece and does not run it. Any other, such as `sh`, an old bash or Android's shell, runs every line as it arrives. nsh-base's `Terminal` (`paste`, `term/mod.rs`) turns the line breaks into `\r` and sends them with no question.

## What to build

If the program did not ask for bracketed paste and the text has a line break, a dialog shows before anything is sent:

- how many lines, and the text in a box that scrolls, read only;
- **Cancel** (Esc) and **Paste**. Focus starts on Paste, so Enter accepts.

One line that ends with a line break also asks: it would run. With bracketed paste there is no question. While connecting (a password or a host key is asked) nothing changes.

`Terminal` has no event for a paste: typed text and pastes both arrive as `TerminalEvent::Data`. In `term_input` they can be told apart: a bracketed paste starts with `ESC [ 200 ~`, and typing sends `\r` alone, so a `Data` that holds `\r` and anything else is a plain paste. Text that is only line breaks is not caught when it is one `\r`; that is accepted. Check that an input method's text never holds a `\r`.

Not here: a setting to turn it off, editing the text in the dialog, and warnings about odd characters.

## Done when

- [ ] Without bracketed paste: two lines ask; Cancel sends nothing; Paste sends the same bytes as today.
- [ ] One line with no line break, and any paste with bracketed paste on, go straight through.
- [ ] Enter, and Vietnamese typed with an input method, never ask.
- [ ] The Shell ends or the tab closes while the dialog is open: it goes away and nothing is sent to a new Shell.
- [ ] Ticket 14's rule still holds: with no Shell a paste is dropped, with no question.
