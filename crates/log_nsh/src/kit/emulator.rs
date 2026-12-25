//! The engine of the app's terminals: `alacritty_terminal`'s grid behind nsh-base's
//! `TerminalEmulator` (a trial: `.scratch/device-shell-stability/issues/12`). It keeps the marks of
//! width 0 (accents sent apart from their letter) in the cell of the character before them, which
//! nsh's own `VtEmulator` drops, and knows the DEC line drawing set (13). `ansi::Lit` gives its lines the Theme's colors.
//!
//! Only the engine is used: not the crate's PTY, nor its event loop. What a program may ask of it is
//! what `Screen` hands on: a sequence that is not there does nothing.

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, MIN_COLUMNS, MIN_SCREEN_LINES, Osc52, TermMode};
use alacritty_terminal::vte::ansi::{
    Attr, CharsetIndex, ClearMode, Color, Handler, LineClearMode, Mode, NamedPrivateMode, PrivateMode, Processor, StandardCharset, TabulationClearMode, Timeout,
};
use nsh_base::{TerminalColor, TerminalCursor, TerminalEmulator, TerminalEmulatorEvent, TerminalLine, TerminalModes, TerminalRun, TerminalSize, TerminalStyle};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A terminal on `alacritty_terminal` (see the module doc).
pub struct Alacritty {
    parser: Processor<NoSync>,
    screen: Screen,
}

impl Alacritty {
    /// A screen of `size` that keeps `scrollback` lines above it.
    pub fn new(size: TerminalSize, scrollback: usize) -> Self {
        let events = Events::default();
        let config = Config { scrolling_history: scrollback, osc52: Osc52::Disabled, ..Config::default() };
        let term = Term::new(config, &Cells::of(size), events.clone());
        Self { parser: Processor::new(), screen: Screen { term, events, set: CharsetIndex::G0, saved_set: [CharsetIndex::G0; 2] } }
    }

    /// The wheel goes to the program as arrow keys: the alternate screen shows, and the program did
    /// not turn that off (mode 1007, on at the start).
    pub fn wheel_is_keys(&self) -> bool {
        self.screen.term.mode().contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL)
    }
}

impl TerminalEmulator for Alacritty {
    fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.screen, bytes);
    }

    /// Lines longer than the new width are wrapped again (not on the alternate screen), so
    /// `line_count` may change; the cursor stays on its text.
    fn resize(&mut self, size: TerminalSize) {
        self.screen.term.resize(Cells::of(size));
    }

    /// The alternate screen has no scrollback: while it shows, only its own rows count.
    fn line_count(&self) -> usize {
        self.screen.term.total_lines()
    }

    fn line(&self, index: usize) -> TerminalLine {
        let term = &self.screen.term;
        if index >= term.total_lines() {
            return TerminalLine::default();
        }
        // The engine counts from the screen's first row: the scrollback is below 0.
        runs(&term.grid()[Line(index as i32 - term.history_size() as i32)][..])
    }

    /// Not always the size asked for: the engine needs 2 columns.
    fn screen_size(&self) -> Option<TerminalSize> {
        let term = &self.screen.term;
        Some(TerminalSize::new(term.columns() as u16, term.screen_lines() as u16))
    }

    fn cursor(&self) -> Option<TerminalCursor> {
        self.screen.term.mode().contains(TermMode::SHOW_CURSOR).then(|| self.cursor_position())
    }

    fn cursor_position(&self) -> TerminalCursor {
        let at = self.screen.term.grid().cursor.point;
        let mut cursor = TerminalCursor::default();
        cursor.col = at.column.0 as u16;
        cursor.row = at.line.0 as u16;
        cursor
    }

    fn take_events(&mut self) -> Vec<TerminalEmulatorEvent> {
        self.screen.events.0.take()
    }

    fn modes(&self) -> TerminalModes {
        let mode = self.screen.term.mode();
        let mut modes = TerminalModes::default();
        modes.application_cursor = mode.contains(TermMode::APP_CURSOR);
        modes.bracketed_paste = mode.contains(TermMode::BRACKETED_PASTE);
        modes
    }
}

// ----- lines -----------------------------------------------------------------

