//! What kyko draws over the command line being typed: the suggestion after the cursor (from
//! history, else a completion) and the colours of what is typed.

use super::Shared;
use kyko_core::highlight::{self, Kind};
use kyko_proto::PaneId;
use kyko_term::Typed;

/// Which of the two the settings allow.
#[derive(Clone, Copy, Debug)]
pub struct Typing {
    pub suggest: bool,
    pub highlight: bool,
}

/// A suggestion's first cell and its text.
pub type Suggest = (u16, u16, String);

/// The suggestion to draw after what is typed in `pane`, if any.
pub fn suggestion(sh: &Shared, pane: PaneId, t: &Typed) -> Option<Suggest> {
    let cwd = sh.cwds.get(&pane).map(String::as_str);
    let rest = match sh.history.suggest(&t.text, cwd) {
        Some(r) => r.to_string(),
        None => sh.completer.rest(cwd.unwrap_or(""), &t.text)?,
    };
    Some((t.col, t.row, rest))
}

/// The cell (column, row) and kind of each character of `t` that gets a colour, on a screen
/// `cols` wide.
pub fn marks(sh: &Shared, pane: PaneId, t: &Typed, cols: u16) -> Vec<(u16, u16, Kind)> {
    let cwd = sh.cwds.get(&pane).map_or("", String::as_str);
    let known = |name: &str| sh.completer.runs(name, cwd).unwrap_or(true) || sh.history.ran(name);
    let exists = |word: &str| super::complete::resolve(cwd, word).exists();
    let spans = highlight::spans(&t.text, known, exists);
    if spans.is_empty() || cols == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (mut col, mut row) = (t.start_col, t.start_row);
    for (i, ch) in t.text.char_indices() {
        if let Some(s) = spans.iter().find(|s| s.start <= i && i < s.end) {
            out.push((col, row, s.kind));
        }
        // A character that takes two cells: the cells after it can no longer be told apart.
        if !ch.is_ascii() && wide(ch) {
            break;
        }
        col += 1;
        if col >= cols {
            col = 0;
            row += 1;
        }
    }
    out
}

fn wide(ch: char) -> bool {
    matches!(u32::from(ch),
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe4f
        | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff | 0x20000..=0x3fffd)
}
