//! The command line being typed at the shell's prompt (from OSC 133;B to the end of its text):
//! moving the shell's cursor to a click, the text typed so far (for suggestions), and cutting a
//! selection out of it.

use super::*;

/// Where the command line is on the live screen: its first cell and the row its text ends on.
struct Bounds {
    start: (i32, usize),
    last_line: i32,
}

/// The command line as typed so far, for a suggestion drawn after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    /// From the start of the command line to the cursor.
    pub text: String,
    /// The cursor's cell in the view, where the rest of a suggestion is drawn from.
    pub col: u16,
    pub row: u16,
    /// The cell the command line starts at (what is typed may wrap onto further rows).
    pub start_col: u16,
    pub start_row: u16,
}

impl Emulator {
    /// The command line's place, when the shell is waiting at its prompt on the live screen.
    fn bounds(&self) -> Option<Bounds> {
        if self.in_alt_screen() || self.display_offset() != 0 {
            return None;
        }
        let (start_id, start_col) = self.input?;
        let grid = self.term.grid();
        let cursor = grid.cursor.point;
        let start = (self.line_of(start_id), start_col);
        if start.0 < 0 || (cursor.line.0, cursor.column.0) < start {
            return None;
        }
        // The command line runs from its start to the last row with text at or below the cursor.
        let screen_last = grid.screen_lines() as i32 - 1;
        let mut last_line = cursor.line.0;
        while last_line < screen_last && !self.blank_from(last_line + 1, 0) {
            last_line += 1;
        }
        Some(Bounds { start, last_line })
    }

    /// Row `line` holds only blanks from column `col` on.
    fn blank_from(&self, line: i32, col: usize) -> bool {
        let grid = self.term.grid();
        let r = &grid[Line(line)];
        (col..grid.columns()).all(|c| r[Column(c)].c == ' ')
    }

    /// The column after the last non-blank cell of row `line`.
    fn end_of_text(&self, line: i32) -> usize {
        let grid = self.term.grid();
        let r = &grid[Line(line)];
        (0..grid.columns())
            .rev()
            .find(|&c| r[Column(c)].c != ' ')
            .map_or(0, |c| c + 1)
    }

    /// The text of the cells from `from` up to (not including) `to`, wide characters once.
    fn text_between(&self, from: (i32, usize), to: (i32, usize)) -> String {
        let grid = self.term.grid();
        let cols = grid.columns();
        let mut out = String::new();
        let (mut l, mut c) = from;
        while (l, c) < to {
            let cell = &grid[Line(l)][Column(c)];
            if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                out.push(cell.c);
            }
            c += 1;
            if c == cols {
                c = 0;
                l += 1;
            }
        }
        out
    }

    /// Arrows that move the shell's cursor from where it is to `target` on the command line.
    fn arrows_to(&self, target: (i32, usize)) -> Vec<u8> {
        let cursor = self.term.grid().cursor.point;
        let here = (cursor.line.0, cursor.column.0);
        let (from, to, right) = if target > here {
            (here, target, true)
        } else {
            (target, here, false)
        };
        // One arrow per character between them; the second half of a wide one is no character.
        let n = self.text_between(from, to).chars().count();
        let app = self.term.mode().contains(TermMode::APP_CURSOR);
        keys::arrow(right, app).repeat(n)
    }

    /// What to send the shell so its cursor goes to a click at view `col`, `row` on the command
    /// line being typed: an SGR mouse click when the prompt asked for clicks (`click_events=1`),
    /// else Left or Right arrows. `None` when the click is not on that command line (a command
    /// runs, the view is scrolled back, a full-screen program has the screen).
    pub fn click_to_cursor(&self, col: u16, row: u16) -> Option<Vec<u8>> {
        let b = self.bounds()?;
        let grid = self.term.grid();
        let cursor = grid.cursor.point;
        let col = usize::from(col).min(grid.columns() - 1);
        let line = i32::from(row);
        if line < b.start.0 || line > b.last_line || (line == b.start.0 && col < b.start.1) {
            return None;
        }
        let p = self.prompt_before(self.row_id(b.start.0) + 1)?;
        if self.marks.get(&p).is_some_and(|m| m.click_events) {
            let (x, y) = (col + 1, line + 1);
            return Some(format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m").into_bytes());
        }
        // A click past the end of a row's text goes to the end of the text, for the last row.
        let mut target = (line, col);
        if line == b.last_line {
            let at_cursor = if line == cursor.line.0 {
                cursor.column.0
            } else {
                0
            };
            target.1 = target.1.min(self.end_of_text(line).max(at_cursor));
        }
        Some(self.arrows_to(target))
    }

    /// The command line typed so far, when the cursor is at its end (nothing after it on the
    /// screen: a suggestion the shell drew itself counts as something) and it holds more than
    /// blanks. `None` while a command runs, the view is scrolled back or a full-screen program
    /// has the screen.
    pub fn typed_input(&self) -> Option<Typed> {
        let b = self.bounds()?;
        let cursor = self.term.grid().cursor.point;
        if b.last_line != cursor.line.0 || !self.blank_from(cursor.line.0, cursor.column.0) {
            return None;
        }
        let text = self.text_between(b.start, (cursor.line.0, cursor.column.0));
        if text.trim().is_empty() {
            return None;
        }
        Some(Typed {
            text,
            col: u16::try_from(cursor.column.0).ok()?,
            row: u16::try_from(cursor.line.0).ok()?,
            start_col: u16::try_from(b.start.1).ok()?,
            start_row: u16::try_from(b.start.0).ok()?,
        })
    }

    /// True when some text is selected.
    pub fn has_selection(&self) -> bool {
        self.term.selection.as_ref().is_some_and(|s| !s.is_empty())
    }

    /// Cutting from the command line being typed: the selection when it lies inside the command
    /// line, else the whole command line when nothing is selected. Gives the text cut and the
    /// keys that take it out (arrows to its end, then one Backspace per character). `None` when
    /// there is nothing to cut there.
    pub fn cut_input(&self) -> Option<(String, Vec<u8>)> {
        let b = self.bounds()?;
        let end_line = (b.last_line, self.end_of_text(b.last_line));
        let cursor = self.term.grid().cursor.point;
        let here = (cursor.line.0, cursor.column.0);
        let end = if here.0 == b.last_line {
            end_line.max(here)
        } else {
            end_line
        };
        let (from, to) = match self.term.selection.as_ref() {
            Some(s) if !s.is_empty() => {
                let r = s.to_range(&self.term)?;
                if r.is_block {
                    return None;
                }
                let from = (r.start.line.0, r.start.column.0);
                let to = (r.end.line.0, r.end.column.0 + 1).min(end);
                if from < b.start || to <= from {
                    return None;
                }
                (from, to)
            }
            _ => (b.start, end),
        };
        let text = self.text_between(from, to);
        let text = text.trim_end().to_string();
        if text.is_empty() {
            return None;
        }
        let mut keys = self.arrows_to(to);
        keys.extend(b"\x7f".repeat(self.text_between(from, to).chars().count()));
        Some((text, keys))
    }

    /// Selects the whole history and screen.
    pub fn select_all(&mut self) {
        let grid = self.term.grid();
        let top = Point::new(Line(-(grid.history_size() as i32)), Column(0));
        let bottom = Point::new(
            Line(grid.screen_lines() as i32 - 1),
            Column(grid.columns() - 1),
        );
        let mut sel = Selection::new(SelectionType::Simple, top, Side::Left);
        sel.update(bottom, Side::Right);
        self.term.selection = Some(sel);
    }
}