/// A row as runs, its trailing default blanks left out. A half of a wide character without the other
/// (an erase or a shift cut it) is a blank, so that every cell keeps its column.
fn runs(cells: &[Cell]) -> TerminalLine {
    let has = |x: Option<usize>, flag: Flags| x.and_then(|x| cells.get(x)).is_some_and(|c| c.flags.contains(flag));
    let mut out: Vec<TerminalRun> = Vec::new();
    for (x, cell) in cells.iter().enumerate() {
        let (mut ch, mut marks) = (cell.c, cell.zerowidth().unwrap_or_default());
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            if has(x.checked_sub(1), Flags::WIDE_CHAR) {
                continue;
            }
            ch = ' ';
        } else if cell.flags.contains(Flags::WIDE_CHAR) && !has(Some(x + 1), Flags::WIDE_CHAR_SPACER) {
            ch = ' ';
            marks = &[];
        } else if ch == '\t' {
            // The engine keeps a tab in the cell it started from.
            ch = ' ';
        }
        let style = style(cell);
        if out.last().is_none_or(|run| run.style != style) {
            out.push(TerminalRun::new("", style));
        }
        if let Some(run) = out.last_mut() {
            run.text.push(ch);
            run.text.extend(marks);
        }
    }
    if let Some(last) = out.last_mut()
        && last.style == TerminalStyle::default()
    {
        last.text.truncate(last.text.trim_end_matches(' ').len());
        if last.text.is_empty() {
            out.pop();
        }
    }
    TerminalLine::new(out)
}

fn style(cell: &Cell) -> TerminalStyle {
    let on = |flags: Flags| cell.flags.intersects(flags);
    let mut s = TerminalStyle::default();
    s.fg = color(cell.fg);
    s.bg = color(cell.bg);
    s.bold = on(Flags::BOLD);
    s.dim = on(Flags::DIM);
    s.italic = on(Flags::ITALIC);
    s.underline = on(Flags::ALL_UNDERLINES);
    s.strikethrough = on(Flags::STRIKEOUT);
    s.inverse = on(Flags::INVERSE);
    s.hidden = on(Flags::HIDDEN);
    s
}

/// `None` for the default text color and ground: the names past the 16.
fn color(c: Color) -> Option<TerminalColor> {
    match c {
        Color::Named(name) => u8::try_from(name as usize).ok().filter(|n| *n < 16).map(TerminalColor::Indexed),
        Color::Indexed(n) => Some(TerminalColor::Indexed(n)),
        Color::Spec(c) => Some(TerminalColor::Rgb(c.r, c.g, c.b)),
    }
}

// ----- the engine ------------------------------------------------------------

/// A size as the engine takes it.
struct Cells {
    cols: usize,
    rows: usize,
}

impl Cells {
    fn of(size: TerminalSize) -> Self {
        Self { cols: (size.cols as usize).max(MIN_COLUMNS), rows: (size.rows as usize).max(MIN_SCREEN_LINES) }
    }
}

impl Dimensions for Cells {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Synchronized updates (mode 2026) are not held back: each chunk shows as it comes. The engine would
/// keep the bytes until the end mark or a timer, and there is no timer here, so a program that ends
/// in the middle of an update would leave the screen stuck.
#[derive(Default)]
struct NoSync;

impl Timeout for NoSync {
    fn set_timeout(&mut self, _: Duration) {}
    fn clear_timeout(&mut self) {}
    fn pending_timeout(&self) -> bool {
        false
    }
}

/// What happened since the last `take_events`, in order.
#[derive(Clone, Default)]
struct Events(Rc<RefCell<Vec<TerminalEmulatorEvent>>>);

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        let event = match event {
            Event::Title(title) => TerminalEmulatorEvent::Title(title),
            Event::Bell => TerminalEmulatorEvent::Bell,
            Event::PtyWrite(answer) => TerminalEmulatorEvent::Reply(answer.into_bytes()),
            // The rest is about a window of the engine's own, or never comes: see `Screen`.
            _ => return,
        };
        self.0.borrow_mut().push(event);
    }
}

/// Between the parser and the engine: hands on what a terminal here does, and does some of it as
/// nsh's `VtEmulator` did. Left out on purpose, so they do nothing (as before):
/// - the clipboard (OSC 52): a Device must not read or set the user's;
/// - the colors: `Lit` gives them from the Theme; a program that asks for one gets no answer;
/// - the queries that had no answer before (secondary attributes, modes, the text area's size): an
///   answer that comes after its program ended is typed into the shell;
/// - the keyboard protocols, links and the cursor's look: nsh's view has none of them.
struct Screen {
    term: Term<Events>,
    events: Events,
    /// Which of the character sets is in use (SO, SI). The engine saves what the sets are with the
    /// cursor, but not this, so it is kept here: now, and as saved on the primary and the alternate
    /// screen.
    set: CharsetIndex,
    saved_set: [CharsetIndex; 2],
}

impl Screen {
    /// Where `saved_set` has the screen that shows.
    fn saved_at(&self) -> usize {
        self.term.mode().contains(TermMode::ALT_SCREEN) as usize
    }

    fn use_set(&mut self, set: CharsetIndex) {
        self.set = set;
        Handler::set_active_charset(&mut self.term, set);
    }

    /// Shows the alternate screen or leaves it. `restore`: the cursor goes back to where it was
    /// (1049), else it stays (47, 1047, which the engine does not know).
    fn alternate(&mut self, on: bool, restore: bool) {
        if self.term.mode().contains(TermMode::ALT_SCREEN) == on {
            return;
        }
        let left = self.term.grid().cursor.clone();
        self.term.swap_alt();
        if on {
            // The engine saves the primary screen's cursor here too.
            self.saved_set[0] = self.set;
        } else if restore {
            self.use_set(self.saved_set[0]);
        } else {
            self.term.grid_mut().cursor = left;
        }
        // Neither screen gives the other its scroll region (setting it moves the cursor) or a wrap to come.
        let cursor = self.term.grid().cursor.clone();
        Handler::set_scrolling_region(&mut self.term, 1, None);
        let grid = self.term.grid_mut();
        grid.cursor = cursor;
        grid.cursor.input_needs_wrap = false;
    }
}

/// Methods of `Handler` the engine does as they are.
macro_rules! engine {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            #[inline]
            fn $name(&mut self, $($arg: $ty),*) {
                Handler::$name(&mut self.term, $($arg),*)
            }
        )*
    };
}

impl Handler for Screen {
    engine! {
        input(c: char);
        goto(line: i32, col: usize);
        goto_line(line: i32);
        goto_col(col: usize);
        move_up(rows: usize);
        move_down(rows: usize);
        move_forward(cols: usize);
        move_backward(cols: usize);
        move_down_and_cr(rows: usize);
        move_up_and_cr(rows: usize);
        put_tab(count: u16);
        move_forward_tabs(count: u16);
        move_backward_tabs(count: u16);
        set_horizontal_tabstop();
        clear_tabs(mode: TabulationClearMode);
        backspace();
        carriage_return();
        linefeed();
        reverse_index();
        scroll_up(rows: usize);
        scroll_down(rows: usize);
        set_scrolling_region(top: usize, bottom: Option<usize>);
        insert_blank(count: usize);
        insert_blank_lines(count: usize);
        delete_lines(count: usize);
        delete_chars(count: usize);
        erase_chars(count: usize);
        clear_line(mode: LineClearMode);
        decaln();
        set_mode(mode: Mode);
        unset_mode(mode: Mode);
        configure_charset(index: CharsetIndex, set: StandardCharset);
        device_status(what: usize);
        bell();
        set_title(title: Option<String>);
        push_title();
        pop_title();
    }

    fn set_active_charset(&mut self, index: CharsetIndex) {
        self.use_set(index);
    }

    fn save_cursor_position(&mut self) {
        let at = self.saved_at();
        self.saved_set[at] = self.set;
        Handler::save_cursor_position(&mut self.term);
    }

    fn restore_cursor_position(&mut self) {
        self.use_set(self.saved_set[self.saved_at()]);
        Handler::restore_cursor_position(&mut self.term);
    }

    fn reset_state(&mut self) {
        self.set = CharsetIndex::G0;
        self.saved_set = [CharsetIndex::G0; 2];
        Handler::reset_state(&mut self.term);
    }

    fn clear_screen(&mut self, mode: ClearMode) {
        // The engine's "above" forgets the first row when the cursor is on the second.
        if matches!(mode, ClearMode::Above) && self.term.grid().cursor.point.line == Line(1) {
            self.term.grid_mut().reset_region::<Color, _>(..Line(1));
        }
        Handler::clear_screen(&mut self.term, mode);
    }

    fn terminal_attribute(&mut self, attr: Attr) {
        // SGR 21, which the engine does not know, ends bold as 22 does.
        let attr = if attr == Attr::CancelBold { Attr::CancelBoldDim } else { attr };
        Handler::terminal_attribute(&mut self.term, attr);
    }

    fn set_private_mode(&mut self, mode: PrivateMode) {
        match mode {
            PrivateMode::Named(NamedPrivateMode::SwapScreenAndSetRestoreCursor) => self.alternate(true, true),
            PrivateMode::Unknown(47 | 1047) => self.alternate(true, false),
            // 80 or 132 columns: the engine would only clear the screen, and `tput init` sends it.
            PrivateMode::Named(NamedPrivateMode::ColumnMode) => {}
            _ => Handler::set_private_mode(&mut self.term, mode),
        }
    }

    fn unset_private_mode(&mut self, mode: PrivateMode) {
        match mode {
            PrivateMode::Named(NamedPrivateMode::SwapScreenAndSetRestoreCursor) => self.alternate(false, true),
            PrivateMode::Unknown(47 | 1047) => self.alternate(false, false),
            PrivateMode::Named(NamedPrivateMode::ColumnMode) => {}
            _ => Handler::unset_private_mode(&mut self.term, mode),
        }
    }

    fn identify_terminal(&mut self, intermediate: Option<char>) {
        // A VT220 with no options, as nsh's own says.
        if intermediate.is_none() {
            self.events.0.borrow_mut().push(TerminalEmulatorEvent::Reply(b"\x1b[?62;22c".to_vec()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_base::VtEmulator;

    fn term(cols: u16, rows: u16) -> Alacritty {
        Alacritty::new(TerminalSize::new(cols, rows), 50)
    }

    /// Every line's text, scrollback and screen.
    fn texts(t: &dyn TerminalEmulator) -> Vec<String> {
        (0..t.line_count()).map(|i| t.line(i).text()).collect()
    }

    /// The column and row of the cursor, shown or hidden.
    fn at(t: &dyn TerminalEmulator) -> (u16, u16) {
        let c = t.cursor_position();
        (c.col, c.row)
    }

    /// `bytes` on a new screen, whole, then a byte at a time, then cut in two at every byte: `check`
    /// must hold each time.
    fn every_cut(cols: u16, rows: u16, bytes: &[u8], check: impl Fn(&Alacritty)) {
        let mut t = term(cols, rows);
        t.feed(bytes);
        check(&t);
        let mut t = term(cols, rows);
        bytes.iter().for_each(|b| t.feed(&[*b]));
        check(&t);
        for cut in 1..bytes.len() {
            let mut t = term(cols, rows);
            t.feed(&bytes[..cut]);
            t.feed(&bytes[cut..]);
            check(&t);
        }
    }

    // ----- marks of width 0 (ticket 12) --------------------------------------

    /// `tiếng Việt`, each accent apart from its letter, and composed.
    const APART: &str = "tie\u{302}\u{301}ng Vie\u{323}\u{302}t";
    const COMPOSED: &str = "ti\u{1EBF}ng Vi\u{1EC7}t";

    #[test]
    fn accents_sent_apart_are_kept_in_the_columns_of_composed_text() {
        let mut composed = term(20, 2);
        composed.feed(COMPOSED.as_bytes());
        assert_eq!(composed.line(0).text(), COMPOSED);
        assert_eq!(at(&composed), (10, 0));
        every_cut(20, 2, APART.as_bytes(), |t| {
            assert_eq!(t.line(0).text(), APART);
            assert_eq!(at(t), (10, 0));
        });
    }

    #[test]
    fn a_mark_after_the_last_column_joins_it_and_wraps_nothing() {
        every_cut(4, 2, "abce\u{301}".as_bytes(), |t| {
            assert_eq!(texts(t), ["abce\u{301}", ""]);
            assert_eq!(at(t), (3, 0));
        });
        every_cut(4, 2, "abce\u{301}x".as_bytes(), |t| assert_eq!(texts(t), ["abce\u{301}", "x"]));
        // A wide character in the last two columns.
        every_cut(4, 2, "ab中\u{301}x".as_bytes(), |t| assert_eq!(texts(t), ["ab中\u{301}", "x"]));
    }

    #[test]
    fn a_mark_with_no_composed_form_is_kept() {
        every_cut(8, 1, "x\u{20D7}y".as_bytes(), |t| {
            assert_eq!(t.line(0).text(), "x\u{20D7}y");
            assert_eq!(at(t), (2, 0));
        });
        every_cut(8, 1, "中\u{301}b".as_bytes(), |t| {
            assert_eq!(t.line(0).text(), "中\u{301}b");
            assert_eq!(at(t), (3, 0));
        });
    }

    #[test]
    fn a_mark_at_the_start_of_a_row_stays_on_its_blank() {
        every_cut(8, 2, "ab\r\n\u{301}".as_bytes(), |t| {
            assert_eq!(texts(t), ["ab", " \u{301}"]);
            assert_eq!(at(t), (0, 1));
        });
    }

    #[test]
    fn a_letter_written_over_takes_its_marks_away() {
        let mut t = term(8, 1);
        t.feed("e\u{301}a\ro".as_bytes());
        assert_eq!(t.line(0).text(), "oa");
    }

    #[test]
    fn a_mark_takes_the_style_of_its_letter() {
        let mut t = term(8, 1);
        t.feed("\x1b[31me\x1b[0m\u{301}x".as_bytes());
        let line = t.line(0);
        assert_eq!(line.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["e\u{301}", "x"]);
        assert_eq!(line.runs[0].style.fg, Some(TerminalColor::Indexed(1)));
    }

    // ----- the line drawing set (ticket 13) ----------------------------------

    #[test]
    fn line_drawing_shows_boxes_and_text_after_it_is_plain() {
        every_cut(20, 2, b"\x1b(0lqqk\x1b(B lqqk", |t| {
            assert_eq!(t.line(0).text(), "┌──┐ lqqk");
            assert_eq!(at(t), (9, 0));
        });
    }

    #[test]
    fn shift_out_and_in_choose_the_set() {
        every_cut(20, 2, b"\x1b)0a\x0elqk\x0flqk", |t| assert_eq!(t.line(0).text(), "a┌─┐lqk"));
        // The other way round: G0 draws lines, G1 is plain.
        every_cut(20, 2, b"\x1b(0\x1b)Bq\x0eq\x0fq", |t| assert_eq!(t.line(0).text(), "─q─"));
    }

    #[test]
    fn every_character_of_the_line_drawing_set() {
        let mut t = term(40, 1);
        t.feed(b"\x1b(0");
        t.feed(&(b'`'..=b'~').collect::<Vec<u8>>());
        assert_eq!(t.line(0).text(), "◆▒␉␌␍␊°±␤␋┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│≤≥π≠£·");
        // Capitals and digits are not in it.
        t.feed(b"\r\x1b[KAZ09");
        assert_eq!(t.line(0).text(), "AZ09");
    }

    #[test]
    fn the_saved_cursor_keeps_the_sets() {
        for (save, restore) in [("\x1b7", "\x1b8"), ("\x1b[s", "\x1b[u")] {
            // What G0 is.
            let mut t = term(20, 1);
            t.feed(format!("\x1b(0{save}\x1b(Bq{restore}q").as_bytes());
            assert_eq!(t.line(0).text(), "─", "{save:?}");
            // Which set is in use.
            let mut t = term(20, 1);
            t.feed(format!("\x1b)0\x0e{save}\x0fq{restore}q").as_bytes());
            assert_eq!(t.line(0).text(), "─", "{save:?}");
            let mut t = term(20, 1);
            t.feed(format!("\x1b)0{save}\x0eq{restore}q").as_bytes());
            assert_eq!(t.line(0).text(), "q", "{save:?}");
        }
    }

    #[test]
    fn the_alternate_screen_takes_the_sets_and_gives_them_back() {
        let mut t = term(20, 1);
        t.feed(b"\x1b(0q\x1b[?1049h\rq");
        assert_eq!(t.line(0).text(), "─");
        // Changed there, a cursor saved there: neither is the shell's.
        t.feed(b"\x1b(B\x1b)0\x0e\x1b7\x1b[?1049lq");
        assert_eq!(t.line(0).text(), "──");
        // In use through G1 before it, G0 in it.
        let mut t = term(20, 1);
        t.feed(b"\x1b)0\x0eq\x1b[?1049h\x0f\rq");
        assert_eq!(t.line(0).text(), "q");
        t.feed(b"\x1b[?1049lq");
        assert_eq!(t.line(0).text(), "──");
    }

    #[test]
    fn a_reset_puts_plain_text_back() {
        for before in ["\x1b(0", "\x1b)0\x0e", "\x1b)0\x0e\x1b7", "\x1b(0\x1b[?1049h"] {
            let mut t = term(20, 1);
            t.feed(format!("{before}q\x1bcq\x1b8q").as_bytes());
            // `ESC 8` goes to the first column, in the plain set too.
            assert_eq!(texts(&t), ["q"], "{before:?}");
            t.feed(b"\x1b)0q\x0eq");
            assert_eq!(texts(&t), ["qq─"], "{before:?}");
        }
    }

    // ----- the same as nsh's own ---------------------------------------------

    /// Everything the view reads of an emulator.
    fn seen(t: &mut dyn TerminalEmulator) -> (Vec<TerminalLine>, Option<TerminalCursor>, TerminalCursor, TerminalModes, Vec<TerminalEmulatorEvent>) {
        ((0..t.line_count()).map(|i| t.line(i)).collect(), t.cursor(), t.cursor_position(), t.modes(), t.take_events())
    }

    /// Ordinary output shows the same as with nsh's `VtEmulator`. Where the two differ on purpose:
    /// `differences_from_nshs_own`.
    #[test]
    fn ordinary_output_shows_as_with_nshs_own() {
        let lines = |n: usize| (0..n).map(|i| format!("line {i}\r\n")).collect::<String>();
        let full = "aaaaaaaaaaaaaaaaaaaa\r\n".repeat(5);
        let cases: Vec<(&str, String)> = vec![
            ("text", "one\r\ntwo \r\n\r\nthree".into()),
            ("composed, Chinese and emoji", format!("{COMPOSED} 中文 😀🎉|")),
            ("styles", "\x1b[1;31mA\x1b[38;5;200mB\x1b[38;2;1;2;3mC\x1b[0mD\x1b[7;4;9;3;2;8mE\x1b[22;23;24;27;28;29mF\x1b[94;103mG\x1b[39;49mH".into()),
            ("colon colors", "\x1b[38:5:196mA\x1b[38:2::9:8:7mB\x1b[48:2:1:2:3mC".into()),
            ("SGR 21", "\x1b[1;2;4mA\x1b[21mB".into()),
            ("moves", "abc\x1b[3;5Hx\x1b[Ay\x1b[2Bz\x1b[4Dw\x1b[10Gq\x1b[2dv\x1b[Eu\x1b[Ft\x1b[2C!\x1b[2D?\x08\x08%\x1b[99B\x1b[99C<".into()),
            ("erase in line", format!("{full}\x1b[1;5H\x1b[K\x1b[2;5H\x1b[1K\x1b[3;5H\x1b[2K\x1b[4;5H\x1b[3X\x1b[44m\x1b[5;5H\x1b[K")),
            ("erase below", format!("{full}\x1b[3;5H\x1b[J")),
            ("erase above", format!("{full}\x1b[4;5H\x1b[1J")),
            ("erase above from the second row", format!("{full}\x1b[2;5H\x1b[1J")),
            ("insert and delete", "abcdefgh\x1b[1;3H\x1b[2@XY\x1b[P\x1b[1;1H\x1b[3P".into()),
            ("wrap", "0123456789".repeat(5)),
            ("wrap of a wide character", format!("{}中b", "a".repeat(19))),
            ("no wrap", format!("\x1b[?7l{}xyz", "a".repeat(20))),
            ("back over a full row", format!("{}\x08X", "a".repeat(20))),
            ("cut wide characters", "中文\x1b[2G\x1b[X\r\n中文\x1b[3G\x1b[X\r\n中文\x1b[1G\x1b[P\r\n中文\x1b[2Gb\r\n中文\x1b[2G字".into()),
            ("tabs", "a\tb\tc\r\n\tx\r\nabcdefghij\r\tX".into()),
            ("scrolling", lines(30)),
            ("a full scrollback", lines(90)),
            ("scrollback cleared", format!("{}\x1b[3J", lines(30))),
            ("scroll region", "1\r\n2\r\n3\r\n4\r\n5\r\n6\x1b[2;4r\x1b[4;1H\r\nA\x1b[T\x1b[2S\x1b[2;1H\x1bMB\r\x1b[L\x1b[M".into()),
            ("index and next line", "a\x1bDb\x1bEc".into()),
            ("saved cursor", "ab\x1b7\x1b[31mcd\x1b8X\x1b[s\x1b[3;3H\x1b[uY".into()),
            ("alternate screen", "shell$ \x1b[?1049h\x1b[2J\x1b[Hvim\r\nx".into()),
            ("alternate screen left", "shell$ \x1b[?1049h\x1b[2J\x1b[2;3r\x1b[31mvim\x1b[?1049lls".into()),
            ("alternate screen 47", "shell$ \x1b[?47h\x1b[2J\x1b[Hvim\x1b[?47l!".into()),
            ("alternate screen 1047", "shell$ \x1b[?1047h\x1b[3;3Hvim\x1b[?1047l!".into()),
            ("a full row, then the alternate screen", format!("{}\x1b[?1049hX", "a".repeat(20))),
            ("modes", "\x1b[?1h\x1b[?2004h\x1b[?25lx".into()),
            ("modes off", "\x1b[?1;2004h\x1b[?25l\x1b[?1;2004l\x1b[?25h".into()),
            ("80 columns", "text\x1b[?3lmore".into()),
            ("title, bell and queries", "\x1b]0;hi\x07\x1b]2;two\x1b\\\x07ab\x1b[6n\x1b[5n\x1b[c".into()),
            ("reset", format!("{}\x1b[31m\x1b[?1h\x1b[2;3r\x1bcnew", lines(30))),
        ];
        for (name, bytes) in &cases {
            let size = TerminalSize::new(20, 6);
            let (mut old, mut new) = (VtEmulator::new(size, 50), Alacritty::new(size, 50));
            old.feed(bytes.as_bytes());
            new.feed(bytes.as_bytes());
            let old = seen(&mut old);
            assert_eq!(seen(&mut new), old, "{name}");
            let mut cut = Alacritty::new(size, 50);
            bytes.as_bytes().iter().for_each(|b| cut.feed(&[*b]));
            assert_eq!(seen(&mut cut), old, "{name}, a byte at a time");
        }
    }

    /// Where the engine differs from nsh's `VtEmulator` and is left as it is.
    #[test]
    fn differences_from_nshs_own() {
        let both = |cols: u16, rows: u16, bytes: &str| {
            let size = TerminalSize::new(cols, rows);
            let (mut old, mut new) = (VtEmulator::new(size, 50), Alacritty::new(size, 50));
            old.feed(bytes.as_bytes());
            new.feed(bytes.as_bytes());
            (texts(&old), texts(&new))
        };
        // Marks of width 0 are kept.
        assert_eq!(both(4, 1, "e\u{301}"), (vec!["e".into()], vec!["e\u{301}".into()]));
        // Clearing the screen moves what it showed to the scrollback.
        let (old, new) = both(8, 3, "one\r\ntwo\x1b[2J");
        assert_eq!(old, ["", "", ""]);
        assert_eq!(new, ["one", "two", "", "", ""]);
        // The alternate screen shows no scrollback; it is back after it.
        let (old, new) = both(8, 2, "a\r\nb\r\nc\x1b[?1049h\x1b[Hvim");
        assert_eq!(old, ["a", "vim", ""]);
        assert_eq!(new, ["vim", ""]);
        assert_eq!(both(8, 2, "a\r\nb\r\nc\x1b[?1049h\x1b[Hvim\x1b[?1049l").1, ["a", "b", "c"]);
        // After a full row, a tab or a bare line feed keeps the wrap to come.
        let (old, new) = both(4, 3, "abcd\tX");
        assert_eq!(old, ["abcX", "", ""]);
        assert_eq!(new, ["abcd", "X", ""]);
        let (old, new) = both(4, 3, "abcd\nX");
        assert_eq!(old, ["abcd", "   X", ""]);
        assert_eq!(new, ["abcd", "", "X"]);
        // After a full row, erasing to its end takes nothing away.
        let (old, new) = both(4, 1, "abcd\x1b[K");
        assert_eq!(old, ["abc"]);
        assert_eq!(new, ["abcd"]);
        // Lines scrolled off the top by the program itself go to the scrollback too.
        let (old, new) = both(4, 2, "a\r\nb\x1b[S");
        assert_eq!(old, ["b", ""]);
        assert_eq!(new, ["a", "b", ""]);
        // Inserting or deleting lines leaves the cursor's column.
        let (old, new) = both(4, 2, "ab\x1b[LX");
        assert_eq!(old, ["X", "ab"]);
        assert_eq!(new, ["  X", "ab"]);
    }

    // ----- what the view reads -----------------------------------------------

    /// Which line the cursor is on, as the view finds it.
    fn cursor_line(t: &Alacritty) -> usize {
        t.line_count() - t.screen_size().unwrap().rows as usize + t.cursor_position().row as usize
    }

    #[test]
    fn a_new_width_wraps_the_lines_again_and_the_cursor_stays_on_its_line() {
        let mut t = term(20, 4);
        t.feed(b"abcdefghijklmno\r\n$ ");
        t.resize(TerminalSize::new(10, 4));
        assert_eq!(texts(&t)[..3], ["abcdefghij", "klmno", "$"]);
        assert_eq!((cursor_line(&t), at(&t).0), (2, 2));
        t.resize(TerminalSize::new(20, 4));
        assert_eq!(texts(&t)[..2], ["abcdefghijklmno", "$"]);
        assert_eq!((cursor_line(&t), at(&t).0), (1, 2));
    }

    #[test]
    fn fewer_rows_on_the_alternate_screen_keep_the_shells_lines() {
        let mut t = term(6, 10);
        t.feed((0..10).map(|i| format!("row{i}")).collect::<Vec<_>>().join("\r\n").as_bytes());
        t.feed(b"\x1b[?1049h");
        t.resize(TerminalSize::new(6, 4));
        assert_eq!(t.line_count(), 4);
        t.feed(b"\x1b[?1049l");
        assert_eq!(texts(&t), (0..10).map(|i| format!("row{i}")).collect::<Vec<_>>());
        assert_eq!(at(&t), (4, 3));
    }

    #[test]
    fn a_screen_of_one_column_has_two() {
        let mut t = term(1, 2);
        t.feed("中a".as_bytes());
        t.resize(TerminalSize::new(1, 1));
        assert_eq!(t.screen_size(), Some(TerminalSize::new(2, 1)));
        assert_eq!(texts(&t), ["中", "a"]);
    }

    #[test]
    fn a_line_past_the_last_is_empty() {
        assert_eq!(term(4, 2).line(2), TerminalLine::default());
    }

    #[test]
    fn hidden_text_is_marked_hidden() {
        let mut t = term(8, 1);
        t.feed(b"\x1b[8msecret");
        let line = t.line(0);
        assert_eq!(line.text(), "secret");
        assert!(line.runs[0].style.hidden);
    }

    #[test]
    fn the_clipboard_and_the_other_queries_get_nothing() {
        let mut t = term(20, 2);
        for asked in ["\x1b]52;c;aGk=\x07", "\x1b]52;c;?\x07", "\x1b]4;1;?\x07", "\x1b]11;?\x07", "\x1b[14t", "\x1b[18t", "\x1b[>c", "\x1b[?2026$p", "\x1b[4$p", "\x1b[?u"] {
            t.feed(asked.as_bytes());
            assert!(t.take_events().is_empty(), "{asked:?}");
        }
        assert_eq!(texts(&t), ["", ""]);
    }

    #[test]
    fn a_synchronized_update_shows_as_it_comes() {
        let mut t = term(8, 1);
        t.feed(b"a\x1b[?2026hb");
        assert_eq!(t.line(0).text(), "ab");
        t.feed(b"c\x1b[?2026ld");
        assert_eq!(t.line(0).text(), "abcd");
    }

    #[test]
    fn the_wheel_is_keys_on_the_alternate_screen_unless_turned_off() {
        let mut t = Alacritty::new(TerminalSize::new(20, 3), 10);
        let mut after = |bytes: &str| {
            t.feed(bytes.as_bytes());
            t.wheel_is_keys()
        };
        assert!(!after("text"));
        for (on, off) in [("\x1b[?1049h", "\x1b[?1049l"), ("\x1b[?47h", "\x1b[?47l")] {
            assert!(after(on) && !after(off), "{on:?}");
        }
        assert!(!after("\x1b[?1007l\x1b[?1049h"), "the program turned it off");
        assert!(after("\x1b[?1007h"));
        assert!(!after("\x1bc"), "a reset leaves the alternate screen");
        assert!(after("\x1b[?1049h"));
    }

    /// What a full Shell costs (10,000 lines, 200 columns): memory, and the time to draw it again from
    /// 1.25 MB. Run: `cargo nextest run --lib --run-ignored only --no-capture a_full_shell_costs`.
    #[test]
    #[ignore = "a measurement"]
    fn a_full_shell_costs() {
        let rss = || {
            let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
            String::from_utf8_lossy(&out.stdout).trim().parse::<f32>().unwrap() / 1024.0
        };
        for (name, scrollback) in [("1,000 full lines", 1_000), ("10,000 full lines", 10_000)] {
            let bytes = format!("{}\r\n", "x".repeat(199)).repeat(12_500).into_bytes();
            let bytes = &bytes[..bytes.len().min(1_250_000)];
            let (before, start) = (rss(), std::time::Instant::now());
            let mut t = Alacritty::new(TerminalSize::new(200, 50), scrollback);
            t.feed(bytes);
            let took = start.elapsed();
            t.feed(bytes);
            eprintln!("{name}: {took:?} for 1.25 MB, {} lines, {:.0} MB", t.line_count(), rss() - before);
        }
    }

    /// How long each engine takes for 50 MB, plain and colored. Only the shipped build tells: the
    /// new engine's parser is compiled with this crate, which a dev build optimizes little. Run:
    /// `cargo nextest run --release --lib --run-ignored only --no-capture feeding_50_mb`.
    #[test]
    #[ignore = "a measurement, in a release build"]
    fn feeding_50_mb() {
        const SIZE: usize = 50 * 1024 * 1024;
        let plain = "12:34:56.789 INFO  request completed in 12 ms, 200 OK, 4312 bytes sent\r\n";
        let colored = "\x1b[2m12:34:56.789\x1b[0m \x1b[1;32mINFO\x1b[0m  request \x1b[38;5;75mcompleted\x1b[0m in \x1b[38;2;200;120;40m12\x1b[0m ms\r\n";
        for (name, line) in [("plain", plain), ("colored", colored)] {
            let bytes = line.repeat(SIZE / line.len()).into_bytes();
            let size = TerminalSize::new(120, 40);
            let engines: [(&str, Box<dyn TerminalEmulator>); 2] = [("VtEmulator", Box::new(VtEmulator::new(size, 10_000))), ("Alacritty", Box::new(Alacritty::new(size, 10_000)))];
            for (engine, mut t) in engines {
                let start = std::time::Instant::now();
                bytes.chunks(64 * 1024).for_each(|chunk| t.feed(chunk));
                let took = start.elapsed();
                assert_eq!(t.line_count(), 10_040);
                eprintln!("{name}, {engine}: {took:?}, {:.0} MB/s", 50.0 / took.as_secs_f64());
            }
        }
    }
}
